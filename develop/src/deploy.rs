//! Deploying a Cargo workspace's binaries to a running device as a development system extension,
//! without rebuilding the image.
//!
//! Each deployable crate declares, in its own `Cargo.toml`, `[package.metadata.opendap.deploy]`
//! `extension = "NAME"` and `restart = ["unit", …]`, so one workspace can hold the crates of
//! several extensions (RFC 0022). The default is every crate of the extension asked for (default
//! `system`); named crates must share one extension. Naming crates updates only those in the
//! extension and keeps the others; the default list replaces the extension, so a crate dropped
//! from it leaves the device too.
//!
//! Each crate's binaries go to `/usr/lib/blackbird/<binary>` (RFC 0017 §3), inside
//! `/var/lib/extensions/opendap-dev-<extension>/`, merged with `systemd-sysext refresh`; the crates'
//! units are restarted. `systemd-sysext unmerge` and removing the folder return the device to its
//! image.

use std::path::{Path, PathBuf};

use opendap_host_model::Error;
use opendap_host_model::error as codes;
use serde::Serialize;
use serde_json::Value;

use crate::cross::{self, CrossPlan, TARGET};
use crate::{Cmd, HostOs, System};

pub const SCHEMA: &str = "opendap.deploy/v1";
pub const DEFAULT_EXTENSION: &str = "system";
/// Development extensions carry this prefix on the device, beside the image's own.
pub const EXTENSION_PREFIX: &str = "opendap-dev-";

/// One deploy: which crates, into which extension, and what restarts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeployPlan {
    /// The extension's name on the device, `opendap-dev-<extension>`.
    pub extension: String,
    pub crates: Vec<String>,
    /// Their binaries, by their `[[bin]]` names.
    pub binaries: Vec<String>,
    pub release: bool,
    pub restart: Vec<String>,
    /// Named crates keep the extension's other binaries on the device.
    pub keep: bool,
}

impl DeployPlan {
    pub fn profile(&self) -> &'static str {
        if self.release { "release" } else { "debug" }
    }
}

/// `opendap.deploy/v1`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeployDoc {
    pub extension: String,
    pub crates: Vec<String>,
    pub profile: String,
    pub restart: Vec<String>,
    pub target: String,
    pub done: bool,
    pub changed: bool,
}

pub fn doc(plan: &DeployPlan, target: &str, done: bool) -> DeployDoc {
    DeployDoc {
        extension: plan.extension.clone(),
        crates: plan.crates.clone(),
        profile: plan.profile().into(),
        restart: plan.restart.clone(),
        target: target.into(),
        done,
        changed: done,
    }
}

/// `cargo metadata --no-deps` of the workspace in `dir`.
pub fn metadata(sys: &dyn System, dir: &Path) -> Result<Value, Error> {
    if !sys.is_file(&dir.join("Cargo.toml")) {
        return Err(Error::new(
            &codes::CARGO_NOT_FOUND,
            format!("no Cargo.toml in {}", dir.display()),
        )
        .fix("cd <cargo workspace> && opendap deploy"));
    }
    let cmd = Cmd::new("cargo").args(["metadata", "--no-deps", "--format-version", "1"]);
    let failed = || {
        Error::new(
            &codes::CARGO_METADATA,
            format!("cargo metadata failed in {}", dir.display()),
        )
        .fix("cargo metadata --no-deps")
    };
    let text = sys.capture(&cmd).ok_or_else(failed)?;
    serde_json::from_str(&text).map_err(|_| failed())
}

/// A name that reaches the device's shell: letters, digits and `extra`, never first.
fn plain(name: &str, extra: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && chars.all(|c| c.is_ascii_alphanumeric() || extra.contains(c))
}

fn unsafe_name(what: &str, name: &str) -> Error {
    Error::new(
        &codes::DEPLOY_UNSAFE,
        format!("{what} '{name}' is not a plain name"),
    )
}

struct Package<'a> {
    name: &'a str,
    extension: Option<&'a str>,
    restart: Vec<&'a str>,
    binaries: Vec<&'a str>,
}

fn strs(v: &Value) -> Vec<&str> {
    v.as_array()
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}

