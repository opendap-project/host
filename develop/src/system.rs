//! The port every developer use case acts through: programs and files on the host.

use std::path::{Path, PathBuf};

use opendap_host_model::Error;

/// The host's operating system, where a use case depends on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostOs {
    MacOs,
    Linux,
    Other,
}

/// A program to run, with its arguments, environment and redirections.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Cmd {
    pub program: String,
    pub args: Vec<String>,
    /// Variables set for the program, on top of the inherited environment.
    pub env: Vec<(String, String)>,
    /// A file fed to the program's stdin.
    pub stdin: Option<PathBuf>,
    /// Send the program's stdout to stderr: stdout carries only the command's own document.
    pub quiet_stdout: bool,
    /// Discard the program's stdout and stderr: a best-effort step whose messages help nobody.
    pub silent: bool,
}

impl Cmd {
    pub fn new(program: impl Into<String>) -> Self {
        Cmd {
            program: program.into(),
            ..Cmd::default()
        }
    }

    pub fn arg(mut self, arg: impl Into<String>) -> Self {
        self.args.push(arg.into());
        self
    }

    pub fn args<I: IntoIterator<Item = S>, S: Into<String>>(mut self, args: I) -> Self {
        self.args.extend(args.into_iter().map(Into::into));
        self
    }

    pub fn env(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.env.push((key.into(), value.into()));
        self
    }

    pub fn stdin(mut self, file: impl Into<PathBuf>) -> Self {
        self.stdin = Some(file.into());
        self
    }

    pub fn quiet(mut self) -> Self {
        self.quiet_stdout = true;
        self
    }

    pub fn silent(mut self) -> Self {
        self.silent = true;
        self
    }

    /// The program and its arguments as one shell line, each word quoted when it needs it.
    pub fn line(&self) -> String {
        std::iter::once(&self.program)
            .chain(&self.args)
            .map(|w| quote(w))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// A word as a POSIX shell reads it back unchanged.
pub fn quote(word: &str) -> String {
    let plain = !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./=:@,+%".contains(c));
    if plain {
        word.to_string()
    } else {
        format!("'{}'", word.replace('\'', r"'\''"))
    }
}

/// Programs and files on the host. `opendap-host-platform` implements it for POSIX hosts.
pub trait System {
    fn os(&self) -> HostOs;
    /// A program on PATH.
    fn which(&self, program: &str) -> Option<PathBuf>;
    fn is_dir(&self, path: &Path) -> bool;
    fn is_file(&self, path: &Path) -> bool;
    /// The entries of a folder, sorted; none when it cannot be read.
    fn list(&self, dir: &Path) -> Vec<PathBuf>;
    /// Runs a program to its end with the terminal's stdin, stdout and stderr (unless redirected)
    /// and returns its exit code; a program killed by a signal reports 128 + the signal.
    fn run(&self, cmd: &Cmd) -> Result<i32, Error>;
    /// Runs a program and returns its stdout, or `None` when it cannot start or exits non-zero.
    fn capture(&self, cmd: &Cmd) -> Option<String>;
    fn read(&self, path: &Path) -> Result<Vec<u8>, Error>;
    fn write(&self, path: &Path, data: &[u8]) -> Result<(), Error>;
    fn create_dir_all(&self, path: &Path) -> Result<(), Error>;
    /// Removes a file or a folder with everything in it; nothing to remove is not an error.
    fn remove_all(&self, path: &Path) -> Result<(), Error>;
    fn rename(&self, from: &Path, to: &Path) -> Result<(), Error>;
    fn copy(&self, from: &Path, to: &Path) -> Result<(), Error>;
    fn set_mode(&self, path: &Path, mode: u32) -> Result<(), Error>;
    /// The SHA-256 of a file, as lowercase hex.
    fn sha256(&self, path: &Path) -> Result<String, Error>;
    /// A new private folder; the caller removes it.
    fn temp_dir(&self) -> Result<PathBuf, Error>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_quote_only_what_needs_it() {
        let c = Cmd::new("cargo")
            .args(["zigbuild", "-p", "a b"])
            .arg("it's");
        assert_eq!(c.line(), r"cargo zigbuild -p 'a b' 'it'\''s'");
        assert_eq!(quote(""), "''");
        assert_eq!(quote("--target=aarch64.2.41"), "--target=aarch64.2.41");
    }
}
