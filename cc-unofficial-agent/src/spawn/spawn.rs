//! Launching the subprocess, and the chunk stream it becomes.

use std::io;
use std::process::Stdio;

use diverge_sdk::container_proxy::inside::agent::run::request::Message;
use diverge_sdk::provider::endpoints::containers::agents::run::server::response::{
    AgenticLoopChunk, user_parts,
};
use futures_util::Stream;
use sqlx::PgPool;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process;
use uuid::Uuid;

use crate::agent::{Agent, Effort, Tools};
use crate::claim::Claim;
use crate::continuation::Continuation;
use crate::credentials::usage::{Usage, fullest};
use crate::credentials::{Credential, Kind};
use crate::keyring;
use crate::response;

use super::error;
use super::ledger;
use super::session_id;
use super::stderr;
use super::stdin;
use super::writer;

/// Start the run: launch Claude Code — resuming `session_id` when
/// there is one, whose files are already on disk — hand it the
/// prompt, and return the RUN AS A STREAM — the reader is not a
/// spawned task; whoever consumes the stream drives it.
///
/// One run at a time: the caller holds the [`Claim`] and hands it
/// over here, and the run's settlement releases it — see
/// [`Teardown`] — so the next run can only start once this one's
/// writer and ledger are cleared. Nothing here contends
/// with an earlier subprocess.
///
/// The agent's knobs ride the argv: the model verbatim, thinking
/// on/off, effort 1:1 (all five of the SDK's tiers exist in current
/// Claude Code). The request's MOUNTS never reach this container at
/// all: mounting them is the SERVER's protocol obligation,
/// discharged before this container was even deployed — the run
/// simply finds them on disk (skills under the config dir's
/// `skills/`, agent definitions under `agents/`, wherever the
/// caller pointed them).
///
/// Each stdout line parses strictly per the [`response`] module's
/// contract and becomes the chunks it means — most records mean
/// none — with failures travelling as the [`error::Error`] they
/// are, for the consumer to judge.
pub async fn spawn(
    agent: Agent,
    session_id: Option<String>,
    messages: Vec<Message>,
    blocks: Vec<stdin::Block>,
    claim: Claim,
    credentials: Vec<Credential>,
    instance: PgPool,
) -> io::Result<
    impl Stream<Item = Result<AgenticLoopChunk, error::Error>> + Send,
> {
    // Before anything: Claude Code must EXIST. The run handler has
    // already waited for it with its own error body — this arm makes
    // spawning uninstalled impossible by construction, not by
    // call-site discipline.
    if !crate::install::ready() {
        return Err(io::Error::other("Claude Code is not installed"));
    }
    // The run starts on the first credential of its order. The run
    // handler has already refused a run with none.
    let mut credentials = credentials.into_iter();
    let Some(credential) = credentials.next() else {
        return Err(io::Error::other("the run has no credential to try"));
    };

    // The run's prompt: stream-json input mode's way of delivering
    // the print prompt is the same line an enqueue writes. It opens
    // the ledger with no messages of the proxy's: its user parts are
    // the stream's first chunks, yielded before Claude Code says a
    // word.
    let uuid = Uuid::new_v4().to_string();
    ledger::open(uuid.clone(), stdin::user_message_line(blocks, uuid)).await;
    let (child, child_stdout, said) = match launch(&agent, session_id.as_deref(), &credential).await {
        Ok(launched) => launched,
        Err(error) => {
            close().await;
            return Err(error);
        }
    };
    let run = Run { agent, session_id, credential, credentials, instance };
    Ok(read(child_stdout, child, said, claim, messages, run))
}

/// What a run carries from one process to the next.
struct Run {
    /// The agent.
    agent: Agent,
    /// The session the run began on: the conversation as it stood
    /// before the run, or none for a new one.
    session_id: Option<String>,
    /// The credential the process in hand was given.
    credential: Credential,
    /// The credentials not yet tried, in order.
    credentials: std::vec::IntoIter<Credential>,
    /// The compartment of the scope `instance`, the agent's own, where
    /// the conversation is saved.
    instance: PgPool,
}

