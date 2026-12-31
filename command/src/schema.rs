//! `schema` documents (`opendap.schema/v1`): command metadata merged with the clap tree, for
//! `opendap schema` and the `--schema` of every plugin.

use opendap_host_model::error as codes;
use serde::Serialize;

use crate::meta::{Category, CommandMeta};
use crate::output::table;
use crate::{CliError, Output, OutputMode};

pub const SCHEMA: &str = "opendap.schema/v1";

#[derive(Serialize)]
pub struct ArgDoc {
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    long: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    short: Option<char>,
    help: String,
    takes_value: bool,
    required: bool,
    multiple: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    values: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    default: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    env: Option<String>,
}

#[derive(Serialize)]
struct ErrorRef {
    code: &'static str,
    exit: u8,
    retryable: bool,
    summary: &'static str,
}

#[derive(Serialize)]
pub struct CommandDoc {
    command: String,
    path: &'static str,
    summary: &'static str,
    category: Category,
    idempotent: bool,
    targeted: bool,
    output_schema: &'static str,
    arguments: Vec<ArgDoc>,
    flags: Vec<ArgDoc>,
    errors: Vec<ErrorRef>,
    examples: &'static [&'static str],
}

#[derive(Serialize)]
struct All {
    schema: &'static str,
    global_flags: Vec<ArgDoc>,
    items: Vec<CommandDoc>,
}

#[derive(Serialize)]
struct One<'a> {
    schema: &'static str,
    #[serde(flatten)]
    doc: &'a CommandDoc,
}

pub fn arg_doc(a: &clap::Arg) -> ArgDoc {
    // The tree is not built, so num_args is unset; the action says it all.
    let takes_value = a.get_action().takes_values();
    ArgDoc {
        name: a.get_id().to_string(),
        long: a.get_long().map(|l| format!("--{l}")),
        short: a.get_short(),
        help: a.get_help().map(|h| h.to_string()).unwrap_or_default(),
        takes_value,
        required: a.is_required_set(),
        multiple: matches!(a.get_action(), clap::ArgAction::Append),
        values: if takes_value {
            a.get_possible_values()
                .iter()
                .map(|v| v.get_name().to_string())
                .collect()
        } else {
            Vec::new()
        },
        default: a
            .get_default_values()
            .first()
            .map(|v| v.to_string_lossy().into_owned()),
        env: a.get_env().map(|e| e.to_string_lossy().into_owned()),
    }
}

/// The clap command of a metadata path. `root_path` is the path the clap root stands for: empty
/// for `opendap`, the plugin's word for a plugin (`deploy` for `opendap-deploy`).
pub fn find_clap<'a>(
    root: &'a clap::Command,
    root_path: &str,
    path: &str,
) -> Option<&'a clap::Command> {
    let rest = if root_path.is_empty() {
        path
    } else if path == root_path {
        ""
    } else {
        path.strip_prefix(root_path)?.strip_prefix(' ')?
    };
    rest.split(' ')
        .filter(|w| !w.is_empty())
        .try_fold(root, |c, name| c.find_subcommand(name))
}

pub fn command_doc(root: &clap::Command, root_path: &str, m: &'static CommandMeta) -> CommandDoc {
    let cmd = find_clap(root, root_path, m.path).expect("metadata matches the clap tree (tested)");
    let (mut arguments, mut flags) = (Vec::new(), Vec::new());
    for a in cmd.get_arguments().filter(|a| !a.is_global_set()) {
        if a.is_positional() {
            arguments.push(arg_doc(a))
        } else {
            flags.push(arg_doc(a))
        }
    }
    let errors = m
        .errors
        .iter()
        .chain(["input.invalid"].iter())
        .filter_map(|c| codes::lookup(c))
        .map(|c| ErrorRef {
            code: c.code,
            exit: c.exit,
            retryable: c.retryable,
            summary: c.summary,
        })
        .collect();
    CommandDoc {
        command: format!("opendap {}", m.path),
        path: m.path,
        summary: m.summary,
        category: m.category,
        idempotent: m.idempotent,
        targeted: m.targeted,
        output_schema: m.output_schema,
        arguments,
        flags,
        errors,
        examples: m.examples,
    }
}

/// Prints the document of one command (`words` names it) or of every command in `metas`.
pub fn emit(
    out: &Output,
    root: &clap::Command,
    root_path: &str,
    metas: &'static [CommandMeta],
    words: &[String],
) -> Result<u8, CliError> {
    let path = words
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let path = path.strip_prefix("opendap ").unwrap_or(&path).to_string();
    if !path.is_empty() {
        let m = metas.iter().find(|m| m.path == path).ok_or_else(|| {
            CliError::new(&codes::COMMAND_UNKNOWN, format!("no command `{path}`"))
                .fix("opendap schema")
        })?;
        let doc = command_doc(root, root_path, m);
        let human = format!(
            "{}\n  {}\n  category: {:?}, idempotent: {}\n  output: {}\n",
            doc.command, m.summary, m.category, m.idempotent, m.output_schema
        );
        out.emit(
            &One {
                schema: SCHEMA,
                doc: &doc,
            },
            || human,
        );
        return Ok(0);
    }
    let all = All {
        schema: SCHEMA,
        global_flags: root
            .get_arguments()
            .filter(|a| a.is_global_set())
            .map(arg_doc)
            .collect(),
        items: metas
            .iter()
            .map(|m| command_doc(root, root_path, m))
            .collect(),
    };
    let plain = out.mode == OutputMode::Plain;
    out.emit(&all, || {
        if plain {
            return metas.iter().map(|m| format!("{}\n", m.path)).collect();
        }
        let rows: Vec<Vec<String>> = metas
            .iter()
            .map(|m| {
                vec![
                    m.path.to_string(),
                    format!("{:?}", m.category).to_lowercase(),
                    m.summary.to_string(),
                ]
            })
            .collect();
        table(&["COMMAND", "CATEGORY", "SUMMARY"], &rows)
    });
    Ok(0)
}

/// Leaf command paths of a clap tree, below `prefix`.
pub fn leaves(cmd: &clap::Command, prefix: &str) -> Vec<String> {
    let mut out = Vec::new();
    for sub in cmd.get_subcommands() {
        let path = if prefix.is_empty() {
            sub.get_name().to_string()
        } else {
            format!("{prefix} {}", sub.get_name())
        };
        if sub.get_subcommands().next().is_none() {
            out.push(path);
        } else {
            out.extend(leaves(sub, &path));
        }
    }
    if out.is_empty() && !prefix.is_empty() {
        out.push(prefix.to_string());
    }
    out
}
