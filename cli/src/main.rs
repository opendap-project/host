//! `opendap`: the command-line tool for the T1 and Blackbird OS.
//!
//! Interface layer: parses arguments, wires the adapters into `opendap-host-core`
//! and renders the results through `opendap-host-command`.

mod cli;
mod commands;
mod meta;

use std::process::ExitCode;

use clap::Parser;
use opendap_host_command::entry;
use opendap_host_command::env::{Tty, agent_detected, interactive_allowed};
use opendap_host_command::{CliError, Output, OutputMode};
use opendap_host_model::error as codes;

use crate::cli::Cli;
use crate::commands::Ctx;

fn main() -> ExitCode {
    let agent = agent_detected();
    let tty = Tty::detect();
    let env_output = std::env::var("OPENDAP_OUTPUT").ok();

    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) => return entry::usage_error(e, agent, tty),
    };

    let flag = cli.global.output.as_deref().and_then(OutputMode::parse);
    let mode = OutputMode::resolve(
        flag,
        cli.global.json,
        env_output.as_deref(),
        agent,
        tty.stdout,
    );
    let out = Output::new(mode, agent, tty.stdout);

    if cli.version {
        println!("{}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    let Some(command) = cli.command else {
        let err = CliError::new(&codes::INPUT_MISSING, "no command given")
            .fix("opendap --help")
            .fix("opendap schema");
        out.error(&err);
        return ExitCode::from(err.exit_code());
    };

    let target = match cli.global.target.as_deref().map(str::parse) {
        None => None,
        Some(Ok(t)) => Some(t),
        Some(Err(e)) => {
            let err = CliError::new(&codes::TARGET_INVALID, format!("--target: {e}"));
            out.error(&err);
            return ExitCode::from(err.exit_code());
        }
    };

    let ci = std::env::var_os("CI").is_some_and(|v| !v.is_empty());
    let ctx = Ctx {
        out,
        target,
        dry_run: cli.global.dry_run,
        forward: cli.global.forward(),
        interactive: interactive_allowed(cli.global.no_input, agent, ci, tty),
    };

    entry::finish(&ctx.out, commands::run(&ctx, command))
}
