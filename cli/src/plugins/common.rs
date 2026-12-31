//! What the developer plugins share: the environment lookup, the sysroot's place, and plans
//! printed under --dry-run. Included by each plugin's binary.

use opendap_host_command::Output;
use opendap_host_develop::System;
use opendap_host_develop::sysroot::SysrootPaths;
use opendap_host_platform::HostSystem;
use serde::Serialize;

/// The process environment, as the use cases read it.
pub fn env(key: &str) -> Option<String> {
    std::env::var(key).ok()
}

#[allow(dead_code)]
pub fn sysroot_paths() -> SysrootPaths {
    SysrootPaths::from_env(&env, HostSystem.os())
}

/// A document with the plugin's schema ID first.
#[derive(Serialize)]
pub struct Doc<'a, T: Serialize> {
    pub schema: &'static str,
    #[serde(flatten)]
    pub body: &'a T,
    /// Under --dry-run: what would run, and nothing changed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<&'a [String]>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dry_run: bool,
}

/// Prints `body` as `schema`; under a plan, its steps go to stderr in human modes.
pub fn emit<T: Serialize>(
    out: &Output,
    schema: &'static str,
    body: &T,
    plan: Option<&[String]>,
    human: impl FnOnce() -> String,
) {
    if let Some(steps) = plan
        && !out.mode.is_json()
    {
        for s in steps {
            eprintln!("would run: {s}");
        }
    }
    let doc = Doc {
        schema,
        body,
        plan,
        dry_run: plan.is_some(),
    };
    out.emit(&doc, human);
}
