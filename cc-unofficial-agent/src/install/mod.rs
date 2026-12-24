//! Claude Code, installed when a container starts: from the cache, or
//! from npm, as the agent's `use_install_cache` says.
//!
//! The image ships WITHOUT Claude Code, for licensing reasons, so it
//! is installed from npm when a container starts. Installing is the
//! slow part of starting an agent, and the network's. One image may
//! have a hundred agents, each a container of its own. So where the
//! agent's `use_install_cache` is `true`, what npm installed is kept,
//! whole, in the compartment of the scope `image`, which every
//! container of the image reaches; and an agent that finds it there
//! unpacks it and asks the network for nothing. Where it is `false`,
//! every container installs from npm as it starts, and the compartment
//! is never reached: the cache costs more than it saves where the
//! civilization's database is far from the provider, since keeping
//! and unpacking the install cross that distance.
//!
//! What is installed is the LATEST Claude Code, whatever that is when
//! the install is made: no version is named. The cached install is
//! checked against the latest once it is 48 hours old. So every agent
//! of the image that uses the cache runs one version, which changes at
//! most that often; one that does not runs the latest when it started.
//! A release of Claude Code that this harness cannot drive breaks the
//! image until a new one is made.
//!
//! [`prepared`] is the whole of it. [`store`] is the tables, [`lock`]
//! the lock, [`archive`] the packing and unpacking, and [`npm`] the
//! installing.

mod archive;
mod error;
mod lock;
mod npm;
mod store;

pub use error::Error;

use diverge_sdk::container_proxy::inside::{Client, Scope};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use tokio::sync::OnceCell;

use lock::Lock;
use store::State;

/// Where Claude Code is installed: npm's prefix. Everything npm
/// writes is beneath it, and it is what the cache keeps. Nothing of
/// Claude Code's own is here: what it signs in with and what it is
/// set to are in the home directory, and are never cached.
pub const BASE: &str = "/var/lib/diverge-cc/claude-code";

/// Claude Code's program, in [`BASE`].
pub const PROGRAM: &str = "/var/lib/diverge-cc/claude-code/bin/claude";

/// The architecture this program was built for, which the install is
/// cached under. The cache is every container's of one image, and one
/// image may be built for more than one architecture, whose installs
/// differ.
pub const ARCH: &str = std::env::consts::ARCH;

/// Claude Code in place. A cell that is being set makes every other
/// asker wait for it, and one whose setting failed is left unset for
/// the next.
static PREPARED: OnceCell<()> = OnceCell::const_new();

/// Claude Code in place: waited for while it is being prepared, and
/// prepared now where the last attempt failed. The registration
/// starts it, and every endpoint that needs Claude Code asks it.
pub async fn prepared(client: &Client) -> Result<(), Error> {
    PREPARED.get_or_try_init(|| prepare(client)).await.map(|_| ())
}

/// Whether Claude Code is in place, without waiting.
pub fn ready() -> bool {
    PREPARED.initialized()
}

/// What is left to do once the lock is let go.
enum Next {
    /// Claude Code is in [`BASE`].
    Ready,
    /// The cache holds the install to use: unpack it.
    Restore,
}

