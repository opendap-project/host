//! `opendap-sysroot`, run as `opendap sysroot`: the cross-compilation sysroot of Blackbird OS
//! images on the host, which `opendap cross` links against.

#[path = "common.rs"]
mod common;

use std::process::ExitCode;

use clap::{Parser, Subcommand};
use opendap_host_command::entry::{self, Ctx};
use opendap_host_command::meta::{Category, CommandMeta};
use opendap_host_command::{CliError, Global};
use opendap_host_develop::sysroot::{self, SCHEMA, Source};
use opendap_host_platform::HostSystem;

/// The cross-compilation sysroot of Blackbird OS images, installed on the host for opendap cross
#[derive(Debug, Parser)]
#[command(
    name = "opendap sysroot",
    bin_name = "opendap sysroot",
    long_about = "The cross-compilation sysroot of Blackbird OS images, installed on the host for opendap cross: \
        the image's own Debian packages plus their -dev packages.\n\n\
        It lives in $OPENDAP_SYSROOT_DIR, default ~/.cache/opendap/sysroot/trixie-arm64. macOS volumes are \
        case-insensitive and Linux headers are not, so on macOS the default sysroot lives in a case-sensitive \
        APFS sparse image (~/.cache/opendap/sysroot.sparseimage) mounted at ~/.cache/opendap/sysroot.",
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
    /// Where the sysroot is and whether it is installed
    Get,
    /// Unpack a sysroot archive (a tar) into the sysroot's place, replacing what was there
    #[command(
        long_about = "Unpack a sysroot archive (a tar) into the sysroot's place, replacing what was \
        there only once it unpacked.\n\n\
        Blackbird OS releases will publish the sysroot; until they do, there is no release to look up and \
        --from is required: the path or https URL of a sysroot archive (maintainers build one from the image's \
        sysroot profile)."
    )]
    Install {
        /// The archive: a path, or an https URL
        #[arg(long, value_name = "PATH|URL")]
        from: Option<String>,
        /// Refuse the archive unless its SHA-256 is this (64 hex digits)
        #[arg(long, value_name = "HEX")]
        sha256: Option<String>,
    },
}

static META: &[CommandMeta] = &[
    CommandMeta {
        path: "sysroot get",
        summary: "Where the Blackbird OS sysroot is and whether it is installed",
        category: Category::Read,
        idempotent: true,
        targeted: false,
        output_schema: SCHEMA,
        errors: &["host.io"],
        examples: &["opendap sysroot get", "opendap sysroot get --json"],
    },
    CommandMeta {
        path: "sysroot install",
        summary: "Unpack a sysroot archive (path or https URL, SHA-256 checked) into the sysroot's place",
        category: Category::Mutate,
        idempotent: true,
        targeted: false,
        output_schema: SCHEMA,
        errors: &[
            "sysroot.release_unavailable",
            "sysroot.archive_missing",
            "sysroot.download",
            "sysroot.checksum",
            "host.tool_missing",
            "host.io",
        ],
        examples: &[
            "opendap sysroot install --from blackbird-os-sysroot.tar --dry-run",
            "opendap sysroot install --from https://example.org/blackbird-os-sysroot.tar --sha256 HEX --json",
        ],
    },
];

fn main() -> ExitCode {
    entry::plugin_main::<Args>(META, "sysroot", |a| &a.global, run)
}

fn run(ctx: &Ctx, args: Args) -> Result<u8, CliError> {
    let sys = HostSystem;
    let paths = common::sysroot_paths();
    match args.cmd {
        Cmd::Get => {
            let d = sysroot::get(&sys, &paths)?;
            common::emit(&ctx.out, SCHEMA, &d, None, || format!("{}\n", d.path));
        }
        Cmd::Install { from, sha256 } => {
            let source = Source::parse(&from.ok_or_else(sysroot::release_unavailable)?)?;
            let sha = sha256.as_deref().map(sysroot::parse_sha256).transpose()?;
            if ctx.dry_run() {
                let steps = sysroot::plan(&sys, &paths, &source, sha.as_deref())?;
                let d = sysroot::SysrootDoc {
                    path: paths.dest.display().to_string(),
                    installed: false,
                    changed: false,
                    sha256: None,
                };
                common::emit(&ctx.out, SCHEMA, &d, Some(&steps), String::new);
            } else {
                let d = sysroot::install(&sys, &paths, &source, sha.as_deref())?;
                common::emit(&ctx.out, SCHEMA, &d, None, || format!("{}\n", d.path));
            }
        }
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
        let mut paths = leaves(&Args::command(), "sysroot");
        paths.sort();
        let mut meta: Vec<&str> = META.iter().map(|m| m.path).collect();
        meta.sort();
        assert_eq!(paths, meta);
        let p = opendap_host_command::meta::problems(META, &[], opendap_host_develop::SCHEMAS);
        assert!(p.is_empty(), "{p:#?}");
    }
}
