//! `opendap-cross`, run as `opendap cross`: cross-builds the Cargo workspace in the current
//! directory for Blackbird OS on aarch64, against the image's glibc and the installed sysroot.

#[path = "common.rs"]
mod common;

use std::process::ExitCode;

use clap::Parser;
use opendap_host_command::entry::{self, Ctx};
use opendap_host_command::meta::{Category, CommandMeta};
use opendap_host_command::{CliError, Global};
use opendap_host_develop::cross::{self, SCHEMA};
use opendap_host_develop::sysroot;
use opendap_host_platform::HostSystem;

/// Cross-build the Cargo workspace in the current directory for Blackbird OS on aarch64
#[derive(Debug, Parser)]
#[command(
    name = "opendap cross",
    bin_name = "opendap cross",
    long_about = "Cross-build the Cargo workspace in the current directory for Blackbird OS on aarch64.\n\n\
        Subcommands that link (build, test, run, rustc) link with zig (cargo-zigbuild) against the image's own \
        glibc and the libraries of the sysroot (opendap sysroot); the others (check, clippy, doc…) need no linker \
        and run as plain cargo for the same target and sysroot. Tests for aarch64 do not run on the host: \
        `opendap cross test --no-run -p CRATE` builds them, and they run on a device or the virtual T1.\n\n\
        Its own flags come before the cargo subcommand; everything after it goes to cargo. Environment: \
        OPENDAP_SYSROOT_DIR, OPENDAP_GLIBC (default 2.41, Debian trixie's libc6), RUSTFLAGS.",
    disable_version_flag = true
)]
struct Args {
    #[command(flatten)]
    global: Global,
    /// The cargo subcommand and its arguments
    #[arg(value_name = "CARGO_ARGS", required = true, trailing_var_arg = true)]
    cargo: Vec<String>,
}

static META: &[CommandMeta] = &[CommandMeta {
    path: "cross",
    summary: "Cross-build the current Cargo workspace for Blackbird OS on aarch64 against its sysroot",
    category: Category::Mutate,
    idempotent: true,
    targeted: false,
    output_schema: SCHEMA,
    errors: &[
        "input.missing",
        "sysroot.missing",
        "host.tool_missing",
        "host.io",
    ],
    examples: &[
        "opendap cross build --release -p blackbird-composer",
        "opendap cross --dry-run --json build -p blackbird-composer",
    ],
}];

fn main() -> ExitCode {
    entry::plugin_main::<Args>(META, "cross", |a| &a.global, run)
}

fn run(ctx: &Ctx, args: Args) -> Result<u8, CliError> {
    let sys = HostSystem;
    let paths = common::sysroot_paths();
    sysroot::attach(&sys, &paths, false)?;
    let rustflags = common::env("RUSTFLAGS");
    let plan = cross::plan(
        &args.cargo,
        &paths.dest,
        &cross::glibc(&common::env),
        rustflags.as_deref(),
    )?;
    if ctx.dry_run() {
        let d = cross::doc(&sys, &plan);
        if !d.ready {
            // The command would fail: say why, with the command it would have run.
            let details = serde_json::to_value(&d).expect("documents serialize");
            return cross::check(&sys, &plan)
                .map(|_| 0)
                .map_err(|e| e.details(details));
        }
        let steps = [plan.cmd.line()];
        common::emit(&ctx.out, SCHEMA, &d, Some(&steps), String::new);
        return Ok(0);
    }
    let code = cross::run(&sys, &plan)?;
    Ok(u8::try_from(code).unwrap_or(1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn metadata_follows_the_conventions() {
        assert_eq!(Args::command().get_name(), "opendap cross");
        let p =
            opendap_host_command::meta::problems(META, &["cross"], opendap_host_develop::SCHEMAS);
        assert!(p.is_empty(), "{p:#?}");
    }
}
