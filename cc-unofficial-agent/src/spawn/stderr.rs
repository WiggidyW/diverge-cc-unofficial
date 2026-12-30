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
//! 3. **Said only when it failed.** The tail is asked for when the
//!    process's stdout ended with the run not over and the process
//!    exited unsuccessfully: see [`Error::Exited`](super::error::Error::Exited).
//! 4. **Asked for once the process has exited, and not waited for.** A
//!    process it left behind may hold the pipe open for good. What the
//!    exited one said is in the pipe already, so what is there is read,
//!    and that is the end.

use futures_util::FutureExt as _;
use tokio::io::{AsyncRead, AsyncReadExt as _};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

/// How much of the end of stderr is kept: rule 2.
const KEPT: usize = 4096;

/// A process's stderr, being read on a task of its own.
pub struct Tail {
    /// Sent once the process has exited: rule 4.
    exited: oneshot::Sender<()>,
    /// The task, and the end of what it read.
    reading: JoinHandle<String>,
}

impl Tail {
    /// The last [`KEPT`] bytes the process said, as text. The process
    /// has exited: rule 4.
    pub async fn said(self) -> String {
        let _ = self.exited.send(());
        self.reading.await.unwrap_or_default()
    }
}

/// Read `stderr` to its end, from now: rules 1 and 2. A [`Tail`]
/// dropped unasked leaves the task reading.
pub fn tail(stderr: impl AsyncRead + Send + Unpin + 'static) -> Tail {
    let (exited, mut told) = oneshot::channel();
    let reading = tokio::spawn(async move {
        let mut stderr = stderr;
        let mut kept: Vec<u8> = Vec::new();
        let mut buffer = [0u8; 8192];
        // Whether the process may still be running, as far as is known.
        let mut running = true;
        let mut dropped = false;
        loop {
            let read = if running {
                tokio::select! {
                    biased;
                    read = stderr.read(&mut buffer) => read,
                    told = &mut told, if !dropped => {
                        match told {
                            Ok(()) => running = false,
                            Err(_) => dropped = true,
                        }
                        continue;
                    }
                }
            } else {
                // Rule 4: what is there now, whatever the runtime's
                // budget for this task says, or nothing.
                match tokio::task::unconstrained(stderr.read(&mut buffer)).now_or_never() {
                    Some(read) => read,
                    None => break,
                }
            };
            match read {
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
    });
    Tail { exited, reading }
}

#[cfg(test)]
mod tests {
    use tokio::io::AsyncWriteExt as _;

    use super::*;

    #[tokio::test]
    async fn a_pipe_left_open_is_not_waited_on() {
        let (mut process, stderr) = tokio::io::duplex(64 * 1024);
        let tail = tail(stderr);
        process.write_all(&[b'x'; 20_000]).await.expect("written");
        process.write_all(b"the cause").await.expect("written");
        // `process` stays open: something else holds the pipe.
        let said = tail.said().await;
        assert!(said.len() == KEPT && said.ends_with("xthe cause"), "{said}");
        drop(process);
    }

    #[tokio::test]
    async fn a_pipe_that_ended_is_read_to_its_end() {
        let (mut process, stderr) = tokio::io::duplex(64);
        let tail = tail(stderr);
        process.write_all(b"the cause\n").await.expect("written");
        drop(process);
        assert_eq!(tail.said().await, "the cause");
    }
}
