//! The keyring's four tools.
//!
//! One sets the API key. Three keep the OAuth tokens: list them, add
//! one, delete one. Nothing here returns a credential: the API key is
//! never read back, and an OAuth token is listed by its id and its
//! last four characters.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::failure::Failure;
use crate::server::State;

/// `set_api_key`: the tool's name.
pub const SET_API_KEY: &str = "set_api_key";

/// `set_api_key`, as `tools/list` states it.
pub const SET_API_KEY_DESCRIPTION: &str = "Set the Anthropic API key the Claude Code agents sign in with, in place of any that was set \
before. The key is kept, and is never returned by any tool.";

/// `list_oauth_tokens`: the tool's name.
pub const LIST_OAUTH_TOKENS: &str = "list_oauth_tokens";

/// `list_oauth_tokens`, as `tools/list` states it.
pub const LIST_OAUTH_TOKENS_DESCRIPTION: &str = "List the Claude Code OAuth tokens the Claude Code agents sign in with, oldest first. Each \
is given by its `id`, which `delete_oauth_token` takes, the last four characters of the token as `ending`, and when it was \
`added`. The tokens themselves are never returned.";

/// `add_oauth_token`: the tool's name.
pub const ADD_OAUTH_TOKEN: &str = "add_oauth_token";

/// `add_oauth_token`, as `tools/list` states it.
pub const ADD_OAUTH_TOKEN_DESCRIPTION: &str = "Add one Claude Code OAuth token to the ones the Claude Code agents sign in with. Returns its \
`id`. A token that is there already is not added twice: its `id` is returned.";

/// `delete_oauth_token`: the tool's name.
pub const DELETE_OAUTH_TOKEN: &str = "delete_oauth_token";

/// `delete_oauth_token`, as `tools/list` states it.
pub const DELETE_OAUTH_TOKEN_DESCRIPTION: &str = "Delete one Claude Code OAuth token, by the `id` `list_oauth_tokens` gives it.";

/// `set_api_key`'s parameters.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetApiKey {
    /// The Anthropic API key. Not empty.
    pub api_key: String,
}

/// `list_oauth_tokens`'s parameters: none.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListOauthTokens {}

/// `add_oauth_token`'s parameters.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddOauthToken {
    /// The Claude Code OAuth token. Not empty.
    pub oauth_token: String,
}

/// `delete_oauth_token`'s parameters.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteOauthToken {
    /// The token's id, as `list_oauth_tokens` gives it.
    pub id: i64,
}

/// What a tool with nothing to say answers: an empty object.
#[derive(Debug, Clone, Serialize)]
pub struct Done {}

/// `list_oauth_tokens`'s answer.
#[derive(Debug, Clone, Serialize)]
pub struct OauthTokens {
    /// The OAuth tokens, oldest first.
    pub oauth_tokens: Vec<OauthToken>,
}

/// One OAuth token, as it is listed.
#[derive(Debug, Clone, Serialize)]
pub struct OauthToken {
    /// Its id.
    pub id: i64,
    /// The token's last four characters.
    pub ending: String,
    /// When it was added, RFC 3339, in UTC.
    pub added: String,
}

/// `add_oauth_token`'s answer.
#[derive(Debug, Clone, Serialize)]
pub struct Added {
    /// The token's id.
    pub id: i64,
}

/// Set the API key.
pub async fn set_api_key(state: &State, parameters: SetApiKey) -> Result<Done, Failure> {
    if parameters.api_key.is_empty() {
        return Err(Failure::Empty("api_key"));
    }
    state.store.set_api_key(state.daemon.client(), &parameters.api_key).await?;
    Ok(Done {})
}

/// List the OAuth tokens.
pub async fn list_oauth_tokens(state: &State) -> Result<OauthTokens, Failure> {
    let listed = state.store.list(state.daemon.client()).await?;
    Ok(OauthTokens { oauth_tokens: listed.into_iter().map(|token| OauthToken { id: token.id, ending: token.ending, added: token.added }).collect() })
}

/// Add an OAuth token.
pub async fn add_oauth_token(state: &State, parameters: AddOauthToken) -> Result<Added, Failure> {
    if parameters.oauth_token.is_empty() {
        return Err(Failure::Empty("oauth_token"));
    }
    Ok(Added { id: state.store.add(state.daemon.client(), &parameters.oauth_token).await? })
}

/// Delete an OAuth token.
pub async fn delete_oauth_token(state: &State, parameters: DeleteOauthToken) -> Result<Done, Failure> {
    if state.store.delete(state.daemon.client(), parameters.id).await? {
        Ok(Done {})
    } else {
        Err(Failure::NoToken(parameters.id))
    }
}
