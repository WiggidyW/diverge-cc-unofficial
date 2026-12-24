//! What Claude Code says on its stderr, kept for the moment it exits
//! having said nothing on stdout.
//!
//! The rules:
//!
//! 1. **Always read.** A task reads the pipe to its end, from the
//!    moment the process starts, so Claude Code never blocks on a
//!    full stderr.
//! 2. **Only the end is kept**: the last [`KEPT`] bytes. What a
//!    process says as it fails is what it says last.
//! 3. **Said only when it failed.** The tail is read when the
//!    process's stdout ended with the run not over and the process
//!    exited unsuccessfully: see [`Error::Exited`](super::error::Error::Exited).

use tokio::io::AsyncReadExt as _;
use tokio::process::ChildStderr;
use tokio::task::JoinHandle;

/// How much of the end of stderr is kept: rule 2.
const KEPT: usize = 4096;

/// Read `stderr` to its end on a task of its own, and answer the last
/// [`KEPT`] bytes of it, as text: rules 1 and 2.
pub fn tail(stderr: ChildStderr) -> JoinHandle<String> {
    tokio::spawn(async move {
        let mut stderr = stderr;
        let mut kept: Vec<u8> = Vec::new();
        let mut buffer = [0u8; 8192];
        loop {
            match stderr.read(&mut buffer).await {
                Ok(0) | Err(_) => break,
                Ok(read) => {
                    kept.extend_from_slice(&buffer[..read]);
                    if kept.len() > 2 * KEPT {
                        kept.drain(..kept.len() - KEPT);
                    }
                }
            }
        }
        if kept.len() > KEPT {
            kept.drain(..kept.len() - KEPT);
        }
        String::from_utf8_lossy(&kept).trim().to_owned()
    })
}
