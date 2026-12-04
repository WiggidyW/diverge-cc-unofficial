//! The `command_lifecycle` records: one message sent, and how far it
//! has got.

use serde::Deserialize;

/// A `type: "command_lifecycle"` record: where one message written to
/// stdin stands. Claude Code says one each time a message's state
/// moves.
///
/// The [`command_uuid`](Self::command_uuid) is the `uuid` the message
/// was written with, so the harness knows, of every message it sent,
/// whether Claude Code took it and whether it finished: see
/// [`ledger`](crate::spawn).
///
/// Not in the source this union was first typed from: it is read here
/// from what Claude Code 2.1.322 writes.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct CommandLifecycle {
    /// Always `command_lifecycle`.
    pub r#type: CommandLifecycleType,
    /// The `uuid` of the message this is about.
    pub command_uuid: String,
    /// Where the message stands.
    pub state: CommandState,
    /// The session.
    pub session_id: Option<String>,
}

/// Where a message stands.
///
/// Open-tailed: the vocabulary is Claude Code's, and a state newer
/// than this crate is kept verbatim and treated as no change.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
#[serde(from = "String")]
pub enum CommandState {
    /// Read from stdin, and waiting its turn.
    Queued,
    /// Its turn has begun.
    Started,
    /// Its turn ended, and the message was answered.
    Completed,
    /// Its turn ended without an answer: the turn failed, or was
    /// interrupted.
    Cancelled,
    /// A state newer than this crate, preserved verbatim.
    Other(String),
}

impl From<String> for CommandState {
    fn from(value: String) -> Self {
        match value.as_str() {
            "queued" => CommandState::Queued,
            "started" => CommandState::Started,
            "completed" => CommandState::Completed,
            "cancelled" => CommandState::Cancelled,
            _ => CommandState::Other(value),
        }
    }
}

/// The `command_lifecycle` literal.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandLifecycleType {
    /// The only value.
    #[default]
    CommandLifecycle,
}
