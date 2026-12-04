//! The writer lock.

use tokio::process;
use tokio::sync::Mutex;

/// Where a run's messages go.
pub enum Writer {
    /// No run is open: none started, or the one there was has ended.
    /// An enqueue is refused as closed.
    Closed,
    /// A run is open and no process is up: one has ended and the next
    /// has not started. An enqueue is held in the
    /// [`ledger`](super::ledger), and written to the next process
    /// when it starts.
    Between,
    /// A run is open, and this is its process's stdin. An enqueue is
    /// written to it.
    Open(process::ChildStdin),
}

/// The writer: closed before the run starts and after it ends.
///
/// Holding this lock is the sole right to write stdin, and to change
/// what the writer is: an enqueue checks and writes under one hold,
/// and the run closes under one hold, so nothing is ever written
/// into a run that has ended, and nothing an enqueue was told is
/// accepted is left behind by a process that had already gone. The
/// lock is FIFO-fair, so enqueues write in the order they arrived.
pub static WRITER: Mutex<Writer> = Mutex::const_new(Writer::Closed);
