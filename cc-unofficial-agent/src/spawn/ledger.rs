//! The run's ledger: every message sent to Claude Code, and how far
//! each has got.

use diverge_sdk::container_proxy::inside::agent::run::request::Message;
use tokio::sync::Mutex;

use crate::response::command_lifecycle::CommandState;

/// One message of the run: the prompt it started on, a batch enqueued
/// into it, or a line the harness wrote itself.
pub struct Entry {
    /// The `uuid` its line carries: what Claude Code's lifecycle
    /// records and its replay echo name it by.
    pub uuid: String,
    /// The line, as written to stdin: kept so it can be written again
    /// to another process.
    pub line: String,
    /// The proxy's messages the line was made of, whose user parts
    /// are emitted when Claude Code takes the line. Taken out when
    /// they are emitted, so they are emitted once. Empty for the
    /// run's prompt, whose parts open the stream, and for a line the
    /// harness wrote itself.
    pub messages: Vec<Message>,
    /// How far it has got.
    pub state: State,
    /// Whether Claude Code has echoed it: it is in the conversation.
    pub echoed: bool,
}

/// How far a message has got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Not written to any process yet, or to be written again to the
    /// next one.
    Held,
    /// Written to the process's stdin.
    Written,
    /// Read by Claude Code, and waiting its turn.
    Queued,
    /// Its turn has begun.
    Started,
    /// Its turn ended, and it was answered.
    Completed,
    /// Its turn ended without an answer.
    Cancelled,
}

impl State {
    /// Whether Claude Code is done with the message.
    fn settled(self) -> bool {
        matches!(self, State::Completed | State::Cancelled)
    }
}

/// The ledger: the run's messages, in the order they were sent.
///
/// The rules:
///
/// 1. **One run's.** [`open`] empties it and enters the run's prompt;
///    [`clear`] empties it when the run ends.
/// 2. **Entered under the writer lock, before the write**, so no
///    record of Claude Code's can name a message that is not here.
/// 3. **Its own lock, held for one change and never across a write**,
///    so the reader, which takes it on every lifecycle record and
///    every echo, never waits on an enqueue blocked on a full stdin
///    pipe. Where both locks are held, the writer's is taken first.
static LEDGER: Mutex<Vec<Entry>> = Mutex::const_new(Vec::new());

/// Begin a run's ledger with its prompt, not yet written.
pub async fn open(uuid: String, line: String) {
    let mut ledger = LEDGER.lock().await;
    ledger.clear();
    ledger.push(Entry { uuid, line, messages: Vec::new(), state: State::Held, echoed: false });
}

/// Enter one message.
pub async fn push(entry: Entry) {
    LEDGER.lock().await.push(entry);
}

/// Take a message back out: its write failed.
pub async fn remove(uuid: &str) {
    LEDGER.lock().await.retain(|entry| entry.uuid != uuid);
}

/// Empty the ledger: the run has ended.
pub async fn clear() {
    LEDGER.lock().await.clear();
}

/// Every line not yet written to the process, in order, each marked
/// written: what a process is handed when it starts.
pub async fn take_held() -> Vec<String> {
    let mut ledger = LEDGER.lock().await;
    let mut lines = Vec::new();
    for entry in ledger.iter_mut().filter(|entry| entry.state == State::Held) {
        entry.state = State::Written;
        lines.push(entry.line.clone());
    }
    lines
}

/// A lifecycle record: the message `uuid` has moved to `state`. A
/// message that is not here, or a state this crate does not know,
/// changes nothing.
pub async fn moved(uuid: &str, state: &CommandState) {
    let state = match state {
        CommandState::Queued => State::Queued,
        CommandState::Started => State::Started,
        CommandState::Completed => State::Completed,
        CommandState::Cancelled => State::Cancelled,
        CommandState::Other(_) => return,
    };
    let mut ledger = LEDGER.lock().await;
    if let Some(entry) = ledger.iter_mut().find(|entry| entry.uuid == uuid) {
        entry.state = state;
    }
}

/// Claude Code echoed the message `uuid`: it is in the conversation.
/// What is returned is the proxy's messages whose user parts are now
/// to be emitted: all of them the first time, and none after.
pub async fn echoed(uuid: &str) -> Vec<Message> {
    let mut ledger = LEDGER.lock().await;
    match ledger.iter_mut().find(|entry| entry.uuid == uuid) {
        Some(entry) => {
            entry.echoed = true;
            std::mem::take(&mut entry.messages)
        }
        None => Vec::new(),
    }
}

/// Whether Claude Code is done with every message of the run.
pub async fn settled() -> bool {
    LEDGER.lock().await.iter().all(|entry| entry.state.settled())
}

/// The run begins again in another process: every message Claude
/// Code is not done with is held, to be written again.
pub async fn restart() {
    let mut ledger = LEDGER.lock().await;
    for entry in ledger.iter_mut().filter(|entry| !entry.state.settled()) {
        entry.state = State::Held;
    }
}

/// The run goes on in another process, which resumes the session.
///
/// A message that was in flight and is in the conversation is done
/// with: the line `line`, under `uuid`, is held in its place. With no
/// such message the line is held first. Every other message Claude
/// Code had not finished is held, to be written again as it was.
pub async fn resume(uuid: String, line: String) {
    let mut ledger = LEDGER.lock().await;
    let mut place = 0;
    for (index, entry) in ledger.iter_mut().enumerate() {
        match entry.state {
            State::Started if entry.echoed => {
                entry.state = State::Cancelled;
                place = index + 1;
            }
            State::Written | State::Queued | State::Started => entry.state = State::Held,
            State::Held | State::Completed | State::Cancelled => {}
        }
    }
    ledger.insert(place, Entry { uuid, line, messages: Vec::new(), state: State::Held, echoed: false });
}
