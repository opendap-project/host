//! The image build VM, through Lima's `limactl`: its state and mounts (`limactl list --json`), and the
//! commands that create, change, start, stop and enter it. A VM is found by name and never assumed:
//! `opendap image build` creates its own from `build-vm.yaml`, or uses the one `OPENDAP_BUILD_VM` names.

use std::path::{Path, PathBuf};

use crate::Cmd;

/// The VM's definition; its empty `mounts: []` takes the mounts it is created with.
pub const TEMPLATE: &str = include_str!("build-vm.yaml");

/// A folder the build needs in the VM, at the same path as on the host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mount {
    pub path: PathBuf,
    pub writable: bool,
}

/// The VM as `limactl list --json` reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Absent,
    Stopped(Vec<PathBuf>),
    Running(Vec<PathBuf>),
}

/// Reads `limactl list --json NAME` (one JSON object); `~` in a mount's location is `home`.
pub fn parse(json: Option<&str>, home: &Path) -> State {
    let Some(v) = json
        .and_then(|j| j.lines().find(|l| !l.trim().is_empty()))
        .and_then(|l| serde_json::from_str::<serde_json::Value>(l).ok())
    else {
        return State::Absent;
    };
    let mounts = v["config"]["mounts"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|m| m["location"].as_str())
                .map(|l| match l.strip_prefix('~') {
                    Some(rest) => home.join(rest.trim_start_matches('/')),
                    None => PathBuf::from(l),
                })
                .collect()
        })
        .unwrap_or_default();
    match v["status"].as_str() {
        Some("Running") => State::Running(mounts),
        _ => State::Stopped(mounts),
    }
}

/// The mounts in `want` that no existing mount, and no other wanted mount, already holds.
pub fn missing(want: &[Mount], have: &[PathBuf]) -> Vec<Mount> {
    let mut out: Vec<Mount> = Vec::new();
    for m in want {
        let held = have.iter().any(|h| m.path.starts_with(h))
            || want
                .iter()
                .any(|o| o.path != m.path && m.path.starts_with(&o.path));
        if !held && !out.iter().any(|o| o.path == m.path) {
            out.push(m.clone());
        }
    }
    out
}

/// The definition with its mounts filled in.
pub fn definition(mounts: &[Mount]) -> String {
    let lines: String = mounts
        .iter()
        .map(|m| {
            format!(
                "- location: {}\n  writable: {}\n",
                serde_json::Value::String(m.path.display().to_string()),
                m.writable
            )
        })
        .collect();
    if lines.is_empty() {
        return TEMPLATE.to_string();
    }
    TEMPLATE.replace("mounts: []\n", &format!("mounts:\n{lines}"))
}

pub fn list(name: &str) -> Cmd {
    Cmd::new("limactl").args(["list", "--json", name])
}

pub fn create(name: &str, file: &Path) -> Cmd {
    Cmd::new("limactl")
        .args(["create", "--tty=false"])
        .arg(format!("--name={name}"))
        .arg(file.display().to_string())
        .quiet()
}

/// Adds mounts to a stopped VM (`--mount` appends to the existing ones).
pub fn edit(name: &str, add: &[Mount]) -> Cmd {
    let mut c = Cmd::new("limactl").args(["edit", "--tty=false", name]);
    for m in add {
        let w = if m.writable { ":w" } else { "" };
        c = c.arg("--mount").arg(format!("{}{w}", m.path.display()));
    }
    c.quiet()
}

pub fn start(name: &str) -> Cmd {
    Cmd::new("limactl")
        .args(["start", "--tty=false", name])
        .quiet()
}

pub fn stop(name: &str) -> Cmd {
    Cmd::new("limactl").args(["stop", name]).quiet()
}

/// Runs `inner` in the VM, in `workdir`.
pub fn shell(name: &str, workdir: &Path, inner: &Cmd) -> Cmd {
    Cmd::new("limactl")
        .args(["shell", "--workdir"])
        .arg(workdir.display().to_string())
        .arg(name)
        .arg("--")
        .arg(&inner.program)
        .args(inner.args.iter().cloned())
        .quiet()
}
