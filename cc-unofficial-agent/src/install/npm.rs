//! npm, into the install's own directory.

use std::process::Stdio;

use tokio::process::Command;

use super::{BASE, Error};

/// The package. No version is named: an install takes its `latest`
/// tag, the newest release at that moment.
const PACKAGE: &str = "@anthropic-ai/claude-code";

/// The installed package's manifest, which states its version.
const MANIFEST: &str = "/var/lib/diverge-cc/claude-code/lib/node_modules/@anthropic-ai/claude-code/package.json";

/// Install the latest Claude Code into [`BASE`].
///
/// `--prefix` makes [`BASE`] the whole of the install: the package
/// beneath `lib/node_modules`, and its program linked beneath `bin`.
/// So everything npm writes is beneath that one directory, which is
/// what the cache keeps. Waited for as long as it takes.
pub async fn install() -> Result<(), Error> {
    let output = Command::new("npm")
        .args(["install", "--global", "--prefix", BASE])
        .arg(format!("{PACKAGE}@latest"))
        .stdin(Stdio::null())
        .output()
        .await
        .map_err(Error::Npm)?;
    if output.status.success() {
        return Ok(());
    }
    Err(refused(&output))
}

/// The latest version there is, as npm's registry states it now: one
/// small request, and nothing downloaded.
pub async fn latest() -> Result<String, Error> {
    let output = Command::new("npm")
        .args(["view", PACKAGE, "version"])
        .stdin(Stdio::null())
        .output()
        .await
        .map_err(Error::Npm)?;
    if !output.status.success() {
        return Err(refused(&output));
    }
    let version = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if version.is_empty() {
        return Err(refused(&output));
    }
    Ok(version)
}

/// The version that is installed in [`BASE`]: what its manifest says.
pub async fn installed() -> Result<String, Error> {
    let manifest = tokio::fs::read(MANIFEST).await.map_err(Error::Files)?;
    let manifest: Manifest = serde_json::from_slice(&manifest).map_err(Error::Manifest)?;
    Ok(manifest.version)
}

/// What is read of the installed package's manifest.
#[derive(serde::Deserialize)]
struct Manifest {
    version: String,
}

/// npm ran and failed: its exit, and everything it said.
fn refused(output: &std::process::Output) -> Error {
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    Error::Refused {
        status: output.status.code(),
        output: text,
    }
}
