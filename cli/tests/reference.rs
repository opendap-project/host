//! `docs/reference/commands.md` is generated from the binaries' own help: `opendap`, each of its
//! commands (the paths `opendap schema` lists) and each developer plugin (the paths its `--schema`
//! lists). This test fails when the file is not current; `REFERENCE_WRITE=1 cargo test -p
//! opendap-host-cli --test reference` rewrites it.

use std::path::Path;
use std::process::Command;

const PLUGINS: &[(&str, &str)] = &[
    ("cross", env!("CARGO_BIN_EXE_opendap-cross")),
    ("deploy", env!("CARGO_BIN_EXE_opendap-deploy")),
    ("dev-key", env!("CARGO_BIN_EXE_opendap-dev-key")),
    ("sysroot", env!("CARGO_BIN_EXE_opendap-sysroot")),
    ("image", env!("CARGO_BIN_EXE_opendap-image")),
];

fn output(exe: &str, args: &[&str]) -> String {
    let mut c = Command::new(exe);
    c.args(args).env("OPENDAP_AGENT", "0");
    // Tests never inherit a hook's GIT_* variables (HL-64), nor the person's opendap settings, which
    // help would show as the flags' current values.
    for (k, _) in std::env::vars_os() {
        let k = k.to_string_lossy();
        if k.starts_with("GIT_") || k.starts_with("OPENDAP_") && k != "OPENDAP_AGENT" {
            c.env_remove(k.as_ref());
        }
    }
    let out = c.output().expect("runs");
    assert!(out.status.success(), "{exe} {args:?}");
    String::from_utf8(out.stdout).expect("UTF-8")
}

fn paths(exe: &str, args: &[&str]) -> Vec<String> {
    let v: serde_json::Value = serde_json::from_str(&output(exe, args)).expect("JSON");
    v["items"]
        .as_array()
        .expect("items")
        .iter()
        .map(|c| c["path"].as_str().unwrap().to_string())
        .collect()
}

fn section(out: &mut String, title: &str, help: &str) {
    // clap indents the blank lines of long help; Markdown keeps no trailing spaces.
    let help: Vec<&str> = help.trim_end().lines().map(str::trim_end).collect();
    out.push_str(&format!(
        "## `{title}`\n\n```text\n{}\n```\n\n",
        help.join("\n")
    ));
}

fn render() -> String {
    let opendap = env!("CARGO_BIN_EXE_opendap");
    let mut out = String::from(
        "<!-- Generated from the binaries' --help by cli/tests/reference.rs; do not edit. -->\n\n\
         # Command reference\n\n\
         Every command of `opendap` and of its developer plugins (`opendap-<tool>`, which `opendap <tool>` \
         runs), with its help as the binaries print it. `opendap schema` and each plugin's `--schema` give \
         the same commands as JSON: arguments, flags, output schema and error codes.\n\n",
    );
    section(&mut out, "opendap", &output(opendap, &["--help"]));
    for p in paths(opendap, &["schema", "--json"]) {
        let mut args: Vec<&str> = p.split(' ').collect();
        args.push("--help");
        section(&mut out, &format!("opendap {p}"), &output(opendap, &args));
    }
    for (tool, exe) in PLUGINS {
        for p in paths(exe, &["--schema", "--json"]) {
            let mut args: Vec<&str> = p.split(' ').skip(1).collect();
            args.push("--help");
            let help = output(exe, &args);
            assert!(help.contains(&format!("Usage: opendap {tool}")));
            section(&mut out, &format!("opendap {p}"), &help);
        }
    }
    out.trim_end().to_string() + "\n"
}

#[test]
fn the_command_reference_is_current() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/reference/commands.md");
    let want = render();
    if std::env::var_os("REFERENCE_WRITE").is_some() {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, &want).unwrap();
    }
    let have = std::fs::read_to_string(&file).unwrap_or_default();
    assert!(
        have == want,
        "{} is not current: REFERENCE_WRITE=1 cargo test -p opendap-host-cli --test reference",
        file.display()
    );
}
