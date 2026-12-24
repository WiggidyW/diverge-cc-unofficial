//! Claude Code that was not put in place.

use std::fmt;

/// Why Claude Code is not installed.
#[derive(Debug)]
pub enum Error {
    /// The compartment of the scope `image`, where the cache is,
    /// failed.
    Database(sqlx::Error),
    /// The install's directory could not be made, emptied or read.
    Files(std::io::Error),
    /// npm could not be started at all.
    Npm(std::io::Error),
    /// npm ran and refused: nothing was installed, or the registry
    /// did not answer.
    Refused {
        /// npm's exit code, absent if a signal ended it.
        status: Option<i32>,
        /// Everything npm said, stdout then stderr.
        output: String,
    },
    /// The installed package's manifest did not state a version.
    Manifest(serde_json::Error),
    /// tar could not be started, or its pipe failed.
    Tar(std::io::Error),
    /// tar ran and failed: the archive was not packed or unpacked.
    Archive {
        /// tar's exit code, absent if a signal ended it.
        status: Option<i32>,
        /// Everything tar said.
        output: String,
    },
    /// The cache said the install was there, and then had no archive
    /// of it. Nothing deletes one, so this is a cache someone emptied.
    Gone,
    /// Claude Code was installed, its install script run, and its
    /// program is still not one the kernel runs.
    Unrunnable,
    /// No agent has been registered, so whether to use the cache is
    /// not known yet.
    Unregistered,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Database(error) => write!(f, "the install's cache failed: {error}"),
            Error::Files(error) => write!(f, "the install's directory could not be read or written: {error}"),
            Error::Npm(error) => write!(f, "npm could not be started: {error}"),
            Error::Refused { .. } => write!(f, "npm did not install Claude Code"),
            Error::Manifest(error) => write!(f, "the installed Claude Code does not state its version: {error}"),
            Error::Tar(error) => write!(f, "the install's archive could not be read or written: {error}"),
            Error::Archive { .. } => write!(f, "the install's archive failed"),
            Error::Gone => write!(f, "the install's cache lost the archive while it was being read"),
            Error::Unrunnable => write!(f, "Claude Code was installed, and its program is not one that runs: its install script did not put the native program in place"),
            Error::Unregistered => write!(f, "no agent has been registered"),
        }
    }
}

impl std::error::Error for Error {}

impl From<sqlx::Error> for Error {
    fn from(error: sqlx::Error) -> Self {
        Error::Database(error)
    }
}

impl Error {
    /// The failure as JSON, the shape every refusal has.
    pub fn message(&self) -> serde_json::Value {
        match self {
            Error::Refused { status, output } => serde_json::json!({
                "kind": "install",
                "error": { "status": status, "output": output },
            }),
            Error::Archive { status, output } => serde_json::json!({
                "kind": "archive",
                "error": { "status": status, "output": output },
            }),
            Error::Database(_) | Error::Gone => serde_json::json!({
                "kind": "cache",
                "error": self.to_string(),
            }),
            Error::Files(_) | Error::Tar(_) | Error::Manifest(_) => serde_json::json!({
                "kind": "files",
                "error": self.to_string(),
            }),
            Error::Unrunnable => serde_json::json!({
                "kind": "install",
                "error": self.to_string(),
            }),
            Error::Npm(_) => serde_json::json!({
                "kind": "npm",
                "error": self.to_string(),
            }),
            Error::Unregistered => serde_json::json!({
                "kind": "unregistered",
                "error": self.to_string(),
            }),
        }
    }
}
