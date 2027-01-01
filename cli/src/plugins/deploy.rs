//! `opendap-deploy`, run as `opendap deploy`: deploys the current Cargo workspace's binaries to a
//! running device as a development system extension, without rebuilding the image.

#[path = "common.rs"]
mod common;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use opendap_host_command::entry::{self, Ctx};
use opendap_host_command::meta::{Category, CommandMeta};
use opendap_host_command::{CliError, Global};
use opendap_host_develop::deploy::{self, DEFAULT_EXTENSION, SCHEMA};
use opendap_host_develop::{cross, sysroot};
use opendap_host_model::error as codes;
use opendap_host_model::vm::DEFAULT_NAME;
use opendap_host_platform::HostSystem;
use opendap_host_transports_emulator::VirtualDevice;

/// Deploy the current Cargo workspace's binaries to a running device as a development extension
#[derive(Debug, Parser)]
#[command(
    name = "opendap deploy",
    bin_name = "opendap deploy",
    long_about = "Deploy the current Cargo workspace's binaries to a running device as a development system \
        extension, without rebuilding the image.\n\n\
        Each deployable crate declares, in its own Cargo.toml, [package.metadata.opendap.deploy] \
        extension = \"NAME\" and restart = [\"unit\", …]; one workspace can hold the crates of several \
        extensions. The default is every crate of --extension; named crates must share one extension. Naming \
        crates updates only those in the extension and keeps the others; the default list replaces the \
        extension, so a crate dropped from it leaves the device too.\n\n\
        The binaries are cross-built (opendap cross) and go to /usr/lib/blackbird/<binary> inside \
        /var/lib/extensions/opendap-dev-<extension>, merged with `systemd-sysext refresh`; the crates' units are \
        restarted. `systemd-sysext unmerge` and removing the folder return the device to its image.\n\n\
        Target: the running virtual T1 (vm:default); OPENDAP_DEVICE_SSH=\"ssh root@HOST\" names another \
        device, as a command that runs a shell script given as its last argument.",
    disable_version_flag = true
)]
struct Args {
    #[command(flatten)]
    global: Global,
    /// Build debug binaries instead of release ones
    #[arg(long)]
    debug: bool,
    /// The extension whose crates deploy when none is named
    #[arg(long, value_name = "NAME", default_value = DEFAULT_EXTENSION)]
    extension: String,
    /// Crates to deploy (default: every crate of --extension)
    #[arg(value_name = "CRATE")]
    crates: Vec<String>,
}

static META: &[CommandMeta] = &[CommandMeta {
    path: "deploy",
    summary: "Deploy the current Cargo workspace's binaries to a running device as a development extension",
    category: Category::Mutate,
    idempotent: true,
    targeted: true,
    output_schema: SCHEMA,
    errors: &[
        "cargo.not_found",
        "cargo.metadata",
        "deploy.extensions",
        "deploy.unsafe",
        "deploy.no_crates",
        "deploy.no_binaries",
        "sysroot.missing",
        "build.failed",
        "target.invalid",
        "target.unsupported",
        "workspace.not_found",
        "transport.ssh_failed",
        "host.tool_missing",
        "host.io",
    ],
    examples: &[
        "opendap deploy --dry-run",
        "opendap deploy --extension board",
        "opendap deploy --json blackbird-composer",
    ],
}];

fn main() -> ExitCode {
    entry::plugin_main::<Args>(META, "deploy", |a| &a.global, run)
}

/// The device, as reported, and the command that runs a script on it (located only when used).
struct Remote {
    label: String,
    ssh: Option<Vec<String>>,
}

fn remote(ctx: &Ctx) -> Result<Remote, CliError> {
    if let Some(ssh) = common::env("OPENDAP_DEVICE_SSH").filter(|s| !s.trim().is_empty()) {
        let words = ssh.split_whitespace().map(String::from).collect();
        return Ok(Remote {
            label: ssh,
            ssh: Some(words),
        });
    }
    let vm = format!("vm:{DEFAULT_NAME}");
    match ctx.global.target.as_deref() {
        None => Ok(Remote { label: vm, ssh: None }),
        Some(t) if t == vm => Ok(Remote { label: vm, ssh: None }),
        Some(t) => match t.parse::<opendap_host_model::Target>() {
            Err(e) => Err(CliError::new(&codes::TARGET_INVALID, format!("--target: {e}"))),
            Ok(_) => Err(CliError::new(&codes::TARGET_UNSUPPORTED, format!("deploy cannot reach {t} yet"))
                .hint("Deploy reaches the virtual T1, or the device OPENDAP_DEVICE_SSH names (for example \"ssh root@HOST\").")),
        },
    }
}

fn run(ctx: &Ctx, args: Args) -> Result<u8, CliError> {
    let sys = HostSystem;
    let cwd = std::env::current_dir()
        .map_err(|e| CliError::new(&codes::HOST_IO, format!("no current directory: {e}")))?;
    let metadata = deploy::metadata(&sys, &cwd)?;
    let plan = deploy::plan(&metadata, &args.crates, &args.extension, !args.debug)?;
    let target = remote(ctx)?;
    let paths = common::sysroot_paths();
    sysroot::attach(&sys, &paths, false)?;
    let rustflags = common::env("RUSTFLAGS");
    let build = cross::plan(
        &deploy::build_args(&plan),
        &paths.dest,
        &cross::glibc(&common::env),
        rustflags.as_deref(),
    )?;
    if ctx.dry_run() {
        let steps = deploy::steps(&plan, &build, &target.label);
        let d = deploy::doc(&plan, &target.label, false);
        common::emit(&ctx.out, SCHEMA, &d, Some(&steps), String::new);
        return Ok(0);
    }
    let ssh = match target.ssh.clone() {
        Some(words) => words,
        None => {
            let tool = VirtualDevice::locate()?.tool().display().to_string();
            vec![tool, "ssh".into(), "--".into()]
        }
    };
    let target_dir = metadata["target_directory"]
        .as_str()
        .map(PathBuf::from)
        .unwrap_or_else(|| cwd.join("target"));
    deploy::run(&sys, &plan, &build, &target_dir, &ssh)?;
    let d = deploy::doc(&plan, &target.label, true);
    common::emit(&ctx.out, SCHEMA, &d, None, || {
        format!("deployed {}: {}\n", d.extension, d.crates.join(" "))
    });
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn metadata_follows_the_conventions() {
        assert_eq!(Args::command().get_name(), "opendap deploy");
        let p =
            opendap_host_command::meta::problems(META, &["deploy"], opendap_host_develop::SCHEMAS);
        assert!(p.is_empty(), "{p:#?}");
    }
}
