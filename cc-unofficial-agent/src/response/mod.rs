//! Everything Claude Code writes on its stream-json stdout.
//!
//! The harness runs `claude -p --output-format stream-json --verbose`
//! and reads NDJSON: one JSON record per line, guaranteed parseable —
//! Claude Code installs a stdout guard that diverts anything else to
//! stderr. These are those records, typed from the source's own
//! schemas: the full `StdoutMessage` union, including the members
//! only other transports or flags ever send, because a reader of the
//! union reads all of it.
//!
//! # Strict about what it knows, and silent about what it does not
//!
//! The union was typed against one version of Claude Code, 2.1.246 —
//! and the source's own schema-escaping emissions
//! (`system/bridge_state`, `task_progress.workflow_progress`, the
//! `auto` permission mode) are typed as KNOWN. The image no longer
//! pins that version: it installs the latest, which says kinds of
//! record this union has never heard of. The rules:
//!
//! 1. **A kind this union knows is held to its shape.** A line whose
//!    `type` is a known record's, and for a `system` record whose
//!    `subtype` is a known one's, and that does not parse as it, is
//!    the run's parse error.
//! 2. **A kind it does not know is skipped**, and is no error: see
//!    [`unknown`]. Such a record is narration this harness has no use
//!    for, and an error for it would be a notification on every run,
//!    and the run's death where it happened to be the last thing
//!    said.
//! 3. **Unknown FIELDS pass**, as they do through the source's own
//!    non-strict schemas.
//! 4. **The tokens spent are not typed.** The harness keeps no count
//!    of what a run spends, so those counts pass as unknown fields
//!    do: an API message's `usage`, a `message_delta`'s, a
//!    `result`'s `usage` and `modelUsage`, and a background task's
//!    `total_tokens`. The sizes of the conversation, in tokens, that
//!    a compaction or a context-management edit reports stay typed.
//!
//! # Reading order matters less than it looks
//!
//! `system/init` opens every TURN, not every process; assistant and
//! user messages arrive one content block per record; a `result` can
//! be held back past later records while background agents drain;
//! and the authoritative turn-over signal is
//! `system/session_state_changed { state: idle }`. Each type's docs
//! carry the details.

pub mod assistant;
pub mod auth_status;
pub mod command_lifecycle;
pub mod control;
pub mod keep_alive;
pub mod message;
pub mod prompt_suggestion;
pub mod rate_limit_event;
pub mod result;
pub mod stream_event;
pub mod streamlined;
pub mod system;
pub mod tool_progress;
pub mod tool_use_summary;
pub mod user;

use diverge_sdk::provider::endpoints::containers::agents::run::server::response;
use serde::Deserialize;

/// One line of stdout, whichever record it is — the source's
/// `StdoutMessage` union, whole.
///
/// Untagged, the way this crate models unions: every record carries
/// its own `type` literal as a marker field (and its `subtype` where
/// it has one), so a record is self-describing wherever it travels —
/// nested inside another record just as at the top of a line — and
/// only the right variant can accept a given literal. What a tagged
/// parent would have hoisted out of the child stays on the child,
/// which is where the source's schemas put it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum StdoutMessage {
    /// The run narrating itself; see [`system::System`] for the subtypes.
    System(system::System),
    /// One block of what the model said.
    Assistant(assistant::Assistant),
    /// One block of what went back to it.
    User(user::User),
    /// How the turn ended; see [`result::Result`] for the subtypes.
    Result(result::Result),
    /// A raw API streaming event, with `--include-partial-messages`.
    StreamEvent(stream_event::StreamEvent),
    /// A long tool run's heartbeat, on remote builds.
    ToolProgress(tool_progress::ToolProgress),
    /// Tool calls, summarized after the fact.
    ToolUseSummary(tool_use_summary::ToolUseSummary),
    /// Subscription rate limits moving.
    RateLimitEvent(rate_limit_event::RateLimitEvent),
    /// Authentication narrated, with `--enable-auth-status`.
    AuthStatus(auth_status::AuthStatus),
    /// A suggested follow-up, when suggestions are on.
    PromptSuggestion(prompt_suggestion::PromptSuggestion),
    /// An ask travelling outward — a permission or sandbox prompt.
    ControlRequest(control::ControlRequest),
    /// The answer to an ask that arrived on stdin.
    ControlResponse(control::ControlResponse),
    /// An open ask, withdrawn.
    ControlCancelRequest(control::ControlCancelRequest),
    /// A transport heartbeat carrying nothing.
    KeepAlive(keep_alive::KeepAlive),
    /// The internal terse mode's text record.
    StreamlinedText(streamlined::StreamlinedText),
    /// The internal terse mode's tool summary record.
    StreamlinedToolUseSummary(streamlined::StreamlinedToolUseSummary),
    /// One message sent, and how far it has got.
    CommandLifecycle(command_lifecycle::CommandLifecycle),
}

