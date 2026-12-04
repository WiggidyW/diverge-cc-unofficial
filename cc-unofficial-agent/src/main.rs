//! The `claude_code` agent, as a container.
//!
//! The program an agent container runs for a Claude Code agent: an
//! HTTP server on the container's loopback, at the port the SDK's
//! [`diverge_sdk::container_proxy::inside::port()`] names, that the proxy beside it
//! forwards the provider's asks to. `POST /run` runs the one loop the
//! container serves — a Claude Code subprocess behind [`spawn`] — and
//! streams its chunks back as server-sent events — one at a time,
//! the lock held until the run is settled, so a run after the first
//! resumes the same session and a run beside it is refused;
//! `POST /enqueue` hands the running loop messages, written to Claude
//! Code's own queue and answered at once; `--schema`, the program's one
//! argument, prints the JSON Schema of the agent value this image
//! accepts (see [`main`]); `POST /register` is that value, told once
//! for the container's life before any run — a run before it is
//! refused. Claude Code's tool calls go through the proxy's MCP
//! server, whose URL it is handed on its argv; the session it resumes
//! from, and leaves behind, is one row in the caller's database,
//! reached through the proxy's loopback pgwire — read once, the first
//! run, and written at the end of every run. The one thing cached is
//! the session id: known once, it never changes, and the files it
//! names are on disk for good, so a later run neither reads the row
//! nor writes a file.
//!
//! # Nothing of the proxy's before a request
//!
//! The proxy is not part of this image: the host injects it at
//! runtime, and it may not be up at all until a request comes. So
//! the server binds and waits, and does nothing else at startup. The
//! first thing to touch the proxy is `POST /register`, which starts
//! putting Claude Code in place from the image's database: see
//! [`install`]. Then `POST /run` itself: the agent's database, then
//! Claude Code's own MCP client. Making the [`Client`] is no I/O.
//!
//! # What is an error, and what is not
//!
//! Anything that fails before the run has said a single thing is a
//! real error — a non-`2xx`, with a JSON reason, and no stream: a
//! second run, an install that failed, an agent value that is not a
//! Claude Code agent, an empty prompt, a database that will not
//! answer, a session that will not open or whose files will not
//! write, a subprocess that will not start, and the first item of
//! the stream itself, which is pulled
//! before the response is decided. After that, FATALITY IS FINALITY:
//! an error record is held, not sent; a later chunk proves the run
//! outlived it and flushes it as a non-fatal `notification` ahead of
//! that chunk; when the stream ends with errors still held, the last
//! of them is the run's death, the fatal final chunk. The stream
//! never carries an error of its own: it is chunks, and only chunks.

mod agent;
mod claim;
mod continuation;
mod credentials;
mod keyring;
mod registration;
// The wire module carries Claude Code's COMPLETE stdout vocabulary,
// which is more than the conversion consumes — a field parsed and
// never read is the completeness, not dead code.
#[allow(dead_code)]
mod response;
mod install;
mod spawn;

use std::convert::Infallible;
use std::io::Write as _;
use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::sse::{Event, Sse};
use diverge_sdk::container_proxy::inside::Client;
use diverge_sdk::container_proxy::inside::agent::enqueue;
use diverge_sdk::container_proxy::inside::register;
use diverge_sdk::container_proxy::inside::register::response::Response;
use diverge_sdk::container_proxy::inside::agent::run;
use diverge_sdk::provider::endpoints::containers::agents::run::server::response::{
    AgenticLoopChunk, NotificationChunk,
};
use futures_util::{Stream, StreamExt as _};
use serde_json::Value;
use sqlx::PgPool;

use crate::agent::Agent;
use crate::claim::Claim;
use crate::continuation::Continuation;

/// A refusal: the status, and a JSON reason.
type Refusal = (StatusCode, Json<Value>);