/// Start one Claude Code process, signed in with `credential`, hand it
/// every line of the ledger not yet written, and open the writer on
/// its stdin.
///
/// The writer lock is held from before the lines are taken until the
/// writer is open, so an enqueue arriving meanwhile waits, and then
/// writes to this process behind them.
async fn launch(
    agent: &Agent,
    session_id: Option<&str>,
    credential: &Credential,
) -> io::Result<(process::Child, process::ChildStdout, stderr::Tail)> {
    let mut command = process::Command::new(crate::install::PROGRAM);
    command
        .arg("-p")
        .arg("--output-format")
        .arg("stream-json")
        .arg("--verbose")
        .arg("--input-format")
        .arg("stream-json")
        .arg("--replay-user-messages")
        .arg("--enable-auth-status")
        .arg("--dangerously-skip-permissions")
        // The proxy's MCP server, named by the container SDK so the
        // port and the path are spelled in one place.
        .arg("--mcp-config")
        .arg(
            serde_json::json!({
                "mcpServers": {
                    "diverge": {
                        "type": "http",
                        "url": diverge_sdk::container_proxy::inside::mcp_url(),
                    }
                }
            })
            .to_string(),
        )
        .arg("--model")
        .arg(&agent.model)
        // The built-ins the model sees: the always-on names (so the
        // list is never empty) and then exactly the agent's `true`
        // switches. The `mcp__*` tools are not built-ins and ride
        // untouched. This is a different switch from
        // `--dangerously-skip-permissions` above: that one removes
        // the prompts, this one removes the tools.
        .arg("--tools")
        .arg(tools_flag(&agent.tools))
        // Claude Code says when it has gone idle: the run's end.
        .env("CLAUDE_CODE_EMIT_SESSION_STATE_EVENTS", "1")
        // The container is the sandbox, and Claude Code runs in it
        // as root: without this it refuses
        // `--dangerously-skip-permissions` as root, and exits at once.
        .env("IS_SANDBOX", "1")
        // A tool call takes as long as it takes. Left alone, Claude
        // Code gives up on one after 60 seconds. The first is how long
        // one may say nothing, where `0` is no limit; the second is
        // how long one may take, in milliseconds, at the most it can
        // be: 24 days.
        .env("CLAUDE_CODE_MCP_TOOL_IDLE_TIMEOUT", "0")
        .env("MCP_TOOL_TIMEOUT", "2147483647")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        // Read to its end, its last words kept: see [`stderr`].
        .stderr(Stdio::piped())
        // A dropped stream is an abandoned run: the runtime kills the
        // child, and the Teardown guard settles the rest.
        .kill_on_drop(true);
    match agent.thinking {
        // No flag when unsaid: Claude Code's own default is thinking
        // on, adaptive.
        None => {}
        Some(true) => {
            command.arg("--thinking").arg("enabled");
        }
        Some(false) => {
            command.arg("--thinking").arg("disabled");
        }
    }
    if let Some(effort) = agent.effort {
        command.arg("--effort").arg(effort_flag(effort));
    }
    if let Some(session_id) = session_id {
        command.arg("--resume").arg(session_id);
    }
    // Exactly one credential: see [`Credential::give`].
    credential.give(&mut command);
    let mut child = command.spawn()?;
    let mut child_stdin = child.stdin.take().expect("stdin piped above");
    let child_stdout = child.stdout.take().expect("stdout piped above");
    let said = stderr::tail(child.stderr.take().expect("stderr piped above"));

    let mut writer = writer::WRITER.lock().await;
    let lines = ledger::take_held().await;
    stdin::write_lines(&mut child_stdin, &lines.concat()).await?;
    // The run open: enqueues write from here on.
    *writer = writer::Writer::Open(child_stdin);
    Ok((child, child_stdout, said))
}

