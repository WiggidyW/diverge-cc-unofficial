//! What Claude Code signs in with, and which one a run tries first.
//!
//! An agent has any number of subscription tokens and at most one API
//! key. A subscription has a usage limit, so the tokens' usage is
//! kept, for every agent of the image, in the image's database
//! ([`store`]), and a run starts on the one with the most left.
//!
//! [`order`] is the whole of the choosing.

pub mod store;
pub mod usage;

use diverge_sdk::container_proxy::inside::{Client, Database};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use tokio::process::Command;
use uuid::Uuid;

use crate::agent::Agent;

/// The variable Claude Code reads a subscription token from.
const TOKEN: &str = "CLAUDE_CODE_OAUTH_TOKEN";

/// The variable Claude Code reads an API key from.
const API_KEY: &str = "ANTHROPIC_API_KEY";

/// Which kind of credential one is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A subscription token: it has usage, which is kept.
    Token,
    /// An API key: it has none.
    ApiKey,
}

/// One credential of the agent's.
#[derive(Debug, Clone)]
pub struct Credential {
    /// Which kind it is.
    pub kind: Kind,
    /// Where it is in the agent's arguments,
    /// `claude_code_oauth_tokens[2]` or `anthropic_api_key`: what it
    /// is called wherever it is spoken of. Its value never is.
    pub place: String,
    /// The credential itself.
    secret: String,
}

impl Credential {
    /// Give `command` this credential, and no other: both variables
    /// are cleared first, since Claude Code prefers a key to a token
    /// wherever it finds both.
    pub fn give(&self, command: &mut Command) {
        command.env_remove(TOKEN).env_remove(API_KEY);
        match self.kind {
            Kind::Token => command.env(TOKEN, &self.secret),
            Kind::ApiKey => command.env(API_KEY, &self.secret),
        };
    }

    /// What the credential's usage is kept under: its SHA-256, as
    /// sixty-four lowercase hexadecimal characters.
    pub fn hash(&self) -> String {
        Sha256::digest(self.secret.as_bytes()).iter().map(|byte| format!("{byte:02x}")).collect()
    }
}

/// The image's database, where the tokens' usage is kept: one
/// connection, since a run's reads and writes are one at a time.
pub async fn connect(client: &Client) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new().max_connections(1).connect(&client.postgres_url(Database::Image)).await
}

/// The agent's credentials, in the order a run tries them.
///
/// Worked out anew at the start of every run, from the database as
/// it is then: nothing is remembered from the run before. The rules:
///
/// 1. **A token with no row has no usage**, and neither has one whose
///    reset has passed.
/// 2. **A token refusing the agent's model is left out**, until that
///    refusal lifts.
/// 3. **The rest are tried lowest usage first**, and tokens of equal
///    usage in an order drawn at random, so that agents starting
///    together do not all take the same one.
/// 4. **A token listed twice is tried once**, at its first place.
/// 5. **The API key, where there is one, is last**: it has no usage,
///    and is what a run falls back to.
/// 6. **With no token at all, the database is not reached.**
pub async fn order(pool: &PgPool, agent: &Agent) -> Result<Vec<Credential>, sqlx::Error> {
    let mut tokens: Vec<(Credential, String)> = Vec::new();
    for (index, secret) in agent.claude_code_oauth_tokens.iter().enumerate() {
        let credential = Credential { kind: Kind::Token, place: format!("claude_code_oauth_tokens[{index}]"), secret: secret.clone() };
        let hash = credential.hash();
        // Rule 4.
        if tokens.iter().all(|(_, listed)| listed != &hash) {
            tokens.push((credential, hash));
        }
    }
    let mut order = Vec::new();
    // Rule 6.
    if !tokens.is_empty() {
        store::ensure(pool).await?;
        let hashes: Vec<String> = tokens.iter().map(|(_, hash)| hash.clone()).collect();
        let standing = store::standing(pool, &hashes, &agent.model).await?;
        let mut ranked: Vec<(f64, u128, Credential)> = Vec::new();
        for (credential, hash) in tokens {
            let row = standing.iter().find(|row| row.token == hash);
            // Rule 2.
            if row.is_some_and(|row| row.blocked) {
                continue;
            }
            // Rule 1, and rule 3's draw.
            ranked.push((row.map_or(0.0, |row| row.used), Uuid::new_v4().as_u128(), credential));
        }
        // Rule 3.
        ranked.sort_by(|left, right| left.0.total_cmp(&right.0).then(left.1.cmp(&right.1)));
        order.extend(ranked.into_iter().map(|(_, _, credential)| credential));
    }
    // Rule 5.
    order.extend(key(agent));
    Ok(order)
}

/// The agent's API key, where it has one: the whole order of an agent
/// with no token.
pub fn key(agent: &Agent) -> Vec<Credential> {
    agent
        .anthropic_api_key
        .iter()
        .map(|secret| Credential { kind: Kind::ApiKey, place: "anthropic_api_key".to_owned(), secret: secret.clone() })
        .collect()
}