/// The program: the server, or — on `--schema` — the schema.
///
/// The program takes one argument, `--schema`, and no other: exactly
/// that prints the JSON Schema of [`Agent`] on stdout and exits 0
/// ([`schema`]); no argument is the server, for the container's
/// life; anything else — another argument, or more than one — is a
/// usage line on stderr and exit 2. The image's ENTRYPOINT never
/// passes the argument. It exists so the image's `/.diverge/DIVERGE.md`,
/// whose frontmatter's `schema` is this schema and which the proxy reads for
/// what the `arguments` may be, is generated from the type the run
/// reads — `cargo run -- --schema`, by the assembler — and never
/// written by hand, so the file and the type cannot disagree.
fn main() {
    let mut arguments = std::env::args_os().skip(1);
    match (arguments.next(), arguments.next()) {
        (None, None) => {}
        (Some(argument), None) if argument == "--schema" => return schema(),
        _ => {
            usage();
            std::process::exit(2);
        }
    }
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("the runtime could not be built");
    runtime.block_on(serve());
}

/// `--schema`: the JSON Schema of [`Agent`], pretty-printed on stdout
/// with a trailing newline.
///
/// This is the one thing the program ever writes to stdout, and
/// deliberately: stdout IS the answer, read whole by the assembler
/// that writes `/.diverge/DIVERGE.md`. Either failure is said on stderr and
/// the exit is 1 — never a partial or empty schema passed off as
/// the answer: serialising, which cannot fail (a [`schemars::Schema`]
/// is a JSON value already), and the write, which can, when the
/// reader closes the pipe early.
fn schema() {
    let text = match serde_json::to_string_pretty(&schemars::schema_for!(Agent)) {
        Ok(text) => text,
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "{error}");
            std::process::exit(1);
        }
    };
    if let Err(error) = writeln!(std::io::stdout(), "{text}") {
        let _ = writeln!(std::io::stderr(), "{error}");
        std::process::exit(1);
    }
}

/// The usage line, on stderr, for arguments that are not the one.
fn usage() {
    let _ = writeln!(std::io::stderr(), "usage: cc-unofficial-agent [--schema]");
}

/// The server, for the container's life.
///
/// Bound on the loopback: the proxy is the only thing that dials it,
/// and the proxy is beside it. Nothing is installed until the agent
/// is registered: the install is kept in the image's database, which
/// is reached through the proxy.
async fn serve() {
    let app = axum::Router::new()
        .route("/register", axum::routing::post(register))
        .route("/run", axum::routing::post(run))
        .route("/enqueue", axum::routing::post(enqueue))
        .with_state(Arc::new(Client::new()));

    let listener = tokio::net::TcpListener::bind(("127.0.0.1", diverge_sdk::container_proxy::inside::port()))
        .await
        .expect("the port could not be bound");
    axum::serve(listener, app)
        .await
        .expect("the server stopped unexpectedly");
}