/// The `--effort` value for an SDK tier, 1:1.
/// The built-ins with no switch that are always on: the MCP
/// resource tools (the caller's resources, through the proxy),
/// `Skill`, and `ToolSearch` (how the model loads deferred tools'
/// schemas). `LSP` is the one always off.
const ALWAYS_ON: [&str; 6] = [
    "ListMcpResources",
    "ReadMcpResource",
    "ReadMcpResourceDir",
    "RefreshMcpTools",
    "Skill",
    "ToolSearch",
];

/// The `--tools` value: [`ALWAYS_ON`] and then the switched-on
/// names, comma-joined.
fn tools_flag(tools: &Tools) -> String {
    ALWAYS_ON
        .into_iter()
        .chain(tools.names())
        .collect::<Vec<_>>()
        .join(",")
}

fn effort_flag(effort: Effort) -> &'static str {
    match effort {
        Effort::Low => "low",
        Effort::Medium => "medium",
        Effort::High => "high",
        Effort::Xhigh => "xhigh",
        Effort::Max => "max",
    }
}

/// The run, as a stream: the one reader of stdout, and the child's
/// reaper — driven by whoever polls it, not a task of its own.
/// Progress therefore rides the consumer: a caller that stops
/// reading stalls the drain, and with it Claude Code (a full stdout
/// pipe blocks it) and every enqueue behind a full stdin pipe. That
/// is the caller stalling its own run; the module's deadlock audit is
/// about TASKS, and still holds — the consumer is the SSE response
/// task, independent of the enqueue handlers' tasks.
///
/// Per line: parse strictly, then one tap before conversion. A
/// replay echo whose uuid is in the [`ledger`] is the
/// batch entering the conversation: it is marked, and its user
/// parts — each message's under its own key — are yielded at exactly
/// this position, which is the protocol's: Claude Code yields the
/// tool-response records BEFORE the replay, so the mark lands behind
/// the answers it followed. A replay with no entry — the initial
/// prompt's echo, resumed history — taps nothing. The first record naming the session is also captured
/// by [`session_id::remember`], the harvest's key. Then the
/// record converts, and every chunk is yielded; a line that failed
/// to parse is yielded as its error, unless it is a kind of record
/// this harness does not know, which is skipped.
///
/// # Error-typed records travel as errors; FATALITY IS FINALITY
///
/// A rejected rate limit, a failed auth status, an error result, or
/// a line that failed the parse is yielded as an `Err` — always,
/// wherever it falls. This side never judges how bad it is, because
/// it cannot know yet: the CONSUMER decides by what follows. An
/// error before the run's first chunk is the request's own failure
/// (the status, the run handler's first-item contract); an error the run
/// outlives — a later chunk arrives — was survivable news; an error
/// the stream ends behind was the run's death. The error result is
/// its `Err` alone: nothing of it converts. Deliberately NOT
/// error-typed: `api_retry` narration and the assistant `error`
/// markers — Claude Code's retry in flight, whose terminal verdict
/// arrives as the result record. Yielding an `Err` ends nothing on
/// this side — the drain, the ledger and the reaping continue.
///
/// # The end, graceful or not
///
/// When Claude Code goes idle with every message settled (see
/// [`idle`]), or stdout ends — EOF, or an IO error ends the same way —
/// [`close`] clears the locks ONE AT A TIME — the writer first, so
/// every enqueue from then on is refused as closed, and nothing can
/// slip behind the ledger's clearing — then the child is stopped, and
/// the stream's end is the caller's end-of-stream. A stream DROPPED
/// instead of drained gets the same settlement: the runtime kills the
/// child (`kill_on_drop`), and the [`Teardown`] guard — constructed
/// OUTSIDE the generator, so even a never-polled stream carries
/// it — spawns [`close`] to settle the locks.
fn read(
    child_stdout: process::ChildStdout,
    child: process::Child,
    said: stderr::Tail,
    claim: Claim,
    messages: Vec<Message>,
    run: Run,
) -> impl Stream<Item = Result<AgenticLoopChunk, error::Error>> + Send {
    // Outside the generator, deliberately: a stream dropped before
    // its first poll never runs a line of the body, but its captured
    // locals still drop.
    let teardown = Teardown { claim: Some(claim) };
    async_stream::stream! {
        let _teardown = teardown;
        let mut run = run;
        let mut child = child;
        let mut child_stdout = child_stdout;
        let mut said = said;
        // One buffer for the whole stream: each record's chunks land
        // here, drain as yields, and the allocation stays.
        let mut chunks: Vec<AgenticLoopChunk> = Vec::new();
        // The messages the run started on, as the stream's first
        // chunks: their parts, each under its key, before Claude Code
        // says a word — the prompt line is written, and a spawn that
        // failed was the request's own, before this stream existed.
        for message in messages {
            for chunk in user_parts(&message.key, message.content) {
                yield Ok(chunk);
            }
        }
        // Whether Claude Code has spoken in this run: what decides
        // how the run is carried to another process.
        let mut progressed = false;
        // The reports started, each a task: see [`reported`].
        let mut reports: Vec<tokio::task::JoinHandle<()>> = Vec::new();
        // One process after another: see [`Failure`].
        'run: loop {
            let mut lines = BufReader::new(child_stdout).lines();
            // Whether the session has been named — the capture's
            // latch, a process's own.
            let mut session_seen = false;
            // Whether Claude Code has said a lifecycle record at all.
            let mut lifecycle_seen = false;
            // The usage this process last reported.
            let mut usage: Option<Usage> = None;
            // What the turn in hand has said of failing: see
            // [`Evidence`].
            let mut evidence = Evidence::default();
            // How this process's reading ended.
            let mut switch: Option<Failure> = None;
            let mut ended = false;
            // Why its output could not be read on, where that is how.
            let mut unread: Option<io::Error> = None;
            loop {
                let line = match lines.next_line().await {
                    Ok(Some(line)) => line,
                    Ok(None) => break,
                    Err(error) => {
                        unread = Some(error);
                        break;
                    }
                };
                let record = match serde_json::from_str::<
                    response::StdoutMessage,
                >(&line)
                {
                    Ok(record) => record,
                    // A kind of record this harness does not know is
                    // skipped: see the response module's rules.
                    Err(_) if response::unknown(&line) => continue,
                    Err(parse) => {
                        yield Err(error::Error::Parse(parse));
                        continue;
                    }
                };
                // The echo tap: the message is in the conversation,
                // and its user parts are said here, once.
                if let response::StdoutMessage::User(user) = &record
                    && user.is_replay == Some(true)
                    && let Some(uuid) = &user.uuid
                {
                    // Each message's parts under its own key: one
                    // user message to Claude Code, every sender
                    // credited.
                    for message in ledger::echoed(uuid).await {
                        chunks.extend(user_parts(&message.key, message.content));
                    }
                }
                // The ledger's tap: one message has moved.
                if let response::StdoutMessage::CommandLifecycle(lifecycle) = &record {
                    lifecycle_seen = true;
                    ledger::moved(&lifecycle.command_uuid, &lifecycle.state).await;
                }
                // The run's end: Claude Code has gone idle. See
                // [`idle`].
                if let response::StdoutMessage::System(response::system::System::SessionStateChanged {
                    state: response::system::SessionState::Idle,
                    ..
                }) = &record
                    && idle(lifecycle_seen).await
                {
                    ended = true;
                    break;
                }
                // The harvest's key: the first record naming the
                // session.
                if !session_seen {
                    let observed = match &record {
                        response::StdoutMessage::Assistant(assistant) => {
                            Some(assistant.session_id.as_str())
                        }
                        response::StdoutMessage::User(user) => {
                            user.session_id.as_deref()
                        }
                        response::StdoutMessage::Result(
                            response::result::Result::Success {
                                session_id,
                                ..
                            },
                        ) => Some(session_id.as_str()),
                        response::StdoutMessage::Result(
                            response::result::Result::Error(error),
                        ) => Some(error.session_id.as_str()),
                        _ => None,
                    };
                    if let Some(observed) = observed {
                        session_id::remember(observed.to_string()).await;
                        session_seen = true;
                    }
                }
                // What the turn says of failing is HELD until its
                // result judges it: rule 1 of [`Failure`].
                let record = match record {
                    response::StdoutMessage::RateLimitEvent(event) => {
                        if let Some(reported) = fullest(&event.rate_limit_info) {
                            usage = Some(reported);
                        }
                        if event.rejected() {
                            evidence.refused_until = Some(event.rate_limit_info.resets_at);
                            evidence.held.push(Err(error::Error::RateLimit(event)));
                        }
                        continue;
                    }
                    response::StdoutMessage::AuthStatus(status)
                        if status.failed() =>
                    {
                        evidence.unauthorized = true;
                        evidence.held.push(Err(error::Error::Auth(status)));
                        continue;
                    }
                    // The API's failure, standing in for an answer on
                    // the main thread: not the model speaking.
                    response::StdoutMessage::Assistant(assistant)
                        if assistant.error.is_some() && assistant.parent_tool_use_id.is_none() =>
                    {
                        evidence.stand_in = assistant.error;
                        assistant.into_chunks(&mut chunks);
                        evidence.held.extend(chunks.drain(..).map(Ok));
                        continue;
                    }
                    record => record,
                };
                // The turn's verdict.
                if let response::StdoutMessage::Result(result) = &record {
                    let (failed, status) = match result {
                        response::result::Result::Success { is_error, api_error_status, .. } => (*is_error, *api_error_status),
                        response::result::Result::Error(error) => (true, error.api_error_status),
                    };
                    let turn = std::mem::take(&mut evidence);
                    let failure = if failed { turn.judge(status, run.credential.kind) } else { Failure::Other };
                    if failed && failure != Failure::Other {
                        // Rule 2 or 3: nothing of the failed turn is
                        // said. The credential is done with.
                        switch = Some(failure);
                        // The keyring is told, on a task of its own:
                        // the run does not wait for it. See
                        // [`reported`].
                        let limited = failure == Failure::Usage;
                        reports.push(tokio::spawn(keyring::report(run.agent.keyring.clone(), keyring::Report {
                            kind: run.credential.kind,
                            id: run.credential.id,
                            model: run.agent.model.clone(),
                            status: if limited { keyring::Status::UsageLimited } else { keyring::Status::AuthorizationFailure },
                            partial: Some(progressed),
                            // An API key has no usage to report.
                            usage: match (run.credential.kind, limited) {
                                (Kind::AnthropicApiKey, _) => None,
                                (_, true) => Some(refused(usage, turn.refused_until.flatten())),
                                (_, false) => usage,
                            },
                        })));
                        yield Err(error::Error::Credential(error::Report {
                            credential: run.credential.name(),
                            failure,
                            model: run.agent.model.clone(),
                            until: turn.refused_until.flatten(),
                        }));
                        break;
                    }
                    // Rule 4, or a turn that did not fail: what was
                    // held is said after all, in the order it came.
                    for held in turn.held {
                        yield held;
                    }
                }
                // Error-typed records travel as errors, wherever they
                // fall — fatality is the consumer's, decided by what
                // follows. The error result is its error alone.
                let record = match record {
                    response::StdoutMessage::Result(
                        response::result::Result::Error(result),
                    ) => {
                        yield Err(error::Error::Result(result));
                        continue;
                    }
                    record => record,
                };
                progressed |= matches!(record, response::StdoutMessage::Assistant(_));
                record.into_chunks(&mut chunks);
                for chunk in chunks.drain(..) {
                    yield Ok(chunk);
                }
            }
            // A turn that never reached its result: what it held is
            // said, so nothing is swallowed.
            for held in std::mem::take(&mut evidence.held) {
                yield held;
            }
            // Its output could not be read on: the run's death. The
            // process may be running still, so it is not waited for: it
            // is stopped below.
            if let Some(error) = unread {
                yield Err(error::Error::Read(error));
                break 'run;
            }
            // Its output ended with the run not over: where the process
            // exited unsuccessfully, that is the run's death, with the
            // end of what it said on stderr. Its stdin is closed first,
            // so it has nothing left to wait for, and its exit is
            // waited for, however long it is.
            if !ended && switch.is_none() {
                close().await;
                if let Ok(status) = child.wait().await
                    && !status.success()
                {
                    yield Err(error::Error::Exited { status: status.code(), said: said.said().await });
                    break 'run;
                }
            }
            let Some(_failure) = switch else {
                // The run is over: Claude Code went idle, or its
                // output ended. A run that ended well tells the
                // keyring so, with the usage it saw, for the next run
                // to be ordered by.
                if ended {
                    reports.push(tokio::spawn(keyring::report(run.agent.keyring.clone(), keyring::Report {
                        kind: run.credential.kind,
                        id: run.credential.id,
                        model: run.agent.model.clone(),
                        status: keyring::Status::Success,
                        partial: None,
                        usage,
                    })));
                }
                break 'run;
            };
            // Rule 5: this process is stopped, and the next
            // credential's started. Between the two the writer holds
            // what is enqueued, so nothing is refused or lost.
            *writer::WRITER.lock().await = writer::Writer::Between;
            let _ = child.kill().await;
            // Rule 6: with none left the run ends here, and what it
            // said last is the credential's own failure, which is
            // therefore the run's death.
            let Some(next) = run.credentials.next() else {
                break 'run;
            };
            run.credential = next;
            let session_id = match carry(&run, progressed).await {
                Ok(session_id) => session_id,
                Err(error) => {
                    yield Err(error);
                    break 'run;
                }
            };
            match launch(&run.agent, session_id.as_deref(), &run.credential).await {
                Ok((next_child, next_stdout, next_said)) => {
                    child = next_child;
                    child_stdout = next_stdout;
                    said = next_said;
                }
                Err(error) => {
                    yield Err(error::Error::Spawn(error));
                    break 'run;
                }
            }
        }
        close().await;
        // Stopped, and not waited for to stop by itself: a background
        // task can keep Claude Code up after its turn has ended.
        let _ = child.kill().await;
        // Last of all: see [`reported`].
        reported(reports).await;
    }
}

