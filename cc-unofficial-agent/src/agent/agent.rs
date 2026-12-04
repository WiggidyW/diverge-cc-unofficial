//! The Claude Code agent.

use diverge_sdk::shared::containers::dependencies::Template;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{Effort, Tools};

/// An agent running against Claude Code.
///
/// Far fewer knobs than OpenRouter's, and not because anything is
/// missing: Claude Code is an agent harness in its own right, so
/// the sampling decisions OpenRouter exposes are made inside it.
/// What it does expose is its tools: [`tools`](Self::tools) is the
/// exact set of built-ins the model is given, every switch stated,
/// passed to Claude Code as `--tools`;
/// [`dependencies`](Self::dependencies) is the other kind, the tool
/// containers the agent asks the caller to run for it.
///
/// # Credentials
///
/// Two kinds, each named for the environment variable Claude Code
/// reads it from:
/// [`claude_code_oauth_tokens`](Self::claude_code_oauth_tokens), any
/// number of subscription tokens, and
/// [`anthropic_api_key`](Self::anthropic_api_key), at most one API
/// key. There is at least one credential: a token, or the key.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, Default)]
#[schemars(extend("anyOf" = [
    { "required": ["anthropic_api_key"], "properties": { "anthropic_api_key": { "type": "string" } } },
    { "properties": { "claude_code_oauth_tokens": { "minItems": 1 } } }
]))]
pub struct Agent {
    /// The model to run.
    pub model: String,
    /// Subscription tokens, each the long-lived token `claude
    /// setup-token` prints for a Claude subscription: what Claude Code
    /// reads from `CLAUDE_CODE_OAUTH_TOKEN`. Any number, in any order;
    /// none is empty. A subscription has a usage limit, so several may
    /// be given, and a run starts on the least used. The list is
    /// required, and may be empty where there is an
    /// [`anthropic_api_key`](Self::anthropic_api_key).
    pub claude_code_oauth_tokens: Vec<String>,
    /// An Anthropic API key: what Claude Code reads from
    /// `ANTHROPIC_API_KEY`. At most one, since a key has no usage
    /// limit of a subscription's kind: it is what a run falls back to
    /// when no token will do. Not empty. Absent is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anthropic_api_key: Option<String>,
    /// Whether the agent may manage the credentials in its keyring:
    /// set the API key, and list, add and delete OAuth tokens. The
    /// agent has the keyring either way. `false` leaves it no tool of
    /// the keyring's to call. Required: neither is the default.
    pub keyring_manager: bool,
    /// The switchable built-in tools — each absent or `false` is
    /// off, and the whole structure absent is every tool off. The
    /// MCP tools and `Skill` are on regardless; see [`Tools`].
    #[serde(default)]
    pub tools: Tools,
    /// Whether to think before answering.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking: Option<bool>,
    /// How much effort to spend thinking. Meaningful only with
    /// [`thinking`](Self::thinking) on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<Effort>,
    /// The tool containers this agent depends on, each a dependency
    /// tool template the caller deploys and serves to it as an MCP
    /// server, exactly as the SDK's [`Template`] states one: that
    /// type's JSON Schema is what `--schema` prints for this member,
    /// in `/.diverge/DIVERGE.md`, and this list, unchanged, is what the
    /// registration answers — one schema, from the one type, at both.
    /// Absent is none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dependencies: Vec<Template>,
}
