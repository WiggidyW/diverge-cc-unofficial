//! What Claude Code signs in with, as the agent's keyring hands it.
//!
//! The agent holds no credential of its own. Its keyring holds them:
//! any number of Claude Code OAuth tokens, and at most one Anthropic
//! API key. A run asks the keyring for the ones to try, in the order
//! to try them, and tells it what became of each: see
//! [`keyring`](crate::keyring).

pub mod usage;

use serde::{Deserialize, Serialize};
use tokio::process::Command;

/// The variable Claude Code reads a subscription token from.
const TOKEN: &str = "CLAUDE_CODE_OAUTH_TOKEN";

/// The variable Claude Code reads an API key from.
const API_KEY: &str = "ANTHROPIC_API_KEY";

/// Which kind of credential one is, as the keyring names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// A Claude Code OAuth token: a subscription's, with usage, which
    /// the keyring keeps.
    ClaudeCodeOauthToken,
    /// The Anthropic API key: it has none.
    AnthropicApiKey,
}

/// One credential, as the keyring hands a run it.
#[derive(Clone, Deserialize)]
pub struct Credential {
    /// Which kind it is.
    pub kind: Kind,
    /// Its id in the keyring, which a report names it by.
    pub id: i64,
    /// A token's last four characters.
    #[serde(default)]
    ending: Option<String>,
    /// The credential itself.
    credential: String,
}

impl Credential {
    /// Give `command` this credential, and no other: both variables
    /// are cleared first, since Claude Code prefers a key to a token
    /// wherever it finds both.
    pub fn give(&self, command: &mut Command) {
        command.env_remove(TOKEN).env_remove(API_KEY);
        match self.kind {
            Kind::ClaudeCodeOauthToken => command.env(TOKEN, &self.credential),
            Kind::AnthropicApiKey => command.env(API_KEY, &self.credential),
        };
    }

    /// What the credential is called wherever it is spoken of: its
    /// kind and its id, and a token's ending. Never its value.
    pub fn name(&self) -> String {
        match (self.kind, &self.ending) {
            (Kind::ClaudeCodeOauthToken, Some(ending)) => format!("claude_code_oauth_token {} (…{ending})", self.id),
            (Kind::ClaudeCodeOauthToken, None) => format!("claude_code_oauth_token {}", self.id),
            (Kind::AnthropicApiKey, _) => format!("anthropic_api_key {}", self.id),
        }
    }
}
