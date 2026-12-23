//! npm, into the install's own directory.

use std::process::Stdio;

use tokio::process::Command;

use super::{BASE, Error, PROGRAM};

/// The package. No version is named: an install takes its `latest`
/// tag, the newest release at that moment.
const PACKAGE: &str = "@anthropic-ai/claude-code";

/// Where the package is installed, beneath [`BASE`].
const INSTALLED: &str = "/var/lib/diverge-cc/claude-code/lib/node_modules/@anthropic-ai/claude-code";

/// The installed package's manifest, which states its version.
const MANIFEST: &str = "/var/lib/diverge-cc/claude-code/lib/node_modules/@anthropic-ai/claude-code/package.json";

/// Install the latest Claude Code into [`BASE`], its own install
/// script run, and its program checked: [`runnable`].
///
/// `--prefix` makes [`BASE`] the whole of the install: the package
/// beneath `lib/node_modules`, and its program linked beneath `bin`.
/// So everything npm writes is beneath that one directory, which is
/// what the cache keeps. Waited for as long as it takes.
///
/// npm 12 and later run no package's install script during an
/// install, and Claude Code's is what puts its native program in
/// place of a placeholder. So the package's `postinstall` is run
/// after, as the package itself states it: whatever the script is
/// and wherever it is, it is the package's word, and none of this
/// program's. One the package does not have is nothing. An older npm
/// has run it already, and running it again puts the same program in
/// place.
pub async fn install() -> Result<(), Error> {
    npm(&["install", "--global", "--prefix", BASE, &format!("{PACKAGE}@latest")]).await?;
    npm(&["run", "postinstall", "--if-present", "--prefix", INSTALLED]).await?;
    if runnable().await? {
        return Ok(());
    }
    Err(Error::Unrunnable)
}

/// npm, run with `args`, to its end: anything but success is the
/// refusal, with everything it said.
async fn npm(args: &[&str]) -> Result<(), Error> {
    let output = Command::new("npm").args(args).stdin(Stdio::null()).output().await.map_err(Error::Npm)?;
    if output.status.success() {
        return Ok(());
    }
    Err(refused(&output))
}

/// Whether [`PROGRAM`] is one the kernel runs: a native program, or a
/// script that names its interpreter. The placeholder Claude Code's
/// package ships, until its install script replaces it, is neither,
/// and running it fails with "Exec format error".
pub async fn runnable() -> Result<bool, Error> {
    use tokio::io::AsyncReadExt as _;
    let mut file = match tokio::fs::File::open(PROGRAM).await {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(Error::Files(error)),
    };
    let mut head = [0u8; 4];
    let mut read = 0;
    while read < head.len() {
        match file.read(&mut head[read..]).await.map_err(Error::Files)? {
            0 => break,
            more => read += more,
        }
    }
    Ok(executable(&head[..read]))
}

/// Whether a file that begins with `head` is run by the kernel: ELF's
/// magic, or `#!`.
fn executable(head: &[u8]) -> bool {
    head.starts_with(b"\x7fELF") || head.starts_with(b"#!")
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_native_program_or_a_script_with_its_interpreter_runs() {
        assert!(executable(b"\x7fELF\x02\x01\x01"));
        assert!(executable(b"#!/usr/bin/env node\n"));
        // The placeholder Claude Code's package ships before its install script runs.
        assert!(!executable(b"echo \"claude native binary not installed\" >&2\nexit 1\n"));
        assert!(!executable(b""));
        assert!(!executable(b"\x7fEL"));
    }
}