impl StdoutMessage {
    /// This record, as the chunks it means — pure dispatch, the
    /// silent kinds enumerated.
    ///
    /// Only two records speak chunks: the assistant's content and
    /// the user's tool results. Everything else is narration,
    /// transport, or machinery the harness already consumed — the
    /// result (its verdict is the reader's: an error result travels
    /// as the stream's error, and nothing of it converts), `system`
    /// (every subtype but a compaction's boundary, which is a
    /// notification, never fatal: see
    /// [`system::CompactMetadata::into_chunks`]), stream events (never
    /// requested: no `--include-partial-messages`), tool progress
    /// and summaries, rate-limit and auth narration, prompt
    /// suggestions, the control records (the reader taps
    /// `control_response` before conversion runs), keepalives, and
    /// the terse mode's records. Replays are the reader's too: its
    /// tap resolves and marks them first, and
    /// [`user::User::into_chunks`] skips them.
    pub fn into_chunks(
        self,
        chunks: &mut Vec<response::AgenticLoopChunk>,
    ) {
        match self {
            StdoutMessage::Assistant(record) => {
                record.into_chunks(chunks);
            }
            StdoutMessage::User(record) => record.into_chunks(chunks),
            StdoutMessage::System(system::System::CompactBoundary {
                compact_metadata,
                ..
            }) => compact_metadata.into_chunks(chunks),
            StdoutMessage::Result(_)
            | StdoutMessage::System(_)
            | StdoutMessage::StreamEvent(_)
            | StdoutMessage::ToolProgress(_)
            | StdoutMessage::ToolUseSummary(_)
            | StdoutMessage::RateLimitEvent(_)
            | StdoutMessage::AuthStatus(_)
            | StdoutMessage::PromptSuggestion(_)
            | StdoutMessage::ControlRequest(_)
            | StdoutMessage::ControlResponse(_)
            | StdoutMessage::ControlCancelRequest(_)
            | StdoutMessage::KeepAlive(_)
            | StdoutMessage::StreamlinedText(_)
            | StdoutMessage::StreamlinedToolUseSummary(_)
            | StdoutMessage::CommandLifecycle(_) => {}
        }
    }
}

/// Every `type` a record of the union has.
const TYPES: [&str; 17] = [
    "system",
    "assistant",
    "user",
    "result",
    "stream_event",
    "tool_progress",
    "tool_use_summary",
    "rate_limit_event",
    "auth_status",
    "prompt_suggestion",
    "control_request",
    "control_response",
    "control_cancel_request",
    "keep_alive",
    "streamlined_text",
    "streamlined_tool_use_summary",
    "command_lifecycle",
];

/// Every `subtype` a `system` record of the union has.
const SYSTEM_SUBTYPES: [&str; 16] = [
    "init",
    "compact_boundary",
    "status",
    "post_turn_summary",
    "api_retry",
    "local_command_output",
    "hook_started",
    "hook_progress",
    "hook_response",
    "task_started",
    "task_progress",
    "task_notification",
    "session_state_changed",
    "files_persisted",
    "elicitation_complete",
    "bridge_state",
];

/// What a line says it is, and nothing else of it.
#[derive(Deserialize)]
struct Kind {
    r#type: Option<String>,
    subtype: Option<String>,
}

/// Whether `line`, which did not parse as a [`StdoutMessage`], is a
/// kind of record this union does not know: rule 2 of the module. It
/// is one where it is a JSON object whose `type` is none of the
/// union's, or whose `type` is `system` and whose `subtype` is none
/// of that record's. A line that is no JSON object, or has no `type`,
/// is not: that is a line gone wrong, and an error.
pub fn unknown(line: &str) -> bool {
    let Ok(kind) = serde_json::from_str::<Kind>(line) else {
        return false;
    };
    let Some(r#type) = kind.r#type else {
        return false;
    };
    if !TYPES.contains(&r#type.as_str()) {
        return true;
    }
    r#type == "system" && kind.subtype.is_some_and(|subtype| !SYSTEM_SUBTYPES.contains(&subtype.as_str()))
}
