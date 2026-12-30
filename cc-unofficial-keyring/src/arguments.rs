//! What the tool takes as its arguments.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Which Claude Code agents the keyring is for.
//
// The tool holds the credentials Claude Code signs in with: one
// Anthropic API key, and any number of Claude Code OAuth tokens. It is
// one for every agent that has it or names it with the same template.
// Its tools are for whoever has it, and its API is for the agents of
// the image named here: see [`api`](crate::api).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Arguments {
    /// The digest of the Claude Code agent image whose agents sign in
    /// from this keyring, as `sha256:…`. A different digest is a
    /// different keyring, with credentials of its own.
    pub cc_agent_digest: String,
}
