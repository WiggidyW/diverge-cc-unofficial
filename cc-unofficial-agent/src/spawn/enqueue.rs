//! The enqueue verb.

use diverge_sdk::container_proxy::inside::agent::run::request::Message;
use uuid::Uuid;

use super::ledger;
use super::stdin;
use super::writer;

/// No run is open to write to — none started, or the one there was
/// has ended: refused, `409` `{"kind":"closed"}`, and nothing
/// written.
pub struct Closed;

/// Hand the proxy's batch to the running session: ONE user message —
/// every message's blocks, in order — answered the moment it is the
/// run's. Nothing waits for Claude Code to take it: Claude Code takes
/// the message from its own queue at a seam of its choosing.
///
/// The writer lock is held throughout, so neither the run's close nor
/// a change of process is ever interleaved. Under it, by what the
/// [`Writer`](writer::Writer) is:
///
/// 1. **Open:** the batch is entered in the [`ledger`] BEFORE the
///    write, so Claude Code's records of it always find it, and is
///    written. A failed write — a broken stdin is the process dying —
///    takes it back out, and is [`Closed`].
/// 2. **Between processes:** the batch is entered in the ledger, held,
///    and the next process is handed it when it starts. It is the
///    run's, and the answer is the same as a write's.
/// 3. **Closed:** [`Closed`], and nothing entered.
pub async fn enqueue(messages: Vec<Message>, blocks: Vec<stdin::Block>) -> Result<(), Closed> {
    let uuid = Uuid::new_v4().to_string();
    let line = stdin::user_message_line(blocks, uuid.clone());
    let mut writer = writer::WRITER.lock().await;
    match &mut *writer {
        // Rule 3.
        writer::Writer::Closed => Err(Closed),
        // Rule 2.
        writer::Writer::Between => {
            ledger::push(ledger::Entry { uuid, line, messages, state: ledger::State::Held, echoed: false }).await;
            Ok(())
        }
        // Rule 1.
        writer::Writer::Open(child_stdin) => {
            ledger::push(ledger::Entry { uuid: uuid.clone(), line: line.clone(), messages, state: ledger::State::Written, echoed: false }).await;
            match stdin::write_lines(child_stdin, &line).await {
                Ok(()) => Ok(()),
                Err(_) => {
                    ledger::remove(&uuid).await;
                    Err(Closed)
                }
            }
        }
    }
}
