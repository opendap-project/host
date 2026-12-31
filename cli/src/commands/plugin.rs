//! External subcommands (spec §2, command standard §1–§3): `opendap <tool> …` runs the
//! `opendap-<tool>` plugin, found by the command standard's shared dispatch (`odw-dispatch`) with
//! the `opendap` front: beside the running binary first, then on PATH, never under a built-in's
//! name, with no maintainer variable exported. The global flags given before the command are passed on.

use std::ffi::OsString;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

use odw_dispatch::discovery::{Search, discover};
use odw_dispatch::{Front, fs::FsHost, model::valid_name};
use opendap_host_command::CliError;
use opendap_host_model::error as codes;

use super::Ctx;

/// The CLI's own nouns (its clap subcommands and `help`): a plugin never shadows one (command
/// standard §2). A test keeps the list equal to the clap tree.
pub const BUILTINS: &[&str] = &[
    "version", "doctor", "schema", "vm", "device", "exec", "screen", "input", "hardware", "help",
];

/// The `opendap` front of the command standard (§1): plugins `opendap-<tool>`, the CLI's nouns as
/// built-ins, and no exported roots, so a plugin never gets `ODAP_*` from `opendap` (§9).
pub const FRONT: Front = Front {
    name: "opendap",
    path_prefixes: &["opendap-"],
    builtins: BUILTINS,
    export_roots: &[],
};

/// Where plugins are looked for: the folder of the running binary, then PATH. No workspace: the
/// CLI never needs a checkout (command standard §1, §3).
fn search() -> Search {
    let beside = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(PathBuf::from));
    let path = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect::<Vec<_>>())
        .unwrap_or_default();
    Search {
        workspace: None,
        path: beside.into_iter().chain(path).collect(),
    }
}

/// The `opendap-<name>` program, as the shared dispatch finds it; `None` for a name that is not a
/// tool name (never a path) or a built-in.
pub fn find(name: &str) -> Option<PathBuf> {
    if !valid_name(name) || BUILTINS.contains(&name) {
        return None;
    }
    discover(&FsHost, &FRONT, &search())
        .get(name)
        .map(|t| t.entry.clone())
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
    use clap::CommandFactory;

    #[test]
    fn plugin_names_are_tool_names() {
        assert!(valid_name("dev-key") && valid_name("sysroot"));
        for bad in ["", "../x", "a/b", "Deploy", "x y", "-x", ".x"] {
            assert!(!valid_name(bad), "{bad}");
            assert!(find(bad).is_none());
        }
        assert_eq!(unknown("nope").exit_code(), 3);
    }

    #[test]
    fn the_builtins_are_the_clap_nouns() {
        let mut nouns: Vec<String> = crate::cli::Cli::command()
            .get_subcommands()
            .map(|c| c.get_name().to_string())
            .chain(["help".to_string()])
            .collect();
        nouns.sort();
        let mut listed: Vec<String> = BUILTINS.iter().map(|s| s.to_string()).collect();
        listed.sort();
        assert_eq!(nouns, listed);
        for b in BUILTINS {
            assert!(find(b).is_none(), "a plugin never shadows {b}");
        }
    }

    #[test]
    fn the_front_exports_no_roots() {
        assert!(FRONT.root_vars().is_empty());
        let s = search();
        assert!(odw_dispatch::cli::exported_roots(&FRONT, &FsHost, &s).is_empty());
    }
}