/// `POST /run`: the run.
///
/// Refused, in order, for what is knowable before the stream: a run
/// before the agent is registered (`409`); a run
/// beside one STREAMING (`409` — the [`Claim`], released on every
/// refusal below and otherwise by the run's settlement, so the next
/// run finds clean locks; a request that lands while a settlement
/// is still running waits for it and is never refused); Claude Code
/// failing to install (`500` — a request during the install simply
/// waits for the outcome, and one after a failed install tries it
/// again); a message with no content, or
/// content Claude Code cannot take — audio, an image in a format the
/// API does not read, a binary resource that is not such an image
/// (`400`, the whole message refused; an empty one would hang the
/// turn forever waiting); the tokens' usage not read, or every token
/// out of usage with no API key to fall back to (`500`); a database
/// that will not answer, or a session
/// row that will not open (`500`); a subprocess that will not start
/// (`500`); and the stream's FIRST item, pulled before the response
/// is decided — an error record there is the request's own failure
/// (`500`, in the record's own words), and a stream with nothing at
/// all is `empty_run` (every healthy run says at least its bill).
///
/// Then the stream: the first chunk, then every chunk as it comes,
/// with the held-error relay the crate doc states. And the estate,
/// when the stream ends: on a clean end, or a fatal end after the
/// model had spoken (any assistant chunk — a sub-agent's counts),
/// the session's files are harvested and saved as the continuation;
/// a harvest or a save that cannot happen is a fatal notification
/// instead, because the conversation ran but cannot be resumed. A
/// run that died before the model spoke saved nothing beyond what
/// the caller brought — even a resumed transcript's new prompt line
/// is not progress — and leaves the row as it was.
async fn run(
    State(client): State<Arc<Client>>,
    Json(request): Json<run::request::Request>,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, Refusal> {
    // The run is a chat run, or it is refused: this agent's image
    // declares no structured decisions, so a decision is never taken.
    // Refused before anything is claimed, so nothing is to undo.
    let request = match request {
        run::request::Request::Chat { messages } => enqueue::request::Request { messages },
        run::request::Request::StructuredDecisions(_) => {
            return Err((
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({
                    "kind": "content",
                    "error": "structured decisions are not supported by this agent",
                })),
            ));
        }
    };
    let Some(agent) = registration::registered() else {
        return Err((
            StatusCode::CONFLICT,
            Json(serde_json::json!({
                "kind": "unregistered",
                "error": "no agent has been registered",
            })),
        ));
    };
    let Ok(claim) = Claim::take().await else {
        return Err((
            StatusCode::CONFLICT,
            Json(serde_json::json!({
                "kind": "busy",
                "error": "a run is in progress",
            })),
        ));
    };
    installed(&client).await?;

    if request.messages.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "kind": "content",
                "error": "a run needs a message",
            })),
        ));
    }
    // Every message's blocks, converted, as one stdin line: the run's
    // prompt is one message to Claude Code, whichever the caller sent.
    let mut blocks = Vec::new();
    for message in &request.messages {
        match spawn::blocks(&message.content) {
            Ok(converted) => blocks.extend(converted),
            Err(error) => return Err((StatusCode::BAD_REQUEST, Json(error))),
        }
    }

    let pool = match sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .connect(&client.postgres_url(diverge_sdk::container_proxy::inside::Database::Instance))
        .await
    {
        Ok(pool) => pool,
        Err(error) => {
            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "kind": "continuation",
                    "error": error.to_string(),
                })),
            ));
        }
    };
    // The session: known already — its files on disk, nothing to
    // read and nothing to write — or, the first time, whatever the
    // row holds: nothing, a fresh conversation; or a continuation,
    // whose files are laid down now, once, and whose id is then
    // known for good.
    let session_id = match spawn::session_id().await {
        Some(session_id) => Some(session_id),
        None => match Continuation::load(&pool).await {
            Ok(None) => None,
            Ok(Some(continuation)) => {
                if let Err(error) = continuation.write().await {
                    return Err((
                        StatusCode::INTERNAL_SERVER_ERROR,
                        Json(serde_json::json!({
                            "kind": "continuation",
                            "error": error.to_string(),
                        })),
                    ));
                }
                spawn::remember(continuation.session_id.clone()).await;
                Some(continuation.session_id)
            }
            Err(error) => {
                return Err((StatusCode::INTERNAL_SERVER_ERROR, Json(error.message())));
            }
        },
    };

    // The credentials, in the order this run tries them: worked out
    // now, from the tokens' usage as the image's database has it,
    // and again at the start of every run. An agent with no token
    // keeps no usage, and reaches no database for it.
    let image = if agent.claude_code_oauth_tokens.is_empty() {
        None
    } else {
        match credentials::connect(&client).await {
            Ok(image) => Some(image),
            Err(error) => {
                return Err((
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({
                        "kind": "usage",
                        "error": error.to_string(),
                    })),
                ));
            }
        }
    };
    let order = match &image {
        Some(image) => credentials::order(image, &agent).await,
        None => Ok(credentials::key(&agent)),
    };
    let order = match order {
        Ok(order) => order,
        Err(error) => {
            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "kind": "usage",
                    "error": error.to_string(),
                })),
            ));
        }
    };
    if order.is_empty() {
        return Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({
                "kind": "credentials",
                "error": "every token is out of usage for this model, and there is no API key",
            })),
        ));
    }

    let pools = spawn::Pools { image, instance: pool.clone() };
    let stream = match spawn::spawn(agent, session_id, request.messages, blocks, claim, order, pools).await {
        Ok(stream) => stream,
        Err(error) => {
            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "kind": "spawn",
                    "error": error.to_string(),
                })),
            ));
        }
    };
    let mut stream = Box::pin(stream);

    // The first item decides. Pulled here, before the status is
    // chosen: an error record is the request's own failure; nothing
    // at all is a run that never spoke; a chunk is the stream's
    // first event.
    let first = match stream.next().await {
        None => {
            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "kind": "empty_run",
                    "error": "the run ended without producing anything",
                })),
            ));
        }
        Some(Err(error)) => {
            return Err((StatusCode::INTERNAL_SERVER_ERROR, Json(error.message())));
        }
        Some(Ok(chunk)) => chunk,
    };

    Ok(Sse::new(async_stream::stream! {
        let mut stream = stream;
        // Whether the model spoke — the salvage criterion.
        let mut progressed = assistant_chunk(&first);
        // Fatality is finality: an error is HELD, not sent — a later
        // chunk proves the run outlived it and flushes it non-fatal,
        // in arrival order; at the stream's end, only the LAST held
        // error is the death itself.
        let mut held: Vec<Value> = Vec::new();
        yield Ok(event(&first));
        while let Some(item) = stream.next().await {
            match item {
                Ok(chunk) => {
                    for message in held.drain(..) {
                        yield Ok(event(&notification(message, false)));
                    }
                    progressed |= assistant_chunk(&chunk);
                    yield Ok(event(&chunk));
                }
                Err(error) => held.push(error.message()),
            }
        }
        match held.pop() {
            None => {
                if let Err(chunk) = harvest(&pool).await {
                    yield Ok(event(&chunk));
                }
            }
            // Only the LAST error is the stream's death — fatal; the
            // ones before it flush non-fatal, as they would have had
            // anything else followed them. Then the estate, if the
            // model had spoken.
            Some(last) => {
                for message in held.drain(..) {
                    yield Ok(event(&notification(message, false)));
                }
                yield Ok(event(&notification(last, true)));
                if progressed {
                    if let Err(chunk) = harvest(&pool).await {
                        yield Ok(event(&chunk));
                    }
                }
            }
        }
    }))
}

