//! The keyring's six tools.
//!
//! One sets the Anthropic API key. Three keep the Claude Code OAuth
//! tokens: list them, add one, delete one. Two list the runs made on
//! a credential: an OAuth token's, and the API key's. Nothing here
//! returns a credential: the API key is never read back, and an
//! OAuth token is listed by its id and its last four characters.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::failure::Failure;
use crate::server::State;

/// `set_anthropic_api_key`: the tool's name.
pub const SET_ANTHROPIC_API_KEY: &str = "set_anthropic_api_key";

/// `set_anthropic_api_key`, as `tools/list` states it.
pub const SET_ANTHROPIC_API_KEY_DESCRIPTION: &str = "Set the Anthropic API key the Claude Code agents sign in with, in place of \
any that was set before. The key is kept, and is never returned by any tool. The runs of the key it replaces are deleted \
with it, for good.";

/// `list_claude_code_oauth_tokens`: the tool's name.
pub const LIST_CLAUDE_CODE_OAUTH_TOKENS: &str = "list_claude_code_oauth_tokens";

/// `list_claude_code_oauth_tokens`, as `tools/list` states it.
pub const LIST_CLAUDE_CODE_OAUTH_TOKENS_DESCRIPTION: &str = "List the Claude Code OAuth tokens the Claude Code agents sign in with, oldest first. Each is given by its `id`, which `delete_claude_code_oauth_token` takes, the last four characters of the token as `ending`, when it was `added`, and its `usage` in the current interval: the fraction of its subscription `used`, when the interval ends as `resets_at`, when usage was last `reported_at`, and the models it is `exhausted` for. Once the interval has ended, `used` is 0, `resets_at` is null and `exhausted` is empty. The tokens themselves are never returned.";

/// `add_claude_code_oauth_token`: the tool's name.
pub const ADD_CLAUDE_CODE_OAUTH_TOKEN: &str = "add_claude_code_oauth_token";

/// `add_claude_code_oauth_token`, as `tools/list` states it.
pub const ADD_CLAUDE_CODE_OAUTH_TOKEN_DESCRIPTION: &str = "Add one Claude Code OAuth token, as `claude setup-token` prints one, \
to the ones the Claude Code agents sign in with. Returns its `id`. A token that is there already is not added twice: its `id` \
is returned.";

/// `delete_claude_code_oauth_token`: the tool's name.
pub const DELETE_CLAUDE_CODE_OAUTH_TOKEN: &str = "delete_claude_code_oauth_token";

/// `delete_claude_code_oauth_token`, as `tools/list` states it.
pub const DELETE_CLAUDE_CODE_OAUTH_TOKEN_DESCRIPTION: &str = "Delete one Claude Code OAuth token, by the `id` \
`list_claude_code_oauth_tokens` gives it. Its runs are deleted with it, for good.";

/// `list_claude_code_oauth_token_runs`: the tool's name.
pub const LIST_CLAUDE_CODE_OAUTH_TOKEN_RUNS: &str = "list_claude_code_oauth_token_runs";

/// `list_claude_code_oauth_token_runs`, as `tools/list` states it.
pub const LIST_CLAUDE_CODE_OAUTH_TOKEN_RUNS_DESCRIPTION: &str = "List the runs made on one Claude Code OAuth token, by the \
token's `id`, newest first, at most `limit` of them. Each run has its `index`, when it began as `at`, and its `status`: `success`, \
`authorization_failure` or `usage_limited`. A failure also has `partial`: true where the run had gone some way before it \
failed, false where it failed up front. To read further back, give the `index` of the oldest run you have as `before_index`.";

/// `list_anthropic_api_key_runs`: the tool's name.
pub const LIST_ANTHROPIC_API_KEY_RUNS: &str = "list_anthropic_api_key_runs";