/// Put Claude Code in [`BASE`]: from npm alone where the agent's
/// `use_install_cache` is `false`; otherwise from the cache where it
/// has it, and from npm where it has not.
///
/// The rules, where the cache is used:
///
/// 1. **Cached and fresh: unpack.** An install checked against the
///    latest within the last 48 hours is unpacked as it is. No lock
///    is taken, so every agent that starts does this at once, beside
///    the others.
/// 2. **Otherwise, the lock, and a second look.** An install that is
///    missing, or 48 hours past its last check, is one container's to
///    deal with, under the lock: see [`Lock`]. Many agents reach this
///    together, and all but one wait. So the first thing done under
///    the lock is to look again.
/// 3. **Fresh at the second look: another container did the work.**
///    It installed, or checked and wrote the time. The cache holds
///    the install to use.
/// 4. **Still missing: install, then cache.** npm installs the latest
///    into an empty [`BASE`], and the directory is packed into the
///    database with its version and the time: see [`archive::save`].
/// 5. **Still stale: ask what the latest is.** npm's registry is
///    asked for the latest version, which downloads nothing: see
///    [`npm::latest`].
///    - The cached version: nothing is newer. The time is written,
///      and the archive is left as it is.
///    - Another version: rule 4, and the new archive replaces the
///      old.
///    - npm refused, the question or the install, as it does with
///      no network: the cached install is used as it is. The time is not written, so the next agent
///      to start asks again.
/// 6. **The lock is let go however rule 4 or 5 ended, and before
///    anything is unpacked**, so the agents waiting behind do not
///    wait on this one's unpacking. A container that dies holding it
///    lets go by dying.
/// 7. **An install whose program does not run is not one.** A fresh
///    install is checked before it is cached ([`npm::install`]), and
///    a cached one as it is unpacked ([`npm::runnable`]). A cached one
///    that does not run is installed again, under the lock, unless
///    another container did that meanwhile.
/// 8. **The cache failing is the install failing.** A database that
///    will not answer is an error, and npm is not run in its place:
///    an agent that quietly installed from the network every time
///    would hide exactly what this is for.
///
/// Where it is not, npm installs the latest into an empty [`BASE`],
/// checked as rule 7 checks a fresh install, and nothing is kept: npm
/// failing is the install failing. Whether the cache is used is the
/// registered agent's to say, so nothing is installed before an agent
/// is registered.
async fn prepare(client: &Client) -> Result<(), Error> {
    let Some(agent) = crate::registration::registered() else {
        return Err(Error::Unregistered);
    };
    if !agent.use_install_cache {
        archive::empty().await?;
        return npm::install().await;
    }
    let url = client.postgres_url(Scope::Image);
    // One connection for the tables and the states, and one for an
    // archive's transaction; the lock has its own.
    let pool = PgPoolOptions::new().max_connections(2).connect(&url).await?;
    let outcome = cached(&url, &pool).await;
    pool.close().await;
    outcome
}

/// Rules 1 to 6 of [`prepare`].
async fn cached(url: &str, pool: &PgPool) -> Result<(), Error> {
    store::ensure(pool).await?;
    // Rule 1, where what is unpacked runs: rule 7.
    let mut broken = false;
    if store::state(pool).await? == State::Fresh && archive::restore(pool).await? {
        if npm::runnable().await? {
            return Ok(());
        }
        broken = true;
    }
    // Rule 2.
    let lock = Lock::acquire(url, lock_number()).await?;
    let outcome = if broken { reinstalled(pool).await } else { held(pool).await };
    // Rule 6: let go first, whatever happened.
    let released = lock.release().await;
    match outcome? {
        Next::Ready => {}
        Next::Restore => {
            if !archive::restore(pool).await? {
                return Err(Error::Gone);
            }
            // Rule 7.
            if !npm::runnable().await? {
                return Err(Error::Unrunnable);
            }
        }
    }
    released?;
    Ok(())
}

/// What is done under the lock: the second look, and rules 3 to 5 of
/// [`prepare`].
async fn held(pool: &PgPool) -> Result<Next, Error> {
    match store::state(pool).await? {
        // Rule 3.
        State::Fresh => Ok(Next::Restore),
        // Rule 4.
        State::Missing => {
            fresh(pool).await?;
            Ok(Next::Ready)
        }
        // Rule 5.
        State::Stale(cached) => match npm::latest().await {
            Ok(latest) if latest == cached => {
                store::touch(pool).await?;
                Ok(Next::Restore)
            }
            Ok(_) => match fresh(pool).await {
                Ok(()) => Ok(Next::Ready),
                Err(Error::Refused { .. }) => Ok(Next::Restore),
                Err(error) => Err(error),
            },
            Err(Error::Refused { .. }) => Ok(Next::Restore),
            Err(error) => Err(error),
        },
    }
}

/// Rule 7 of [`prepare`], under the lock: a cached install that did
/// not run. Unpacked again, in case another container installed anew
/// meanwhile; installed from nothing where it still does not run.
async fn reinstalled(pool: &PgPool) -> Result<Next, Error> {
    if archive::restore(pool).await? && npm::runnable().await? {
        return Ok(Next::Ready);
    }
    fresh(pool).await?;
    Ok(Next::Ready)
}

/// Rule 4 of [`prepare`]: install from nothing, and cache it.
async fn fresh(pool: &PgPool) -> Result<(), Error> {
    archive::empty().await?;
    npm::install().await?;
    let version = npm::installed().await?;
    archive::save(pool, &version).await
}

/// The number the lock is taken under: an FNV-1a hash of a name of
/// this lock's own and the architecture. A database's advisory locks
/// are numbered, and are the whole database's, so another program's
/// lock is the same number only by chance, and then costs a wait and
/// nothing else.
fn lock_number() -> i64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in b"cc-unofficial-agent claude code lock ".iter().chain(ARCH.as_bytes()) {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    i64::from_ne_bytes(hash.to_ne_bytes())
}
