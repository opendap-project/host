//! Command metadata, declared once per command. `schema`, the conformance
//! tests and, later, help, MCP tools and docs are generated from it.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    /// Reads state; changes nothing.
    Read,
    /// Changes state on the host or the target.
    Mutate,
    /// Destroys data; needs an explicit target and confirmation or --force.
    Destructive,
    /// Streams events (NDJSON).
    Stream,
}

#[derive(Debug, Clone, Serialize)]
pub struct CommandMeta {
    /// Canonical path without the binary name, for example `vm start`.
    pub path: &'static str,
    pub summary: &'static str,
    pub category: Category,
    /// Running it twice leaves the same state and reports `changed:false` the second time.
    pub idempotent: bool,
    /// Whether the command acts on a device and honours `--target`.
    pub targeted: bool,
    /// Schema ID of the success document.
    pub output_schema: &'static str,
    /// Error codes the command can return, besides the generic usage errors.
    pub errors: &'static [&'static str],
    pub examples: &'static [&'static str],
}

/// The closed verb set (spec Appendix A.1), plus `send` and `capture` from the accepted spec §5.
pub const VERBS: &[&str] = &[
    "list",
    "get",
    "create",
    "update",
    "delete",
    "install",
    "uninstall",
    "start",
    "stop",
    "restart",
    "push",
    "pull",
    "flash",
    "boot",
    "reboot",
    "poweroff",
    "exec",
    "watch",
    "wait",
    "pair",
    "unpair",
    "use",
    "check",
    "fix",
    "search",
    "send",
    "capture",
    "build",
];

/// What breaks the conventions in `metas`: the grammar (`<noun> <verb>`, or one of `top_level`),
/// two examples, a published `/v1` output schema from `schemas`, known error codes.
pub fn problems(metas: &[CommandMeta], top_level: &[&str], schemas: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for m in metas {
        let words: Vec<&str> = m.path.split(' ').collect();
        let ok = match words.as_slice() {
            [single] => top_level.contains(single),
            [_, verb] | [_, verb, _] => VERBS.contains(verb),
            _ => false,
        };
        if !ok {
            out.push(format!("`{}` does not follow the grammar", m.path));
        }
        if m.examples.len() < 2 {
            out.push(format!("`{}` needs two examples", m.path));
        }
        if !(m.output_schema.starts_with("opendap.") && m.output_schema.ends_with("/v1"))
            || !schemas.contains(&m.output_schema)
        {
            out.push(format!(
                "`{}`: unpublished output schema {}",
                m.path, m.output_schema
            ));
        }
        for code in m.errors {
            if opendap_host_model::error::lookup(code).is_none() {
                out.push(format!("`{}`: unknown code {code}", m.path));
            }
        }
    }
    out
}
