//! `opendap-image`, run as `opendap image build`: builds a Blackbird OS image definition, or a derivative
//! that includes it, with mkosi in a Debian build VM, for developers.

#[path = "common.rs"]
mod common;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use opendap_host_command::entry::{self, Ctx};
use opendap_host_command::meta::{Category, CommandMeta};
use opendap_host_command::{CliError, Global};
use opendap_host_develop::image::{self, DEFAULT_PROFILE, Request, SCHEMA};
use opendap_host_model::error as codes;
use opendap_host_platform::HostSystem;

/// Build Blackbird OS images and derivatives of them, with mkosi in a Debian build VM
#[derive(Debug, Parser)]
#[command(
    name = "opendap image",
    bin_name = "opendap image",
    long_about = "Build Blackbird OS images and derivatives of them, with mkosi in a Debian build VM.\n\n\
        `build` builds an image definition: Blackbird OS's own (the blackbird checkout's os/image) or a \
        derivative whose mkosi.conf includes it (Include=<blackbird>/os/image). Each profile's inputs (the \
        board support package, the development key, the fonts) come from the table the blackbird checkout \
        publishes, os/image/profiles.toml, and are passed to mkosi, never written into the definition.\n\n\
        The build VM is Lima's OPENDAP_BUILD_VM (default opendap-build), created on first use from the \
        definition that ships with this command, with the image definition's folder and the blackbird \
        checkout mounted at their own paths; a folder it lacks is added. A VM the build started is stopped \
        afterwards unless --keep-vm.",
    disable_version_flag = true,
    subcommand_required = true
)]
struct Args {
    #[command(flatten)]
    global: Global,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Debug, Subcommand)]
enum Cmd {
    /// Build a profile (default disk) of the image definition in the current folder or --dir
    Build {
        /// The profile: an output format of Blackbird OS's os/image/profiles.toml (disk, oci, sysroot)
        #[arg(value_name = "PROFILE", default_value = DEFAULT_PROFILE)]
        profile: String,
        /// The image definition's folder (default: the current folder)
        #[arg(long, value_name = "DIR")]
        dir: Option<PathBuf>,
        /// The blackbird checkout (default: the one the definition's Include= names)
        #[arg(long, value_name = "DIR")]
        blackbird: Option<PathBuf>,
        /// Another board's support package instead of the profile's own (never with the development key)
        #[arg(long, value_name = "PATH")]
        bsp: Option<PathBuf>,
        /// Leave the build VM running after the build when this run started it
        #[arg(long)]
        keep_vm: bool,
    },
}

static META: &[CommandMeta] = &[CommandMeta {
    path: "image build",
    summary: "Build a Blackbird OS image definition, or a derivative of it, with mkosi in a Debian build VM",
    category: Category::Mutate,
    idempotent: true,
    targeted: false,
    output_schema: SCHEMA,
    errors: &[
        "image.project_invalid",
        "image.blackbird_not_found",
        "image.profiles_missing",
        "image.profile_unknown",
        "image.bsp_invalid",
        "image.fonts_missing",
        "dev_key.missing",
        "image.vm_failed",
        "image.build_failed",
        "host.tool_missing",
        "host.io",
    ],
    examples: &[
        "opendap image build oci --dry-run",
        "opendap image build disk --json",
        "opendap image build disk --dir blackbird/os/image",
    ],
}];

fn main() -> ExitCode {
    entry::plugin_main::<Args>(META, "image", |a| &a.global, run)
}

fn absolute(dir: Option<PathBuf>) -> Result<PathBuf, CliError> {
    let d = dir.unwrap_or_else(|| PathBuf::from("."));
    std::fs::canonicalize(&d).map_err(|e| {
        CliError::new(
            &codes::IMAGE_PROJECT_INVALID,
            format!("{}: {e}", d.display()),
        )
        .fix("opendap image build --dir DIR")
    })
}

fn run(ctx: &Ctx, args: Args) -> Result<u8, CliError> {
    let Cmd::Build {
        profile,
        dir,
        blackbird,
        bsp,
        keep_vm,
    } = args.cmd;
    let req = Request {
        profile,
        project: absolute(dir)?,
        blackbird,
        bsp,
        keep_vm,
    };
    let sys = HostSystem;
    if ctx.dry_run() {
        let (doc, steps) = image::plan(&sys, &common::env, &req)?;
        common::emit(&ctx.out, SCHEMA, &doc, Some(&steps), String::new);
    } else {
        let doc = image::build(&sys, &common::env, &req)?;
        common::emit(&ctx.out, SCHEMA, &doc, None, || {
            format!("{}\n", doc.output_dir)
        });
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;
    use opendap_host_command::schema::leaves;

    #[test]
    fn metadata_matches_the_commands() {
        let mut paths = leaves(&Args::command(), "image");
        paths.sort();
        let mut meta: Vec<&str> = META.iter().map(|m| m.path).collect();
        meta.sort();
        assert_eq!(paths, meta);
        let p = opendap_host_command::meta::problems(META, &[], opendap_host_develop::SCHEMAS);
        assert!(p.is_empty(), "{p:#?}");
    }
}
