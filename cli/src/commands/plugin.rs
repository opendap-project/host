//! External subcommands (spec §2, the cargo and git pattern): `opendap <tool> …` runs the
//! `opendap-<tool>` plugin beside the `opendap` binary, else on PATH, with the global flags given
//! before the command passed on.

use std::ffi::OsString;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

use opendap_host_command::CliError;
use opendap_host_model::error as codes;

use super::Ctx;

/// A plugin's name, kebab-case only (spec Appendix A.1): never a path.
fn valid(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// The `opendap-<name>` program: beside the running binary first, then on PATH.
pub fn find(name: &str) -> Option<PathBuf> {
    if !valid(name) {
        return None;
    }
    let file = format!("opendap-{name}");
    let beside = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|d| d.join(&file)))
        .filter(|p| p.is_file());
    beside.or_else(|| opendap_host_platform::which(&file))
}

/// The error for a command that is neither built in nor a plugin.
pub fn unknown(name: &str) -> CliError {
    CliError::new(
        &codes::COMMAND_UNKNOWN,
        format!("no command `{name}`, and no opendap-{name} plugin beside opendap or on PATH"),
    )
    .fix("opendap --help")
    .fix("opendap schema")
}

/// Replaces this process with the plugin; returns only when it cannot start.
pub fn run(ctx: &Ctx, argv: &[OsString]) -> Result<u8, CliError> {
    let name = argv
        .first()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let program = find(&name).ok_or_else(|| unknown(&name))?;
    let err = Command::new(&program)
        .args(&ctx.forward)
        .args(&argv[1..])
        .exec();
    Err(CliError::new(
        &codes::HOST_IO,
        format!("could not run {}: {err}", program.display()),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugin_names_are_kebab_case_words() {
        assert!(valid("dev-key") && valid("sysroot"));
        for bad in ["", "../x", "a/b", "Deploy", "x y"] {
            assert!(!valid(bad), "{bad}");
            assert!(find(bad).is_none());
        }
        assert_eq!(unknown("nope").exit_code(), 3);
    }
}