/// Wait for every report the run started. The rules:
///
/// 1. **A report is started the moment a credential's turn is
///    judged, and not waited for there.** The run goes on to its next
///    credential at once: waiting would slow every switch for no
///    reason.
/// 2. **They are all waited for here, once, when everything else of
///    the run is done**, however the run ended. So the run does not
///    end with a report still on its way.
/// 3. **Whether a report got through is not asked.** Each is tried
///    once; one that failed is lost, and the run ends as it would
///    have.
async fn reported(reports: Vec<tokio::task::JoinHandle<()>>) {
    for report in reports {
        let _ = report.await;
    }
}

/// The usage a refused token reports: what the run saw of it, with
/// the reset the refusal itself named where it named one, since that
/// is the limit that refused. A run that saw no fraction reports the
/// token as full: it is refusing.
fn refused(usage: Option<Usage>, until: Option<f64>) -> Usage {
    Usage { used: usage.map_or(1.0, |usage| usage.used), resets_at: until.or(usage.and_then(|usage| usage.resets_at)) }
}

/// Why a turn failed, as far as the credential goes.
///
/// A run tries its credentials in order, one Claude Code process
/// each. The rules:
///
/// 1. **A turn is judged when its result arrives**, and not before.
///    What it says of failing meanwhile — a rate limit refusing, the
///    API's failure standing in for an answer — is held, since a turn
///    may outlive it.
/// 2. **[`Usage`](Failure::Usage): out of usage**: a subscription's
///    limit, or the account's credits, an API key's among them. See
///    [`Evidence::judge`]. The keyring is told, with a token's usage
///    as the run saw it and the reset the refusal named, and the next
///    credential is tried.
/// 3. **[`Authorization`](Failure::Authorization): the credential was
///    refused.** The keyring is told, which changes nothing of how
///    the credential is ordered: it is tried again by the next run.
///    The next credential is tried.
/// 4. **[`Other`](Failure::Other): anything else.** The credential is
///    not at fault, the keyring is told nothing, and nothing else is
///    tried: the failure is the
///    run's own, said as it always was.
/// 5. **A switch is the same at the start of a run and in the middle
///    of one**: the process is stopped, a notification names the
///    credential by its place, and the run is carried to a process
///    signed in with the next: see [`carry`].
/// 6. **A credential that failed is not tried again in the run.**
///    With none left, the run ends. The last thing it said is then
///    the last credential's failure, which is the run's death by the
///    rule every error on the stream follows: fatality is finality.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// The subscription is out of usage.
    Usage,
    /// The credential was refused.
    Authorization,
    /// Anything else.
    Other,
}