/// `POST /register`: the `arguments`, the agent, once, for the container's life.
///
/// A value this image will not take, one with an empty credential, or
/// one with no credential at all is `400`; an agent already
/// registered is `409`, whatever the second carries — the agent
/// never changes. `200`, with the tools the agent depends on passed
/// back, is the agent held. It answers at once: putting Claude Code
/// in place starts here and goes on behind the answer, and the first
/// run waits for it.
async fn register(State(client): State<Arc<Client>>, Json(request): Json<register::request::Request>) -> Result<(StatusCode, Json<Response>), Refusal> {
    let agent: Agent = match serde_json::from_value(request.arguments) {
        Ok(agent) => agent,
        Err(error) => {
            return Err((
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({
                    "kind": "agent",
                    "error": error.to_string(),
                })),
            ));
        }
    };
    if agent.claude_code_oauth_tokens.iter().any(String::is_empty) {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "kind": "agent",
                "error": "a token of `claude_code_oauth_tokens` is empty",
            })),
        ));
    }
    if agent.anthropic_api_key.as_deref() == Some("") {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "kind": "agent",
                "error": "the argument `anthropic_api_key` is empty",
            })),
        ));
    }
    if agent.claude_code_oauth_tokens.is_empty() && agent.anthropic_api_key.is_none() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "kind": "agent",
                "error": "no credential: give `anthropic_api_key`, or at least one of `claude_code_oauth_tokens`",
            })),
        ));
    }
    // The agent's keyring first, then every dependency its arguments
    // list, in their order. One listed that is the keyring itself is
    // declared once. The agent does not read the keyring yet: it
    // signs in with the credentials of its own arguments.
    let keyring = keyring::dependency(&request.image);
    let mut dependencies = agent.dependencies.clone();
    dependencies.retain(|listed| listed != &keyring);
    dependencies.insert(0, keyring);
    match registration::register(agent) {
        Ok(()) => {
            // What it returns is the next run's to find.
            tokio::spawn(async move {
                let _ = install::prepared(&client).await;
            });
            Ok((StatusCode::OK, Json(Response { dependencies, permissions: Vec::new() })))
        }
        Err(_) => Err((
            StatusCode::CONFLICT,
            Json(serde_json::json!({
                "kind": "registered",
                "error": "the agent is registered, and it never changes",
            })),
        )),
    }
}

