//! The Claude Code agent.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{Effort, Tools};

/// What the agent runs: the model, how it thinks, and which of Claude
/// Code's built-in tools are on. No credential is an argument.
//
// An agent running against Claude Code.
//
// Far fewer knobs than OpenRouter's, and not because anything is
// missing: Claude Code is an agent harness in its own right, so
// the sampling decisions OpenRouter exposes are made inside it.
// What it does expose is its tools: [`tools`](Self::tools) is the
// exact set of built-ins the model is given, every switch stated,
// passed to Claude Code as `--tools`. The tools of the other kind,
// the tool containers the civilization serves it, are no argument: they
// are the ones the agent has there.
//
// # Credentials
//
// None is an argument. What Claude Code signs in with is in the
// agent's keyring, a tool the agent names: see
// [`keyring`](crate::keyring).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct Agent {
    /// The model to run.
    pub model: String,
    /// The keyring the agent signs in from, by its tool template's
    /// id.
    #[schemars(length(equal = 64), pattern(r"^[0-9a-f]{64}$"))]
    pub keyring: String,
    /// Whether Claude Code's install is kept in the database, for every
    /// agent of this image to unpack: with `true`, the first container to
    /// start installs Claude Code from npm and keeps it, and the others
    /// unpack what was kept; with `false`, every container installs it
    /// from npm as it starts, and nothing is kept.
    pub use_install_cache: bool,
    /// Claude Code's built-in tools to switch on. Each one left out
    /// or `false` is off, and with `tools` left out all of them are
    /// off. The tools Diverge serves the agent, and `Skill`, are
    /// always on.
    #[serde(default)]
    pub tools: Tools,
    /// Whether to think before answering.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking: Option<bool>,
    /// How much effort to spend thinking. It means something only
    /// with `thinking` on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<Effort>,
}

impl Agent {
    /// What is wrong with the agent as it is written, or `None` where
    /// nothing is.
    pub fn refused(&self) -> Option<String> {
        let id = &self.keyring;
        let written = id.len() == 64 && id.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
        (!written).then(|| format!("`keyring` is a tool template's id, 64 lowercase hexadecimal characters, and {id:?} is not"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keyring_is_required_and_named_by_its_template_id() {
        let example = |keyring: &str| Agent { model: "claude-opus-5-6".to_owned(), keyring: keyring.to_owned(), ..Agent::default() };
        assert_eq!(example(&"a1".repeat(32)).refused(), None);
        for id in ["", "my-keyring", &"a".repeat(63), &"a".repeat(65), &"A1".repeat(32), &"g".repeat(64)] {
            assert!(example(id).refused().is_some(), "{id}");
        }
    }

    #[test]
    fn what_is_missing_or_unknown_is_refused() {
        let whole = serde_json::json!({ "model": "claude-opus-5-6", "keyring": "a1".repeat(32), "use_install_cache": true, "tools": { "bash": true } });
        let taken = |value: &serde_json::Value| serde_json::from_value::<Agent>(value.clone()).is_ok();
        assert!(taken(&whole));
        for member in ["model", "keyring", "use_install_cache"] {
            let mut without = whole.clone();
            without.as_object_mut().expect("an object").remove(member);
            assert!(!taken(&without), "{member}");
        }
        for (member, value) in [
            ("keyring_manager", serde_json::json!(true)),
            ("efort", serde_json::json!("low")),
            ("tools", serde_json::json!({ "bsh": true })),
            ("tools", serde_json::json!({ "todo_write": true })),
        ] {
            let mut with = whole.clone();
            with[member] = value;
            assert!(!taken(&with), "{with}");
        }
    }
}
