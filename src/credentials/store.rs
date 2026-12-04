//! The tokens' usage, in the image's database.
//!
//! One row for each subscription token any agent of the image has
//! used: how much of it is used, when that resets, and the models it
//! is refusing. Every agent of the image reads and writes the same
//! rows, so what one learns of a token the others know.
//!
//! The rules:
//!
//! 1. **No lock.** Every write is one statement, and the last one
//!    written stands. Usage only rises until it resets, so a write
//!    that lands late understates it a little, and the next corrects
//!    it.
//! 2. **A token is never stored.** A row is keyed by the token's
//!    SHA-256.
//! 3. **The time is the database's own**, so no two containers'
//!    clocks are compared.

use sqlx::PgPool;

use super::usage::Usage;

/// The number the making of the table is serialized under: two
/// `CREATE TABLE IF NOT EXISTS` of one table at once can fail one
/// another.
const SCHEMA_LOCK: i64 = 0x636c_6175_6465_0002;

/// One row for each token.
const CREATE: &str = "CREATE TABLE IF NOT EXISTS claude_code_tokens (\
    token text PRIMARY KEY, \
    used double precision NOT NULL DEFAULT 0, \
    resets_at timestamptz, \
    blocked jsonb NOT NULL DEFAULT '{}')";

/// Where each of some tokens stands, for one model: its usage, which
/// is none once its reset has passed, and whether it is refusing the
/// model still.
const STANDING: &str = "SELECT token, \
    CASE WHEN resets_at IS NOT NULL AND resets_at <= now() THEN 0 ELSE used END, \
    COALESCE((blocked ->> $2)::double precision > extract(epoch from now()), false) \
    FROM claude_code_tokens WHERE token = ANY($1)";

/// A run's usage of a token.
const USED: &str = "INSERT INTO claude_code_tokens (token, used, resets_at) \
    VALUES ($1, $2, to_timestamp($3::double precision)) \
    ON CONFLICT (token) DO UPDATE SET used = EXCLUDED.used, resets_at = EXCLUDED.resets_at";

/// A token refusing a model: the usage it reported, where it reported
/// any, and the model merged into the ones it refuses, until the time
/// given or, with none given, for an hour.
const REFUSED: &str = "INSERT INTO claude_code_tokens (token, used, resets_at, blocked) \
    VALUES ($1, COALESCE($2::double precision, 0), to_timestamp($3::double precision), \
        jsonb_build_object($4::text, COALESCE($5::double precision, extract(epoch from now()) + 3600))) \
    ON CONFLICT (token) DO UPDATE SET \
        used = COALESCE($2::double precision, claude_code_tokens.used), \
        resets_at = CASE WHEN $2::double precision IS NULL THEN claude_code_tokens.resets_at \
            ELSE to_timestamp($3::double precision) END, \
        blocked = claude_code_tokens.blocked \
            || jsonb_build_object($4::text, COALESCE($5::double precision, extract(epoch from now()) + 3600))";

/// Where a token stands for one model.
pub struct Standing {
    /// The token's hash.
    pub token: String,
    /// The fraction used, none once its reset has passed.
    pub used: f64,
    /// Whether it is refusing the model still.
    pub blocked: bool,
}

/// Make the table, if this is the first container to look.
pub async fn ensure(pool: &PgPool) -> Result<(), sqlx::Error> {
    let mut transaction = pool.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(SCHEMA_LOCK)
        .execute(&mut *transaction)
        .await?;
    sqlx::query(CREATE).execute(&mut *transaction).await?;
    transaction.commit().await
}

/// Where each of `tokens`, by hash, stands for `model`. A token with
/// no row is not among them.
pub async fn standing(pool: &PgPool, tokens: &[String], model: &str) -> Result<Vec<Standing>, sqlx::Error> {
    let rows: Vec<(String, f64, bool)> = sqlx::query_as(STANDING).bind(tokens).bind(model).fetch_all(pool).await?;
    Ok(rows.into_iter().map(|(token, used, blocked)| Standing { token, used, blocked }).collect())
}

/// A run ended well on `token`, and reported this usage.
pub async fn used(pool: &PgPool, token: &str, usage: Usage) -> Result<(), sqlx::Error> {
    sqlx::query(USED).bind(token).bind(usage.used).bind(usage.resets_at).execute(pool).await?;
    Ok(())
}

/// `token` refused `model` for usage: `usage` is what it reported, if
/// anything, and `until` when the refusal lifts, epoch seconds, if it
/// said.
pub async fn refused(pool: &PgPool, token: &str, usage: Option<Usage>, model: &str, until: Option<f64>) -> Result<(), sqlx::Error> {
    sqlx::query(REFUSED)
        .bind(token)
        .bind(usage.map(|usage| usage.used))
        .bind(usage.and_then(|usage| usage.resets_at))
        .bind(model)
        .bind(until)
        .execute(pool)
        .await?;
    Ok(())
}