/// `POST /enqueue`: the proxy's batch, handed to the running
/// conversation.
///
/// The batch is one message: every message's blocks, converted, in
/// order, written as ONE user message — one user turn — whose user
/// parts are each message's under its own key, yielded when Claude
/// Code echoes it. Answered at once, nothing waiting for a turn: a
/// message with no content, or content Claude Code cannot take,
/// refuses the whole batch (`400`), checked before anything is
/// written; no run open to write to — none started, or the one there
/// was has ended — is `409` `{"kind":"closed"}`; and `204` is the
/// batch written, the messages delivered, Claude Code's to take at a
/// seam of its choosing. The install failing is the one other
/// answer.
async fn enqueue(State(client): State<Arc<Client>>, Json(request): Json<enqueue::request::Request>) -> Result<StatusCode, Refusal> {
    installed(&client).await?;
    if request.messages.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "kind": "content",
                "error": "an enqueue needs a message",
            })),
        ));
    }
    let mut blocks = Vec::new();
    for message in &request.messages {
        match spawn::blocks(&message.content) {
            Ok(converted) => blocks.extend(converted),
            Err(error) => return Err((StatusCode::BAD_REQUEST, Json(error))),
        }
    }
    match spawn::enqueue(request.messages, blocks).await {
        Ok(()) => Ok(StatusCode::NO_CONTENT),
        Err(spawn::Closed) => Err((
            StatusCode::CONFLICT,
            Json(serde_json::json!({
                "kind": "closed",
                "error": "no run is open",
            })),
        )),
    }
}

/// The install gate every endpoint stands behind: waits out an
/// in-flight install — no answer is knowable before the outcome
/// is — tries one that failed again, and turns a failure into its
/// own error body: see [`install::prepared`].
async fn installed(client: &Client) -> Result<(), Refusal> {
    install::prepared(client)
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, Json(error.message())))
}

/// The run's estate: the session's files swept into the continuation
/// and saved as the row. Keyed by the session id — known from the
/// row, or from the first record that named it. A harvest that
/// cannot happen — no record ever named the session and the request
/// resumed nothing, or the sweep or the save failed — is the fatal
/// notification the stream ends on instead.
async fn harvest(pool: &PgPool) -> Result<(), AgenticLoopChunk> {
    let session_id = match spawn::session_id().await {
        Some(session_id) => session_id,
        None => {
            return Err(notification(
                serde_json::json!({
                    "kind": "harvest",
                    "error": "no record ever named the session",
                }),
                true,
            ));
        }
    };
    let continuation = match Continuation::read(session_id).await {
        Ok(continuation) => continuation,
        Err(error) => {
            return Err(notification(
                serde_json::json!({
                    "kind": "harvest",
                    "error": error.to_string(),
                }),
                true,
            ));
        }
    };
    continuation
        .save(pool)
        .await
        .map_err(|error| notification(error.message(), true))
}

/// Whether a chunk is the model speaking — the salvage criterion:
/// any of the six assistant kinds, on ANY thread. A sub-agent
/// speaking is progress the session's files hold, so it earns the
/// harvest exactly as the main thread does.
fn assistant_chunk(chunk: &AgenticLoopChunk) -> bool {
    matches!(
        chunk,
        AgenticLoopChunk::AssistantReasoning(_)
            | AgenticLoopChunk::AssistantTextContent(_)
            | AgenticLoopChunk::AssistantImageContent(_)
            | AgenticLoopChunk::AssistantAudioContent(_)
            | AgenticLoopChunk::AssistantToolCall(_)
            | AgenticLoopChunk::AssistantRefusal(_)
    )
}

/// One chunk, as the event that carries it: its JSON as the data.
///
/// Plain data never fails to serialize, so a chunk that does names a
/// bug rather than a circumstance; it goes out as a fatal
/// notification saying so, since the stream has no other way to
/// speak.
fn event(chunk: &AgenticLoopChunk) -> Event {
    match serde_json::to_string(chunk) {
        Ok(data) => Event::default().data(data),
        Err(error) => {
            let fatal = notification(
                serde_json::json!({
                    "kind": "chunk",
                    "error": format!("a chunk would not serialize: {error}"),
                }),
                true,
            );
            Event::default().data(serde_json::to_string(&fatal).unwrap_or_default())
        }
    }
}

/// A notification chunk, its fatality the caller's verdict.
fn notification(message: Value, is_fatal: bool) -> AgenticLoopChunk {
    AgenticLoopChunk::Notification(NotificationChunk {
        r#type: Default::default(),
        is_fatal,
        message,
        meta: None,
    })
}
