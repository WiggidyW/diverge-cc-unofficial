//! The credentials, in the tool's database.
//!
//! Three tables: the one API key, the OAuth tokens, each with what
//! is known of its usage, and the runs made on either. The database is the tool's `template` one:
//! the tool is one container for every agent that declares its
//! template, and runs for no one agent, so it has no `instance`
//! database, and its template's is its alone.

use diverge_sdk::container_proxy::inside::{Client, Database};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use tokio::sync::OnceCell;

use crate::failure::Failure;

/// A time as it is listed: RFC 3339, in UTC, to the second.
macro_rules! listed_time {
    ($column:literal) => {
        concat!("to_char(", $column, " at time zone 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')")
    };
}

/// Every statement that readies the store, in order: each table made
/// where absent, so readying it again is nothing. The rules:
///
/// 1. **The API key is one row**, its `id` pinned to `1`.
/// 2. **An OAuth token is stored once**: the same token added again
///    is the row there already.
/// 3. **A token's usage is beside it**: the fraction used, when that
///    resets, when it was last reported, and the models the token is
///    refusing for want of usage. A token nobody has reported on has
///    used nothing, and refuses nothing.
/// 4. **The usage is one interval's, and a reset ends it.** Once
///    `resets_at` has passed, the token has used nothing, refuses no
///    model, and has no reset to state, whatever the row still
///    holds: the row is read by that rule, and not rewritten.
/// 5. **A run is one row**, numbered by its `index`, of the
///    credential it was made on: an
///    OAuth token's, by the token's id, or the API key's, with none.
///    Its `status` is `success`, `authorization_failure` or
///    `usage_limited`, and a failure states whether the run had gone
///    some way first, `partial`, or failed up front; a success states
///    neither.
/// 6. **A credential's runs go with it, for good.** Deleting an OAuth
///    token deletes its runs, by the reference; setting the API key
///    deletes the runs of the key it replaces: see [`SET_API_KEY`].
const STATEMENTS: [&str; 4] = [
    "create table if not exists cc_api_key (
        id smallint primary key check (id = 1),
        api_key text not null
    )",
    "create table if not exists cc_oauth_tokens (
        id bigserial primary key,
        oauth_token text not null unique,
        added timestamptz not null default now(),
        used double precision not null default 0,
        resets_at timestamptz,
        reported_at timestamptz,
        exhausted text[] not null default '{}'
    )",
    "create table if not exists cc_runs (
        \"index\" bigserial primary key,
        oauth_token bigint references cc_oauth_tokens (id) on delete cascade,
        at timestamptz not null default now(),
        status text not null check (status in ('success', 'authorization_failure', 'usage_limited')),
        partial boolean,
        check ((status = 'success') = (partial is null))
    )",
    "create index if not exists cc_runs_by_credential on cc_runs (oauth_token, \"index\" desc)",
];

/// The API key, written or replaced, and the runs of the key it
/// replaces deleted with it: one statement, so no run of the old key
/// is ever listed beside the new one.
const SET_API_KEY: &str = "with forgotten as (delete from cc_runs where oauth_token is null) \
    insert into cc_api_key (id, api_key) values (1, $1) \
    on conflict (id) do update set api_key = excluded.api_key";

/// Whether there is an OAuth token of this id.
const EXISTS: &str = "select exists (select 1 from cc_oauth_tokens where id = $1)";

/// A credential's runs, newest first: the OAuth token `$1`'s, or the
/// API key's where it is null; before the run `$2`, where one is
/// given; at most `$3` of them.
const RUNS: &str = concat!(
    "select \"index\", ",
    listed_time!("at"),
    ", status, partial from cc_runs \
    where oauth_token is not distinct from $1 and ($2::bigint is null or \"index\" < $2) \
    order by \"index\" desc limit $3",
);

/// Every OAuth token, oldest first, as it is listed: see [`Listed`].
/// Rule 4 of [`STATEMENTS`] is read here: once the reset has passed,
/// nothing is used, no model is refused, and no reset is stated.
/// The time is the database's own.
const LIST: &str = concat!(
    "select id, right(oauth_token, 4), ",
    listed_time!("added"),
    ", case when resets_at is not null and resets_at <= now() then 0 else used end, ",
    "case when resets_at <= now() then null else ",
    listed_time!("resets_at"),
    " end, ",
    listed_time!("reported_at"),
    ", case when resets_at is not null and resets_at <= now() then '{}'::text[] else exhausted end ",
    "from cc_oauth_tokens order by id",
);

