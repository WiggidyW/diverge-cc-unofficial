//! The Claude Code subprocess: spawning it, and the enqueue verb
//! against it.
//!
//! One run at a time is one subprocess at a time, behind two locks:
//! [`writer::WRITER`] is where the run's messages go — holding it is
//! the sole right to write stdin — and the [`ledger`] is every
//! message of the run and how far Claude Code has got with it, which
//! the reader marks as Claude Code reports each one, yielding its
//! user parts at the position the message entered the conversation.
//!
//! The rules, in order:
//!
//! 1. An enqueue is answered the moment the message is the run's:
//!    written to the process, or held for the next one. Nothing
//!    waits for Claude Code to take the message, and nothing
//!    withdraws it — Claude Code takes it from its own queue at a
//!    seam of its choosing.
//! 2. An enqueue checks the run open, enters its batch in the ledger
//!    and writes, all under one writer hold; the run's close closes
//!    the writer under the same lock, so nothing is written into a
//!    run that has ended, and an enqueue after the close is refused
//!    as closed.
//! 3. The ledger's lock is held for one change, never across a
//!    write: the reader takes it on every lifecycle record and every
//!    replay echo, and must never wait on an enqueue blocked on a
//!    full stdin pipe.
//! 4. The run ends when Claude Code goes idle with every message
//!    settled: see `idle` in [`spawn`](spawn()).
//!
//! Error-typed records — a rejected rate limit, a failed auth
//! status, an error result, a line that failed the parse — always
//! travel as the stream's [`error::Error`], verdict unattached:
//! FATALITY IS FINALITY, the consumer's to decide by what follows.
//! An error before the run's first chunk is the request's own
//! failure (HTTP); one that anything at all follows was survivable
//! news (a non-fatal notification); the one the stream ends ON is
//! the run's death (the fatal final chunk).
//!
//! Deadlock audit: the reader never touches the writer while reading
//! — only at end of stream, and then one lock at a time — and holds
//! the ledger only for one change, so stdout always drains while an
//! enqueue blocks on a full stdin pipe, and no lock-order cycle
//! exists: every nested hold is writer then ledger.

mod content;
mod enqueue;
mod error;
mod ledger;
mod session_id;
mod spawn;
mod stderr;
mod stdin;
mod writer;

pub use content::blocks;
pub use enqueue::{Closed, enqueue};
pub use session_id::{remember, session_id};
pub use spawn::{Failure, spawn};