/// What one turn has said of failing, before its result.
#[derive(Default)]
struct Evidence {
    /// A rate limit refused: and when it lifts, where it said.
    refused_until: Option<Option<f64>>,
    /// Authentication was reported failed.
    unauthorized: bool,
    /// The API failure that stood in for the main thread's answer.
    stand_in: Option<response::assistant::AssistantMessageError>,
    /// What the turn would have said of all this, in order: said
    /// after all where the turn is not a credential's failure.
    held: Vec<Result<AgenticLoopChunk, error::Error>>,
}

impl Evidence {
    /// What a FAILED turn's failure is, given its result's HTTP
    /// status, for a credential of `kind`.
    ///
    /// Read from what Claude Code reports in fields, never from an
    /// error's wording. The rules:
    ///
    /// 1. **Out of credits is usage, for either kind.** The API
    ///    failure `billing_error` is the account with nothing left to
    ///    spend: a subscription's extra usage spent, or an API key's
    ///    credits. Credits do not reset by themselves, but a key out
    ///    of them is out of usage all the same, and is told so.
    /// 2. **A subscription's limit is usage, for a token alone**: a
    ///    refused rate limit, the API failure `rate_limit`, or the
    ///    status `429`. An API key has no limit of that kind, so for
    ///    one these are the API throttling it, and are
    ///    [`Other`](Failure::Other).
    /// 3. **Then authorization**: a failed authentication, the API
    ///    failure `authentication_failed`, or the status `401`, where
    ///    neither rule above holds.
    fn judge(&self, status: Option<i64>, kind: Kind) -> Failure {
        use response::assistant::AssistantMessageError;
        // Rule 1.
        let credits = self.stand_in == Some(AssistantMessageError::BillingError);
        // Rule 2.
        let limit = self.refused_until.is_some()
            || self.stand_in == Some(AssistantMessageError::RateLimit)
            || status == Some(429);
        let usage = credits || (limit && kind == Kind::ClaudeCodeOauthToken);
        // Rule 3.
        let authorization = self.unauthorized
            || self.stand_in == Some(AssistantMessageError::AuthenticationFailed)
            || status == Some(401);
        if usage {
            Failure::Usage
        } else if authorization && !limit {
            Failure::Authorization
        } else {
            Failure::Other
        }
    }
}

