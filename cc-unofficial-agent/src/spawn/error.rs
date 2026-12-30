//! What the chunk stream can fail with.

use crate::response;

/// An error on the chunk stream: the wire misbehaving, or an
/// error-typed record — yielded wherever it falls, with NO verdict
/// attached. Fatality is finality, and it is the CONSUMER's call:
/// an error before the run's first chunk is the request's own
/// failure (the status, with [`message`](Self::message) as its
/// body); an error that anything at all
/// follows was survivable news (a non-fatal notification); the one
/// the stream ends ON is the run's death (the fatal final chunk).
///
/// The records ride whole: the consumer picks what it needs from
/// the record itself.
#[derive(Debug)]
pub enum Error {
    /// A stdout line failed the strict parse.
    Parse(serde_json::Error),
    /// Requests are being refused by a rate limit.
    RateLimit(response::rate_limit_event::RateLimitEvent),
    /// Authentication failed.
    Auth(response::auth_status::AuthStatus),
    /// The run ended in error.
    Result(response::result::ResultError),
    /// A credential is done with for this run: see
    /// [`Failure`](super::Failure). The run goes on with the next, so
    /// this is news; with none left it is the last thing the run
    /// says, and so its death.
    Credential(Report),
    /// The conversation could not be read back to begin the run
    /// again.
    Continuation(crate::continuation::Error),
    /// The next process could not be started, or the conversation's
    /// files could not be written for it.
    Spawn(std::io::Error),
    /// What Claude Code said on its stdout could not be read.
    Read(std::io::Error),
    /// Claude Code exited unsuccessfully before the run was over,
    /// with `status` its exit code where it had one, and `said` the
    /// end of what it wrote on stderr: see [`stderr`](super::stderr).
    Exited {
        /// The exit code, where the process had one.
        status: Option<i32>,
        /// The end of its stderr.
        said: String,
    },
}

/// A credential that failed, named by its place and never its value.
#[derive(Debug)]
pub struct Report {
    /// What the credential is called: its kind and its id in the
    /// keyring, and a token's ending.
    pub credential: String,
    /// How it failed: usage, or authorization.
    pub failure: super::Failure,
    /// The agent's model.
    pub model: String,
    /// For usage, when the refusal lifts, epoch seconds, where it was
    /// reported.
    pub until: Option<f64>,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Parse(error) => {
                write!(f, "a stdout line did not parse: {error}")
            }
            Error::RateLimit(_) => {
                write!(f, "requests are being refused by a rate limit")
            }
            Error::Auth(status) => match &status.error {
                Some(error) => {
                    write!(f, "authentication failed: {error}")
                }
                None => write!(f, "authentication failed"),
            },
            Error::Result(error) => write!(
                f,
                "the run ended in error: {}",
                error.errors.join("; ")
            ),
            Error::Credential(report) => match report.failure {
                super::Failure::Usage => write!(f, "{} is out of usage for the model {}: its limit is reached, or its credits are spent", report.credential, report.model),
                _ => write!(f, "{} was refused: authorization failed", report.credential),
            },
            Error::Continuation(error) => write!(f, "the conversation could not be read back: {error}"),
            Error::Spawn(error) => write!(f, "the next Claude Code process could not be started: {error}"),
            Error::Read(error) => write!(f, "what Claude Code said could not be read: {error}"),
            Error::Exited { status, said } => {
                match status {
                    Some(status) => write!(f, "Claude Code exited with status {status} before the run was over")?,
                    None => write!(f, "Claude Code was ended by a signal before the run was over")?,
                }
                if said.is_empty() { write!(f, ", saying nothing") } else { write!(f, ": {said}") }
            }
        }
    }
}

impl Error {
    /// The failure as a notification's message — each record's own
    /// rendering where one exists.
    pub fn message(&self) -> serde_json::Value {
        match self {
            Error::Parse(error) => serde_json::json!({
                "kind": "parse",
                "error": error.to_string(),
            }),
            Error::RateLimit(event) => event.rate_limit_info.message(),
            Error::Auth(status) => status.message(),
            Error::Result(error) => error.message(),
            Error::Credential(report) => serde_json::json!({
                "kind": "credential",
                "credential": report.credential,
                "problem": match report.failure {
                    super::Failure::Usage => "usage",
                    _ => "authorization",
                },
                "model": report.model,
                "until": report.until,
                "error": self.to_string(),
            }),
            Error::Continuation(error) => error.message(),
            Error::Spawn(_) => serde_json::json!({
                "kind": "spawn",
                "error": self.to_string(),
            }),
            Error::Read(_) => serde_json::json!({
                "kind": "read",
                "error": self.to_string(),
            }),
            Error::Exited { status, said } => serde_json::json!({
                "kind": "exited",
                "status": status,
                "stderr": said,
                "error": self.to_string(),
            }),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Parse(error) => Some(error),
            Error::Continuation(error) => Some(error),
            Error::Spawn(error) | Error::Read(error) => Some(error),
            Error::RateLimit(_) | Error::Auth(_) | Error::Result(_) | Error::Credential(_) | Error::Exited { .. } => {
                None
            }
        }
    }
}
