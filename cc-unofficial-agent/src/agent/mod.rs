//! The agent: Claude Code's parameters, as the caller states them.
//!
//! This is what the `arguments` on the container's request must
//! be, and every type here derives its JSON Schema so `--schema`
//! can print it — [`schemars::schema_for!`] over [`Agent`] is the
//! whole document, carried by the image's `/.diverge/DIVERGE.md`, the one
//! place the proxy reads it from. One member names a tool:
//! `keyring`, which the harness asks for credentials. The tools the
//! model is served are the civilization's to decide.

mod agent;
mod effort;
mod tools;

pub use agent::*;
pub use effort::*;
pub use tools::*;