/// `list_anthropic_api_key_runs`, as `tools/list` states it.
pub const LIST_ANTHROPIC_API_KEY_RUNS_DESCRIPTION: &str = "List the runs made on the Anthropic API key that is set now, newest \
first, at most `limit` of them. Each run has its `index`, when it began as `at`, and its `status`: `success`, \
`authorization_failure` or `usage_limited`. A failure also has `partial`: true where the run had gone some way before it \
failed, false where it failed up front. To read further back, give the `index` of the oldest run you have as `before_index`.";

/// The most runs one call lists.
const MOST: u32 = 1000;

/// `set_anthropic_api_key`'s parameters.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetAnthropicApiKey {
    /// The Anthropic API key. Not empty.
    pub anthropic_api_key: String,
}

/// `list_claude_code_oauth_tokens`'s parameters: none.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListClaudeCodeOauthTokens {}

/// `add_claude_code_oauth_token`'s parameters.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddClaudeCodeOauthToken {
    /// The Claude Code OAuth token. Not empty.
    pub claude_code_oauth_token: String,
}

/// `delete_claude_code_oauth_token`'s parameters.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteClaudeCodeOauthToken {
    /// The token's id, as `list_claude_code_oauth_tokens` gives it.
    pub id: i64,
}

/// `list_claude_code_oauth_token_runs`'s parameters.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListClaudeCodeOauthTokenRuns {
    /// The token's id, as `list_claude_code_oauth_tokens` gives it.
    pub id: i64,
    /// The most runs to list: at least 1, and at most 1000.
    #[schemars(range(min = 1, max = 1000))]
    pub limit: u32,
    /// List only runs older than the run of this index. Absent
    /// lists from the newest.
    #[serde(default)]
    pub before_index: Option<i64>,
}

/// `list_anthropic_api_key_runs`'s parameters.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListAnthropicApiKeyRuns {
    /// The most runs to list: at least 1, and at most 1000.
    #[schemars(range(min = 1, max = 1000))]
    pub limit: u32,
    /// List only runs older than the run of this index. Absent
    /// lists from the newest.
    #[serde(default)]
    pub before_index: Option<i64>,
}

/// What a tool with nothing to say answers: an empty object.
#[derive(Debug, Clone, Serialize)]
pub struct Done {}

/// `list_claude_code_oauth_tokens`'s answer.
#[derive(Debug, Clone, Serialize)]
pub struct ClaudeCodeOauthTokens {
    /// The OAuth tokens, oldest first.
    pub claude_code_oauth_tokens: Vec<ClaudeCodeOauthToken>,
}

/// One OAuth token, as it is listed.
#[derive(Debug, Clone, Serialize)]
pub struct ClaudeCodeOauthToken {
    /// Its id.
    pub id: i64,
    /// The token's last four characters.
    pub ending: String,
    /// When it was added, RFC 3339, in UTC.
    pub added: String,
    /// What is known of its subscription's usage.
    pub usage: Usage,
}

/// What is known of a token's subscription's usage: what the agents
/// that ran on it last reported.
#[derive(Debug, Clone, Serialize)]
pub struct Usage {
    /// The fraction used, `0` to `1`, in this interval: `0` once its
    /// reset has passed, and for a token nobody has reported on.
    pub used: f64,
    /// When this interval ends and the usage resets, RFC 3339, in
    /// UTC; `null` where none was reported, and once it has passed.
    pub resets_at: Option<String>,
    /// When usage was last reported, RFC 3339, in UTC; `null` for a
    /// token nobody has reported on.
    pub reported_at: Option<String>,
    /// The models the token is refusing for want of usage, in this
    /// interval: empty once `resets_at` has passed.
    pub exhausted: Vec<String>,
}

/// `add_claude_code_oauth_token`'s answer.
#[derive(Debug, Clone, Serialize)]
pub struct Added {
    /// The token's id.
    pub id: i64,
}

