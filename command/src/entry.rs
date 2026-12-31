//! Entry points: how `opendap` and every `opendap-<tool>` plugin turn arguments into a run, an
//! output mode and an exit code, the same way (spec Appendix A.2 to A.4).

use std::ffi::OsString;
use std::io::IsTerminal;
use std::process::ExitCode;

use clap::error::ErrorKind;
use opendap_host_model::error as codes;

use crate::env::{Tty, agent_detected, interactive_allowed};
use crate::meta::CommandMeta;
use crate::{CliError, Global, Output, OutputMode};

/// What a plugin's command runs with.
#[derive(Debug, Clone)]
pub struct Ctx {
    pub out: Output,
    pub global: Global,
    /// Prompts and interactive sessions are allowed.
    pub interactive: bool,
}

impl Ctx {
    pub fn dry_run(&self) -> bool {
        self.global.dry_run
    }
}

fn mode_of(global: &Global, agent: bool, tty: Tty) -> Output {
    let env_output = std::env::var("OPENDAP_OUTPUT").ok();
    let flag = global.output.as_deref().and_then(OutputMode::parse);
    let mode = OutputMode::resolve(flag, global.json, env_output.as_deref(), agent, tty.stdout);
    Output::new(mode, agent, tty.stdout)
}

/// A plugin's `main`: `--schema [path]` prints its commands' documents; anything else parses as
/// `P`, whose global flags `global` returns, and runs. Errors go out as the envelope.
pub fn plugin_main<P: clap::Parser>(
    metas: &'static [CommandMeta],
    root_path: &str,
    global: impl Fn(&P) -> &Global,
    run: impl FnOnce(&Ctx, P) -> Result<u8, CliError>,
) -> ExitCode {
    let agent = agent_detected();
    let tty = Tty::detect();
    let args: Vec<OsString> = std::env::args_os().collect();
    if args.get(1).is_some_and(|a| a == "--schema") {
        return schema(metas, root_path, &P::command(), &args[2..], agent, tty);
    }
    let parsed = with_examples(P::command(), root_path, metas)
        .try_get_matches_from(&args)
        .and_then(|mut m| P::from_arg_matches_mut(&mut m));
    let p = match parsed {
        Ok(p) => p,
        Err(e) => return usage_error(e, agent, tty),
    };
    let g = global(&p).clone();
    let ci = std::env::var_os("CI").is_some_and(|v| !v.is_empty());
    let ctx = Ctx {
        out: mode_of(&g, agent, tty),
        interactive: interactive_allowed(g.no_input, agent, ci, tty),
        global: g,
    };
    finish(&ctx.out, run(&ctx, p))
}

/// Each command's help ends with its examples, from its metadata (spec Appendix A.10).
pub fn with_examples(root: clap::Command, root_path: &str, metas: &[CommandMeta]) -> clap::Command {
    let mut root = root;
    for m in metas {
        let text = std::iter::once("Examples:".to_string())
            .chain(m.examples.iter().map(|e| format!("  {e}")))
            .collect::<Vec<_>>()
            .join("\n");
        let sub = m.path.strip_prefix(root_path).unwrap_or(m.path).trim();
        root = if sub.is_empty() {
            root.after_help(text)
        } else {
            root.mut_subcommand(sub, |c| c.after_help(text))
        };
    }
    root
}

/// The exit code of a result, with the error rendered.
pub fn finish(out: &Output, result: Result<u8, CliError>) -> ExitCode {
    match result {
        Ok(code) => ExitCode::from(code),
        Err(err) => {
            out.error(&err);
            ExitCode::from(err.exit_code())
        }
    }
}

fn schema(
    metas: &'static [CommandMeta],
    root_path: &str,
    root: &clap::Command,
    rest: &[OsString],
    agent: bool,
    tty: Tty,
) -> ExitCode {
    let mut global = Global::default();
    let mut path = Vec::new();
    let mut words = rest.iter().map(|a| a.to_string_lossy().into_owned());
    while let Some(w) = words.next() {
        match w.as_str() {
            "--json" => global.json = true,
            "-o" | "--output" => global.output = words.next(),
            _ if w.starts_with("--output=") => global.output = Some(w["--output=".len()..].into()),
            _ if w.starts_with('-') => {}
            _ => path.push(w),
        }
    }
    let out = mode_of(&global, agent, tty);
    finish(
        &out,
        crate::schema::emit(&out, root, root_path, metas, &path),
    )
}

/// clap errors: help and version go out as clap renders them; usage errors also produce the
/// `input.invalid` envelope in JSON modes. Exit code 2.
pub fn usage_error(e: clap::Error, agent: bool, tty: Tty) -> ExitCode {
    if matches!(e.kind(), ErrorKind::DisplayHelp | ErrorKind::DisplayVersion) {
        let _ = e.print();
        return ExitCode::SUCCESS;
    }
    if e.kind() == ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand {
        let _ = e.print();
        return ExitCode::from(codes::exit::USAGE);
    }
    // Best effort: the arguments did not parse, so look for the output flags by hand.
    let args: Vec<String> = std::env::args().collect();
    let env_output = std::env::var("OPENDAP_OUTPUT").ok();
    let json_flag = args.iter().any(|a| a == "--json");
    let flag = args
        .windows(2)
        .find(|w| w[0] == "-o" || w[0] == "--output")
        .and_then(|w| OutputMode::parse(&w[1]))
        .or_else(|| {
            args.iter()
                .find_map(|a| a.strip_prefix("--output=").and_then(OutputMode::parse))
        });
    let mode = OutputMode::resolve(
        flag,
        json_flag,
        env_output.as_deref(),
        agent,
        std::io::stdout().is_terminal(),
    );
    let out = Output::new(mode, agent, tty.stdout);
    if mode.is_json() {
        let rendered = e.to_string();
        let msg = rendered
            .lines()
            .next()
            .unwrap_or("invalid usage")
            .trim_start_matches("error: ")
            .to_string();
        let err = CliError::new(&codes::INPUT_INVALID, msg)
            .details(serde_json::json!({ "usage": rendered.trim_end() }));
        println!("{}", out.json_string(&err.document()));
    }
    let _ = e.print();
    ExitCode::from(codes::exit::USAGE)
}