fn package(p: &Value) -> Package<'_> {
    let d = &p["metadata"]["opendap"]["deploy"];
    let binaries = p["targets"]
        .as_array()
        .map(|ts| {
            ts.iter()
                .filter(|t| strs(&t["kind"]).contains(&"bin"))
                .filter_map(|t| t["name"].as_str())
                .collect()
        })
        .unwrap_or_default();
    Package {
        name: p["name"].as_str().unwrap_or(""),
        extension: d["extension"].as_str(),
        restart: strs(&d["restart"]),
        binaries,
    }
}

fn packages(metadata: &Value) -> Vec<Package<'_>> {
    metadata["packages"]
        .as_array()
        .map(|list| list.iter().map(package).collect())
        .unwrap_or_default()
}

/// The deploy for `named` crates (or every crate of `extension` when none is named).
pub fn plan(
    metadata: &Value,
    named: &[String],
    extension: &str,
    release: bool,
) -> Result<DeployPlan, Error> {
    let all = packages(metadata);
    let find = |c: &str| all.iter().find(|p| p.name == c);
    let (ext, chosen): (String, Vec<&Package>) = if named.is_empty() {
        let chosen = all
            .iter()
            .filter(|p| p.extension == Some(extension))
            .collect();
        (extension.to_string(), chosen)
    } else {
        let mut exts: Vec<Option<&str>> = named
            .iter()
            .map(|c| find(c).and_then(|p| p.extension))
            .collect();
        exts.sort();
        exts.dedup();
        match exts.as_slice() {
            [Some(e)] => (
                e.to_string(),
                named.iter().filter_map(|c| find(c)).collect(),
            ),
            _ => {
                let list = named
                    .iter()
                    .map(|c| {
                        format!(
                            "{c}: {}",
                            find(c)
                                .and_then(|p| p.extension)
                                .unwrap_or("no deploy metadata")
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                return Err(Error::new(
                    &codes::DEPLOY_EXTENSIONS,
                    format!("the crates do not share one extension ({list})"),
                )
                .fix("opendap deploy --extension NAME"));
            }
        }
    };
    validate(&ext, &chosen)?;
    if chosen.is_empty() {
        return Err(Error::new(
            &codes::DEPLOY_NO_CRATES,
            format!("no crates given and none declares extension {ext}"),
        )
        .fix("opendap deploy <crate>"));
    }
    let mut restart: Vec<String> = Vec::new();
    for u in chosen.iter().flat_map(|p| &p.restart) {
        if !restart.iter().any(|r| r == u) {
            restart.push(u.to_string());
        }
    }
    let crates: Vec<String> = chosen.iter().map(|p| p.name.to_string()).collect();
    let binaries: Vec<String> = chosen
        .iter()
        .flat_map(|p| &p.binaries)
        .map(|b| b.to_string())
        .collect();
    if binaries.is_empty() {
        return Err(Error::new(
            &codes::DEPLOY_NO_BINARIES,
            format!("the crates {} have no binaries", crates.join(" ")),
        ));
    }
    Ok(DeployPlan {
        extension: format!("{EXTENSION_PREFIX}{ext}"),
        crates,
        binaries,
        release,
        restart,
        keep: !named.is_empty(),
    })
}

fn validate(ext: &str, chosen: &[&Package]) -> Result<(), Error> {
    const NAME: &str = "_-";
    if !plain(ext, NAME) {
        return Err(unsafe_name("extension name", ext).fix("opendap deploy --extension NAME"));
    }
    for p in chosen {
        if !plain(p.name, NAME) {
            return Err(unsafe_name("crate name", p.name));
        }
        if let Some(b) = p.binaries.iter().find(|b| !plain(b, NAME)) {
            return Err(unsafe_name("binary name", b));
        }
        if let Some(u) = p.restart.iter().find(|u| !plain(u, ":_.@-")) {
            return Err(unsafe_name("unit", u).hint("Units take letters, digits and ':_.@-' only; fix restart in the crate's Cargo.toml."));
        }
    }
    Ok(())
}

/// The cross-build of the plan's crates.
pub fn build_args(plan: &DeployPlan) -> Vec<String> {
    let mut args = vec!["build".to_string()];
    if plan.release {
        args.push("--release".into());
    }
    for c in &plan.crates {
        args.push("-p".into());
        args.push(c.clone());
    }
    args
}

/// The script the device runs, reading the extension's tar on stdin. Every name in it was checked
/// to be plain by [`plan`].
pub fn remote_script(plan: &DeployPlan) -> String {
    let keep = if plan.keep { "1" } else { "0" };
    let restart = plan.restart.join(" ");
    format!(
        "set -e
d=/var/lib/extensions/{ext}
rm -rf $d.new && mkdir -p $d.new
if [ {keep} = 1 ] && [ -d $d ]; then cp -a $d/. $d.new/; fi
tar -C $d.new -m --no-same-owner -xf -
systemd-sysext unmerge >/dev/null 2>&1 || true
rm -rf $d && mv $d.new $d
sync
systemd-sysext refresh
for u in {restart}; do systemctl restart $u; done",
        ext = plan.extension
    )
}

/// What [`run`] would do, as steps.
pub fn steps(plan: &DeployPlan, cross: &CrossPlan, target: &str) -> Vec<String> {
    let mut s = vec![
        cross.cmd.line(),
        format!(
            "install {} in /var/lib/extensions/{} on {target} and refresh systemd-sysext",
            plan.binaries.join(" "),
            plan.extension
        ),
    ];
    if !plan.restart.is_empty() {
        s.push(format!("restart {}", plan.restart.join(" ")));
    }
    s
}

fn pack(sys: &dyn System, stage: &Path, out: &Path) -> Cmd {
    let cmd = Cmd::new("tar");
    // No macOS metadata in the archive (bsdtar); the device keeps its own clock for file times.
    let cmd = match sys.os() {
        HostOs::MacOs => cmd.env("COPYFILE_DISABLE", "1").arg("--no-mac-metadata"),
        _ => cmd,
    };
    cmd.args(["--no-xattrs", "-C", &stage.display().to_string(), "-cf"])
        .arg(out.display().to_string())
        .arg("usr")
}

/// Builds, stages and installs the extension through `remote` (a command that runs its last
/// argument as a shell script on the device, with stdin attached).
pub fn run(
    sys: &dyn System,
    plan: &DeployPlan,
    cross: &CrossPlan,
    target_dir: &Path,
    remote: &[String],
) -> Result<(), Error> {
    cross::check(sys, cross)?;
    let code = sys.run(&cross.cmd.clone().quiet())?;
    if code != 0 {
        return Err(Error::new(
            &codes::BUILD_FAILED,
            format!("the cross-build exited {code}"),
        ));
    }
    let temp = sys.temp_dir()?;
    let result = stage_and_send(sys, plan, target_dir, remote, &temp);
    let _ = sys.remove_all(&temp);
    result
}

fn stage_and_send(
    sys: &dyn System,
    plan: &DeployPlan,
    target_dir: &Path,
    remote: &[String],
    temp: &Path,
) -> Result<(), Error> {
    let stage = temp.join("stage");
    let bin_dir = stage.join("usr/lib/blackbird");
    let release_dir = stage.join("usr/lib/extension-release.d");
    sys.create_dir_all(&bin_dir)?;
    sys.create_dir_all(&release_dir)?;
    let built: PathBuf = target_dir.join(TARGET).join(plan.profile());
    for b in &plan.binaries {
        sys.copy(&built.join(b), &bin_dir.join(b))?;
    }
    // ID=_any: a development extension applies to whichever Blackbird OS image the device runs.
    sys.write(
        &release_dir.join(format!("extension-release.{}", plan.extension)),
        b"ID=_any\nARCHITECTURE=arm64\n",
    )?;
    let tar = temp.join("extension.tar");
    let packed = sys.run(&pack(sys, &stage, &tar))?;
    if packed != 0 {
        return Err(Error::new(
            &codes::HOST_IO,
            format!("tar exited {packed} packing the extension"),
        ));
    }
    let (program, args) = remote
        .split_first()
        .ok_or_else(|| Error::new(&codes::INPUT_INVALID, "OPENDAP_DEVICE_SSH is empty"))?;
    let send = Cmd::new(program.clone())
        .args(args.iter().cloned())
        .arg(remote_script(plan))
        .stdin(&tar)
        .quiet();
    let code = sys.run(&send)?;
    if code != 0 {
        return Err(Error::new(
            &codes::TRANSPORT_SSH_FAILED,
            format!("installing the extension on the device exited {code}"),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