/// Set the API key.
pub async fn set_anthropic_api_key(state: &State, parameters: SetAnthropicApiKey) -> Result<Done, Failure> {
    if parameters.anthropic_api_key.is_empty() {
        return Err(Failure::Empty("anthropic_api_key"));
    }
    state.store.set_api_key(state.civilization.client(), &parameters.anthropic_api_key).await?;
    Ok(Done {})
}

/// List the OAuth tokens.
pub async fn list_claude_code_oauth_tokens(state: &State) -> Result<ClaudeCodeOauthTokens, Failure> {
    let listed = state.store.list(state.civilization.client()).await?;
    let mut claude_code_oauth_tokens = Vec::with_capacity(listed.len());
    for token in listed {
        claude_code_oauth_tokens.push(ClaudeCodeOauthToken {
            id: token.id,
            ending: token.ending,
            added: token.added,
            usage: Usage { used: token.used, resets_at: token.resets_at, reported_at: token.reported_at, exhausted: token.exhausted },
        });
    }
    Ok(ClaudeCodeOauthTokens { claude_code_oauth_tokens })
}

/// Add an OAuth token.
pub async fn add_claude_code_oauth_token(state: &State, parameters: AddClaudeCodeOauthToken) -> Result<Added, Failure> {
    if parameters.claude_code_oauth_token.is_empty() {
        return Err(Failure::Empty("claude_code_oauth_token"));
    }
    Ok(Added { id: state.store.add(state.civilization.client(), &parameters.claude_code_oauth_token).await? })
}

/// Delete an OAuth token.
pub async fn delete_claude_code_oauth_token(state: &State, parameters: DeleteClaudeCodeOauthToken) -> Result<Done, Failure> {
    if state.store.delete(state.civilization.client(), parameters.id).await? {
        Ok(Done {})
    } else {
        Err(Failure::NoToken(parameters.id))
    }
}

/// The answer of the two tools that list runs.
#[derive(Debug, Clone, Serialize)]
pub struct Runs {
    /// The runs, newest first.
    pub runs: Vec<Run>,
}

/// One run, as it is listed.
#[derive(Debug, Clone, Serialize)]
pub struct Run {
    /// Its index: a number that tells it from every other run, and
    /// grows with time. It is no id: ids are the credentials'.
    pub index: i64,
    /// When it began, RFC 3339, in UTC.
    pub at: String,
    /// How it ended: `success`, `authorization_failure` or
    /// `usage_limited`.
    pub status: String,
    /// For a failure, whether the run had gone some way before it
    /// failed: `false` is a failure up front. Absent for a success.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub partial: Option<bool>,
}

/// `limit`, held to 1 through [`MOST`].
fn limit(limit: u32) -> Result<i64, Failure> {
    if limit == 0 || limit > MOST {
        return Err(Failure::Parameters(format!("`limit` is at least 1 and at most {MOST}")));
    }
    Ok(i64::from(limit))
}

/// Runs, as they are listed.
fn listed(runs: Vec<crate::store::Run>) -> Runs {
    Runs { runs: runs.into_iter().map(|run| Run { index: run.index, at: run.at, status: run.status, partial: run.partial }).collect() }
}

/// List the runs of one OAuth token.
pub async fn list_claude_code_oauth_token_runs(state: &State, parameters: ListClaudeCodeOauthTokenRuns) -> Result<Runs, Failure> {
    let limit = limit(parameters.limit)?;
    if !state.store.exists(state.civilization.client(), parameters.id).await? {
        return Err(Failure::NoToken(parameters.id));
    }
    Ok(listed(state.store.runs_of_oauth_token(state.civilization.client(), parameters.id, parameters.before_index, limit).await?))
}

/// List the runs of the API key that is set now.
pub async fn list_anthropic_api_key_runs(state: &State, parameters: ListAnthropicApiKeyRuns) -> Result<Runs, Failure> {
    let limit = limit(parameters.limit)?;
    Ok(listed(state.store.runs_of_api_key(state.civilization.client(), parameters.before_index, limit).await?))
}
