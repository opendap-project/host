//! `opendap-dev-key`, run as `opendap dev-key`: the development SSH key that Blackbird OS qemu
//! images accept for root (never device images).

#[path = "common.rs"]
mod common;

use std::process::ExitCode;

use clap::{Parser, Subcommand};
use opendap_host_command::entry::{self, Ctx};
use opendap_host_command::meta::{Category, CommandMeta};
use opendap_host_command::{CliError, Global};
use opendap_host_develop::devkey::{self, KeyPaths, SCHEMA};
use opendap_host_platform::HostSystem;

/// The development SSH key that Blackbird OS images built for the virtual board accept for root
#[derive(Debug, Parser)]
#[command(
    name = "opendap dev-key",
    bin_name = "opendap dev-key",
    long_about = "The development SSH key that Blackbird OS images built for the virtual board accept for root (never device images).\n\n\
        It is kept host-wide in $XDG_DATA_HOME/opendap/dev-ssh (default ~/.local/share/opendap/dev-ssh), so every \
        checkout and tool uses one key. The layout is a contract other tools read: id_ed25519 and id_ed25519.pub, \
        and tree/, the file tree that puts the public half in an image (tree/root/.ssh/authorized_keys, an mkosi \
        extra tree).",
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
    /// The key's path, whether it exists, and the image tree; changes nothing
    Get,
    /// Make the key if there is none, and write the image tree from it (idempotent)
    Create,
}

static META: &[CommandMeta] = &[
    CommandMeta {
        path: "dev-key get",
        summary: "The development key's path, whether it exists, and the image tree",
        category: Category::Read,
        idempotent: true,
        targeted: false,
        output_schema: SCHEMA,
        errors: &[],
        examples: &["opendap dev-key get", "opendap dev-key get --json"],
    },
    CommandMeta {
        path: "dev-key create",
        summary: "Make the development key if there is none and write its image tree",
        category: Category::Mutate,
        idempotent: true,
        targeted: false,
        output_schema: SCHEMA,
        errors: &["host.tool_missing", "host.io"],
        examples: &[
            "opendap dev-key create --dry-run",
            "opendap dev-key create --json",
        ],
    },
];

fn main() -> ExitCode {
    entry::plugin_main::<Args>(META, "dev-key", |a| &a.global, run)
}

fn run(ctx: &Ctx, args: Args) -> Result<u8, CliError> {
    let sys = HostSystem;
    let paths = KeyPaths::from_env(&common::env);
    match args.cmd {
        Cmd::Get => {
            let d = devkey::get(&sys, &paths);
            common::emit(&ctx.out, SCHEMA, &d, None, || format!("{}\n", d.key));
        }
        Cmd::Create if ctx.dry_run() => {
            let steps = devkey::plan(&sys, &paths);
            let d = devkey::get(&sys, &paths);
            common::emit(&ctx.out, SCHEMA, &d, Some(&steps), String::new);
        }
        Cmd::Create => {
            let d = devkey::create(&sys, &paths)?;
            common::emit(&ctx.out, SCHEMA, &d, None, || format!("{}\n", d.key));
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
        let mut paths = leaves(&Args::command(), "dev-key");
        paths.sort();
        let mut meta: Vec<&str> = META.iter().map(|m| m.path).collect();
        meta.sort();
        assert_eq!(paths, meta);
        let p = opendap_host_command::meta::problems(META, &[], opendap_host_develop::SCHEMAS);
        assert!(p.is_empty(), "{p:#?}");
    }
}
