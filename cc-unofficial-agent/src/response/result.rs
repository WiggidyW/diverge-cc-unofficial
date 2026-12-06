//! The `result` records: how a turn ended.

use serde::Deserialize;

use super::system::FastModeState;

/// A `type: "result"` record: the turn's verdict and its bill.
///
/// Two arms, which is the source's own shape — one success schema,
/// one error schema whose `subtype` is a four-value enum. Untagged,
/// with the literals as marker fields, like every union here.
///
/// # It is not always the last word
///
/// A result can be HELD BACK while background agents still run, then
/// flushed after later records; and even an unheld one is followed by
/// `session_state_changed`, late task notifications, and prompt
/// suggestions. The authoritative turn-over signal is
/// [`session_state_changed { state: idle }`](super::system::System::SessionStateChanged),
/// not this record's arrival.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Result {
    /// The turn finished.
    Success {
        /// Always `result`.
        r#type: ResultType,
        /// Always `success`.
        subtype: SuccessSubtype,
        /// Wall-clock, whole turn.
        duration_ms: f64,
        /// Wall-clock inside API calls.
        duration_api_ms: f64,
        /// Whether the final assistant message was an API failure —
        /// a "success" carries the shape, not the verdict.
        is_error: bool,
        /// The HTTP status of the API failure the turn ended on, when
        /// it ended on one. Read from what 2.1.322 writes.
        api_error_status: Option<i64>,
        /// How many turns ran.
        num_turns: u64,
        /// The final assistant message's text.
        result: String,
        /// Why generation stopped, as the API worded it.
        stop_reason: Option<String>,
        /// The bill.
        total_cost_usd: f64,
        /// Every tool call a permission rule refused.
        permission_denials: Vec<PermissionDenial>,
        /// The structured output, when one was requested — whatever
        /// shape the caller's schema gave it.
        structured_output: Option<serde_json::Value>,
        /// Fast mode's state, when the feature is in play.
        fast_mode_state: Option<FastModeState>,
        /// The record's own id.
        uuid: String,
        /// The session.
        session_id: String,
    },
    /// The turn ended badly; [`ResultError::subtype`] says how.
    Error(ResultError),
}

/// The `result` literal.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ResultType {
    /// The only value.
    #[default]
    Result,
}

/// The `success` literal.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum SuccessSubtype {
    /// The only value.
    #[default]
    Success,
}

/// An error result: the success fields minus the answer, plus the
/// reasons. One shape for the four subtypes because the source gives
/// them one schema; which cap was hit is
/// [`subtype`](Self::subtype)'s knowledge.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ResultError {
    /// Always `result`.
    pub r#type: ResultType,
    /// Which way the turn ended.
    pub subtype: ResultErrorSubtype,
    /// Wall-clock, whole turn.
    pub duration_ms: f64,
    /// Wall-clock inside API calls.
    pub duration_api_ms: f64,
    /// Whether the last assistant message was an API failure.
    pub is_error: bool,
    /// The HTTP status of the API failure the turn ended on, when it
    /// ended on one. Read from what 2.1.322 writes.
    pub api_error_status: Option<i64>,
    /// How many turns ran.
    pub num_turns: u64,
    /// Why generation stopped, as the API worded it.
    pub stop_reason: Option<String>,
    /// The bill.
    pub total_cost_usd: f64,
    /// Every tool call a permission rule refused.
    pub permission_denials: Vec<PermissionDenial>,
    /// What went wrong, in words — the cap's message, then whatever
    /// the error log held.
    pub errors: Vec<String>,
    /// Fast mode's state, when the feature is in play.
    pub fast_mode_state: Option<FastModeState>,
    /// The record's own id.
    pub uuid: String,
    /// The session.
    pub session_id: String,
}

/// The four ways a turn ends badly — the error schema's own
/// `subtype` enum.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ResultErrorSubtype {
    /// The turn died mid-flight.
    ErrorDuringExecution,
    /// The turn hit the turn cap.
    ErrorMaxTurns,
    /// The turn hit the budget cap.
    ErrorMaxBudgetUsd,
    /// The turn never produced valid structured output.
    ErrorMaxStructuredOutputRetries,
}

/// One tool call a permission rule refused.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct PermissionDenial {
    /// The tool.
    pub tool_name: String,
    /// The call.
    pub tool_use_id: String,
    /// What it was called with.
    pub tool_input: indexmap::IndexMap<String, serde_json::Value>,
}

impl ResultError {
    /// The failure as a notification's (or an HTTP error's) message
    /// body.
    pub fn message(&self) -> serde_json::Value {
        serde_json::json!({
            "kind": self.subtype.as_str(),
            "errors": self.errors,
        })
    }

}

impl ResultErrorSubtype {
    /// The wire literal.
    pub fn as_str(self) -> &'static str {
        match self {
            ResultErrorSubtype::ErrorDuringExecution => {
                "error_during_execution"
            }
            ResultErrorSubtype::ErrorMaxTurns => "error_max_turns",
            ResultErrorSubtype::ErrorMaxBudgetUsd => {
                "error_max_budget_usd"
            }
            ResultErrorSubtype::ErrorMaxStructuredOutputRetries => {
                "error_max_structured_output_retries"
            }
        }
    }
}
