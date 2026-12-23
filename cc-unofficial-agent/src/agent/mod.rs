//! The agent: Claude Code's parameters, as the caller states them.
//!
//! This is what the `arguments` on the container's request must
//! be, and every type here derives its JSON Schema so `--schema`
//! can print it — [`schemars::schema_for!`] over [`Agent`] is the
//! whole document, carried by the image's `/.diverge/DIVERGE.md`, the one
//! place the proxy reads it from. No member names a tool: the agent
//! declares its keyring and nothing else, and every other tool it is
//! served is one its record lists on the civilization.

mod agent;
mod effort;
mod tools;

pub use agent::*;
pub use effort::*;
pub use tools::*;
