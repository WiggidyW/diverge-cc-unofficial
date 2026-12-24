//! The Claude Code agent.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{Effort, Tools};

/// What the agent runs: the model, how it thinks, and which of Claude
/// Code's built-in tools are on. No credential is an argument.
//
// An agent running against Claude Code.
//
// Far fewer knobs than OpenRouter's, and not because anything is
// missing: Claude Code is an agent harness in its own right, so
// the sampling decisions OpenRouter exposes are made inside it.
// What it does expose is its tools: [`tools`](Self::tools) is the
// exact set of built-ins the model is given, every switch stated,
// passed to Claude Code as `--tools`. The tools of the other kind,
// the tool containers the civilization serves it, are no argument: they
// are the ones the agent's record lists.
//
// # Credentials
//
// None is an argument. What Claude Code signs in with is in the
// agent's keyring, a tool every agent of this image declares and
// shares: see [`keyring`](crate::keyring).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, Default)]
pub struct Agent {
    /// The model to run.
    pub model: String,
    /// Whether the agent itself may change the credentials it signs
    /// in with: set the API key, and list, add and delete OAuth
    /// tokens. With `false` it signs in from its keyring and cannot
    /// change what is in it.
    pub keyring_manager: bool,
    /// Whether Claude Code's install is kept in the database, for every
    /// agent of this image to unpack: with `true`, the first container to
    /// start installs Claude Code from npm and keeps it, and the others
    /// unpack what was kept; with `false`, every container installs it
    /// from npm as it starts, and nothing is kept.
    pub use_install_cache: bool,
    /// Claude Code's built-in tools to switch on. Each one left out
    /// or `false` is off, and with `tools` left out all of them are
    /// off. The tools Diverge serves the agent, and `Skill`, are
    /// always on.
    #[serde(default)]
    pub tools: Tools,
    /// Whether to think before answering.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking: Option<bool>,
    /// How much effort to spend thinking. It means something only
    /// with `thinking` on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<Effort>,
}