/// The text the harness writes in place of a message that was in
/// flight when its process was stopped: see [`carry`].
const CONTINUE: &str = "Continue.";

/// Carry the run to its next process: put the conversation where that
/// process is to pick it up, and the ledger's messages where it is to
/// be handed them. What is returned is the session it resumes, or
/// none for a new conversation.
///
/// The rules:
///
/// 1. **Claude Code has said nothing yet in this run: begin again.**
///    The conversation is put back as it stood before the run: its
///    files are written again from the continuation the compartment
///    of the scope `instance` holds, or, for a new conversation, the session the
///    stopped process began is forgotten. Every message of the run is
///    held to be written again, in order, under the uuid it had. So
///    nothing is said twice in the conversation, and nothing is lost.
/// 2. **Claude Code has spoken: go on.** The next process resumes the
///    session on disk, which holds everything said so far. Claude
///    Code does not go on with a resumed session by itself, and the
///    message that was in flight is already in it; so in that
///    message's place the harness writes [`CONTINUE`], which is no
///    one's message and is credited to nobody. A message that was
///    written and never taken is held to be written again as it was.
/// 3. **A message's user parts are said once**: the ledger hands them
///    out the first time the message is echoed, and has none to hand
///    out the second.
async fn carry(run: &Run, progressed: bool) -> Result<Option<String>, error::Error> {
    if progressed {
        // Rule 2.
        let uuid = Uuid::new_v4().to_string();
        let line = stdin::user_message_line(vec![stdin::Block::Text { text: CONTINUE.to_owned() }], uuid.clone());
        ledger::resume(uuid, line).await;
        return Ok(session_id::session_id().await);
    }
    // Rule 1.
    ledger::restart().await;
    match &run.session_id {
        Some(session_id) => {
            if let Some(continuation) = Continuation::load(&run.instance).await.map_err(error::Error::Continuation)? {
                continuation.write().await.map_err(error::Error::Spawn)?;
            }
            Ok(Some(session_id.clone()))
        }
        None => {
            session_id::forget().await;
            Ok(None)
        }
    }
}

