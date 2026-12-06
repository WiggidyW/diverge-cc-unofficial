//! The cache's two tables, in the compartment of the scope `image`.
//!
//! `claude_code` has one row for each architecture cached: the
//! version installed, which generation of its archive is the current
//! one, and when it was last checked for a newer version.
//! `claude_code_chunks` holds the archives, each cut into pieces,
//! since one value of a row is held whole in memory and an archive is
//! large.
//!
//! The streaming of an archive in and out is
//! [`archive`](super::archive)'s; what is here is the tables, the
//! install's state, its version and its timestamp.

use sqlx::PgPool;

use super::ARCH;

/// The number the making of the tables is serialized under. Many
/// agents of one image start together, and two `CREATE TABLE IF NOT
/// EXISTS` of one table at once can fail one another.
const SCHEMA_LOCK: i64 = 0x636c_6175_6465_0001;

/// One row for each architecture cached.
const CREATE_INSTALLS: &str = "CREATE TABLE IF NOT EXISTS claude_code (\
    arch text PRIMARY KEY, \
    version text NOT NULL, \
    generation bigint NOT NULL, \
    updated timestamptz NOT NULL)";

/// The archives, in pieces.
const CREATE_CHUNKS: &str = "CREATE TABLE IF NOT EXISTS claude_code_chunks (\
    arch text NOT NULL, \
    generation bigint NOT NULL, \
    position integer NOT NULL, \
    bytes bytea NOT NULL, \
    PRIMARY KEY (arch, generation, position))";

/// The row: its version, and whether it is past its time, which is 48
/// hours since it was last checked for a newer version. The time is
/// the database's own, so no two containers' clocks are compared.
const STATE: &str = "SELECT version, updated < now() - interval '48 hours' FROM claude_code WHERE arch = $1";

/// The install checked, and found to be the latest.
const TOUCH: &str = "UPDATE claude_code SET updated = now() WHERE arch = $1";

/// Where the install stands in the cache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// Not cached.
    Missing,
    /// Cached, and checked for a newer version within the last 48
    /// hours.
    Fresh,
    /// Cached, at this version, and not checked for 48 hours or more.
    Stale(String),
}

/// Make the tables, if this is the first container to look.
pub async fn ensure(pool: &PgPool) -> Result<(), sqlx::Error> {
    let mut transaction = pool.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(SCHEMA_LOCK)
        .execute(&mut *transaction)
        .await?;
    sqlx::query(CREATE_INSTALLS).execute(&mut *transaction).await?;
    sqlx::query(CREATE_CHUNKS).execute(&mut *transaction).await?;
    transaction.commit().await
}

/// Where the install stands.
pub async fn state(pool: &PgPool) -> Result<State, sqlx::Error> {
    let row: Option<(String, bool)> = sqlx::query_as(STATE)
        .bind(ARCH)
        .fetch_optional(pool)
        .await?;
    Ok(match row {
        None => State::Missing,
        Some((_, false)) => State::Fresh,
        Some((version, true)) => State::Stale(version),
    })
}

/// Mark the install checked now, its archive as it was.
pub async fn touch(pool: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query(TOUCH).bind(ARCH).execute(pool).await?;
    Ok(())
}
