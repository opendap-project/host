//! `opendap schema`: command metadata merged with the clap tree. A path whose first word is a
//! plugin's asks the plugin (`opendap-<tool> --schema …`).

use std::os::unix::process::CommandExt;
use std::process::Command;

use clap::CommandFactory;
use opendap_host_command::{CliError, schema};
use opendap_host_model::error as codes;

use super::{Ctx, plugin};
use crate::cli::Cli;
use crate::meta::{self, COMMANDS};

pub fn run(ctx: &Ctx, words: &[String]) -> Result<u8, CliError> {
    let path: Vec<&str> = words
        .iter()
        .flat_map(|w| w.split_whitespace())
        .skip_while(|w| *w == "opendap")
        .collect();
    let builtin = path.is_empty() || meta::find(&path.join(" ")).is_some();
    if !builtin && let Some(program) = plugin::find(path[0]) {
        let err = Command::new(&program)
            .arg("--schema")
            .args(&path)
            .args(ctx.out.mode.is_json().then_some("--json"))
            .exec();
        return Err(CliError::new(
            &codes::HOST_IO,
            format!("could not run {}: {err}", program.display()),
        ));
    }
    schema::emit(&ctx.out, &Cli::command(), "", COMMANDS, words)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_documents_flags_and_errors() {
        let root = Cli::command();
        let doc = serde_json::to_value(schema::command_doc(
            &root,
            "",
            meta::find("vm start").unwrap(),
        ))
        .unwrap();
        assert_eq!(doc["command"], "opendap vm start");
        assert_eq!(doc["category"], "mutate");
        assert_eq!(doc["output_schema"], "opendap.vm/v1");
        let flags: Vec<&str> = doc["flags"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["long"].as_str().unwrap())
            .collect();
        assert_eq!(flags, ["--detach", "--wait-timeout"]);
        assert_eq!(doc["arguments"][0]["name"], "name");
        assert_eq!(doc["arguments"][0]["default"], "default");
        let errors: Vec<&str> = doc["errors"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["code"].as_str().unwrap())
            .collect();
        assert!(errors.contains(&"vm.image_missing") && errors.contains(&"input.invalid"));

        let key = serde_json::to_value(schema::command_doc(
            &root,
            "",
            meta::find("input send key").unwrap(),
        ))
        .unwrap();
        // A role is the device's to validate (its description names them), so it has no fixed values.
        assert_eq!(key["arguments"][0]["name"], "role");
        assert!(key["arguments"][0]["values"].is_null());
    }

    #[test]
    fn global_flags_are_listed_once() {
        let root = Cli::command();
        let globals: Vec<String> = root
            .get_arguments()
            .filter(|a| a.is_global_set())
            .map(|a| a.get_id().to_string())
            .collect();
        assert_eq!(globals, ["target", "output", "json", "no_input", "dry_run"]);
    }
}