/// The settlement: the run closed, its locks cleared one at a time.
/// Idempotent — the graceful end runs it inline and [`Teardown`]
/// runs it again.
///
/// The writer first: from then on every enqueue is refused as
/// closed, so nothing is entered behind the ledger's clearing.
async fn close() {
    *writer::WRITER.lock().await = writer::Writer::Closed;
    ledger::clear().await;
}

/// Claude Code has gone idle: whether the run is over, and closed.
///
/// Claude Code does not exit when its work is done. It goes idle, and
/// waits on its stdin for more. So the run ends here, by this rule:
///
/// 1. **Idle is said once every message it has read is done**, and
///    not between them.
/// 2. **A message it has not read yet may be on its way.** An enqueue
///    can land in the instant before the idle is read here. So the
///    writer lock is taken, which stops every enqueue, and the ledger
///    is asked: if a message is not settled, the run is not over, and
///    Claude Code will say it is idle again when it is.
/// 3. **Otherwise the writer is closed under that same hold**, so no
///    enqueue is ever accepted into a run that has ended.
/// 4. **A Claude Code that says no lifecycle records** settles
///    nothing in the ledger. Its idle is then taken at its word.
async fn idle(lifecycle_seen: bool) -> bool {
    let mut writer = writer::WRITER.lock().await;
    if lifecycle_seen && !ledger::settled().await {
        return false;
    }
    *writer = writer::Writer::Closed;
    true
}

/// Settles the run when the stream drops, however it drops — and
/// THEN releases the run lock.
///
/// [`Drop`] cannot await, so the closing rides a spawned task; the
/// graceful path makes it a no-op. Constructed before the generator
/// and captured into it, so even a stream dropped unpolled — whose
/// body never ran a line — still settles. The [`Claim`] rides with
/// it and drops on that task's next line after the settlement: the
/// next run can only open once this one's locks are cleared, so a
/// settlement arriving late can never clear a
/// run that came after — and a request that lands meanwhile WAITS
/// for the settlement rather than being refused, because the claim
/// is marked settling before the task is spawned. Nothing interleaves — this drops exactly
/// once per run, after the generator's own inline [`close`], and
/// the next [`spawn`] can only follow the release.
struct Teardown {
    claim: Option<Claim>,
}

impl Drop for Teardown {
    fn drop(&mut self) {
        let claim = self.claim.take();
        // Settling, from this instant: a request landing while the
        // task below runs waits for it rather than being refused.
        if let Some(claim) = &claim {
            claim.settling();
        }
        tokio::spawn(async move {
            close().await;
            drop(claim);
        });
    }
}