/// An OAuth token added, or the one there already: its id.
const ADD: &str = "insert into cc_oauth_tokens (oauth_token) values ($1) \
    on conflict (oauth_token) do update set oauth_token = excluded.oauth_token returning id";

/// An OAuth token deleted, by its id.
const DELETE: &str = "delete from cc_oauth_tokens where id = $1";

/// One OAuth token, as it is listed: never the token itself.
pub struct Listed {
    /// Its id.
    pub id: i64,
    /// Its last four characters, to tell it from the others.
    pub ending: String,
    /// When it was added.
    pub added: String,
    /// The fraction of its subscription used, as last reported.
    pub used: f64,
    /// When the interval ends, where it was reported and has not
    /// passed.
    pub resets_at: Option<String>,
    /// When usage was last reported, if ever.
    pub reported_at: Option<String>,
    /// The models it is refusing for want of usage.
    pub exhausted: Vec<String>,
}

/// One run, as it is listed.
pub struct Run {
    /// Its index.
    pub index: i64,
    /// When it began.
    pub at: String,
    /// How it ended: `success`, `authorization_failure` or
    /// `usage_limited`.
    pub status: String,
    /// For a failure, whether the run had gone some way first; none
    /// for a success.
    pub partial: Option<bool>,
}

/// The pool, made on the first use that needs the database, with the
/// tables ensured. A failure leaves nothing behind, so the next use
/// tries again.
#[derive(Default)]
pub struct Store {
    pool: OnceCell<PgPool>,
}

impl Store {
    /// The pool, through the proxy's loopback pgwire.
    async fn pool(&self, client: &Client) -> Result<&PgPool, Failure> {
        self.pool
            .get_or_try_init(|| async {
                let pool = PgPoolOptions::new().max_connections(4).connect(&client.postgres_url(Database::Template)).await?;
                for statement in STATEMENTS {
                    sqlx::query(statement).execute(&pool).await?;
                }
                Ok::<_, Failure>(pool)
            })
            .await
    }

    /// Set the API key, in place of any there was.
    pub async fn set_api_key(&self, client: &Client, api_key: &str) -> Result<(), Failure> {
        sqlx::query(SET_API_KEY).bind(api_key).execute(self.pool(client).await?).await?;
        Ok(())
    }

    /// Every OAuth token, oldest first.
    pub async fn list(&self, client: &Client) -> Result<Vec<Listed>, Failure> {
        let rows: Vec<(i64, String, String, f64, Option<String>, Option<String>, Vec<String>)> = sqlx::query_as(LIST).fetch_all(self.pool(client).await?).await?;
        Ok(rows
            .into_iter()
            .map(|(id, ending, added, used, resets_at, reported_at, exhausted)| Listed { id, ending, added, used, resets_at, reported_at, exhausted })
            .collect())
    }

    /// Add an OAuth token: its id, which is the one it had where it
    /// was there already.
    pub async fn add(&self, client: &Client, oauth_token: &str) -> Result<i64, Failure> {
        let (id,): (i64,) = sqlx::query_as(ADD).bind(oauth_token).fetch_one(self.pool(client).await?).await?;
        Ok(id)
    }

    /// Whether there is an OAuth token `id`.
    pub async fn exists(&self, client: &Client, id: i64) -> Result<bool, Failure> {
        let (exists,): (bool,) = sqlx::query_as(EXISTS).bind(id).fetch_one(self.pool(client).await?).await?;
        Ok(exists)
    }

    /// The runs of the OAuth token `oauth_token`, or of the API key
    /// where it is none: newest first, before the run `before` where
    /// one is given, at most `limit` of them.
    pub async fn runs(&self, client: &Client, oauth_token: Option<i64>, before: Option<i64>, limit: i64) -> Result<Vec<Run>, Failure> {
        let rows: Vec<(i64, String, String, Option<bool>)> =
            sqlx::query_as(RUNS).bind(oauth_token).bind(before).bind(limit).fetch_all(self.pool(client).await?).await?;
        Ok(rows.into_iter().map(|(index, at, status, partial)| Run { index, at, status, partial }).collect())
    }

    /// Delete the OAuth token `id`, and its runs with it: whether
    /// there was one.
    pub async fn delete(&self, client: &Client, id: i64) -> Result<bool, Failure> {
        let deleted = sqlx::query(DELETE).bind(id).execute(self.pool(client).await?).await?;
        Ok(deleted.rows_affected() > 0)
    }
}
