//! `opendap image build`: builds a Blackbird OS image definition, or a derivative that includes it, with
//! mkosi in a Debian build VM (Lima), for developers (graduated from the maintainers' image
//! tool). It takes nothing from the maintainers' tools: each profile's inputs (the board support package,
//! the development key, the fonts) come from the table the blackbird checkout publishes beside its
//! profiles, `os/image/profiles.toml` (`opendap.image-profiles/v1`), and the VM's definition ships with
//! the CLI (`image/build-vm.yaml`).
//!
//! The VM is `OPENDAP_BUILD_VM`, default `opendap-build`. It is created on first use with the folders the
//! build needs mounted at their own paths, and a folder it lacks is added (stopping it for that only when
//! it was running). A VM this run started is stopped again after the build unless `--keep-vm`, so it
//! holds no CPUs or memory between builds.

pub mod lima;
#[cfg(test)]
mod tests;

use std::path::{Component, Path, PathBuf};

use opendap_host_model::Error;
use opendap_host_model::error as codes;
use serde::Serialize;

use crate::devkey::KeyPaths;
use crate::{Cmd, Env, System};
use lima::{Mount, State};

pub const SCHEMA: &str = "opendap.image-build/v1";
pub const TABLE_SCHEMA: &str = "opendap.image-profiles/v1";
pub const DEFAULT_VM: &str = "opendap-build";
pub const DEFAULT_PROFILE: &str = "disk";
const FONTS_TARGET: &str = "/usr/share/fonts/blackbird";

/// What to build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub profile: String,
    /// The image definition's folder (absolute): blackbird's `os/image` or a derivative's.
    pub project: PathBuf,
    /// The blackbird checkout; found from the definition's `Include=` when not given.
    pub blackbird: Option<PathBuf>,
    /// Another board's support package instead of the profile's own (never with the development key).
    pub bsp: Option<PathBuf>,
    pub keep_vm: bool,
}

/// The inputs a build passes to mkosi, as paths on the host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Default)]
pub struct Inputs {
    pub bsp: Option<String>,
    pub dev_key: Option<String>,
    pub fonts: Option<String>,
}

/// `opendap.image-build/v1`: what was (or would be) built, where, and how.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BuildDoc {
    pub profile: String,
    pub project: String,
    pub blackbird: String,
    pub vm: String,
    pub inputs: Inputs,
    /// The mkosi command run in the VM.
    pub command: String,
    /// Where mkosi writes the outputs (the definition's `OutputDirectory=`).
    pub output_dir: String,
    /// Whether this run started the VM (and so stopped it again, unless --keep-vm).
    pub vm_started: bool,
}

/// A build worked out from the request: the mkosi command and the mounts it needs.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Resolved {
    doc: BuildDoc,
    mkosi: Cmd,
    mounts: Vec<Mount>,
}

/// `path` without `.` and `..` components, without touching the file system.
fn normal(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// The values of `key` in `section` of an mkosi config file (lists split on commas and spaces).
fn conf_values(text: &str, section: &str, key: &str) -> Vec<String> {
    let mut current = String::new();
    let mut out = Vec::new();
    for line in text.lines().map(str::trim) {
        if let Some(s) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            current = s.to_string();
        } else if current == section
            && let Some((k, v)) = line.split_once('=')
            && k.trim() == key
        {
            out.extend(
                v.split([',', ' '])
                    .filter(|w| !w.is_empty())
                    .map(String::from),
            );
        }
    }
    out
}

fn read_text(sys: &dyn System, path: &Path) -> Result<String, Error> {
    Ok(String::from_utf8_lossy(&sys.read(path)?).into_owned())
}

/// The blackbird checkout: --blackbird, the checkout whose `os/image` the definition includes, or the
/// checkout the definition is (`<blackbird>/os/image`).
fn blackbird(sys: &dyn System, req: &Request, conf: &str) -> Result<PathBuf, Error> {
    if let Some(b) = &req.blackbird {
        return Ok(normal(&req.project.join(b)));
    }
    let included = conf_values(conf, "Include", "Include")
        .into_iter()
        .map(|i| normal(&req.project.join(i)))
        .find(|p| p.ends_with("os/image"));
    let own = req
        .project
        .ends_with("os/image")
        .then(|| req.project.clone());
    match included.or(own) {
        Some(image) if sys.is_dir(&image) => {
            Ok(image.parent().and_then(Path::parent).unwrap().to_path_buf())
        }
        _ => Err(Error::new(
            &codes::IMAGE_BLACKBIRD_NOT_FOUND,
            format!(
                "{} includes no blackbird os/image",
                req.project.join("mkosi.conf").display()
            ),
        )
        .fix("opendap image build --blackbird DIR")),
    }
}

/// The profile's row of the blackbird checkout's table: (bsp, dev_key, fonts), folders of the checkout.
fn row(
    sys: &dyn System,
    bb: &Path,
    profile: &str,
) -> Result<(Option<String>, bool, Option<String>), Error> {
    let file = bb.join("os/image/profiles.toml");
    if !sys.is_file(&file) {
        return Err(Error::new(
            &codes::IMAGE_PROFILES_MISSING,
            format!("no {}", file.display()),
        )
        .fix(format!("git -C {} pull", bb.display())));
    }
    let table: toml::Table = read_text(sys, &file)?
        .parse()
        .map_err(|e| Error::new(&codes::HOST_IO, format!("{}: {e}", file.display())))?;
    let profiles = table.get("profile").and_then(toml::Value::as_table);
    let Some(r) = profiles
        .and_then(|p| p.get(profile))
        .and_then(toml::Value::as_table)
    else {
        let names: Vec<&str> = profiles
            .map(|p| p.keys().map(String::as_str).collect())
            .unwrap_or_default();
        return Err(Error::new(
            &codes::IMAGE_PROFILE_UNKNOWN,
            format!(
                "no profile {profile} in {} (profiles: {})",
                file.display(),
                names.join(", ")
            ),
        )
        .fix(format!(
            "opendap image build {}",
            names.first().unwrap_or(&DEFAULT_PROFILE)
        )));
    };
    let s = |k: &str| r.get(k).and_then(toml::Value::as_str).map(String::from);
    let key = r
        .get("dev_key")
        .and_then(toml::Value::as_bool)
        .unwrap_or(false);
    Ok((s("bsp"), key, s("fonts")))
}

/// Every `.otf` of the fonts folder is a font, not a Git LFS pointer.
fn check_fonts(sys: &dyn System, fonts: &Path, bb: &Path) -> Result<(), Error> {
    for f in sys
        .list(fonts)
        .into_iter()
        .filter(|f| f.extension().is_some_and(|e| e == "otf"))
    {
        if !sys.read(&f)?.starts_with(b"OTTO") {
            return Err(Error::new(
                &codes::IMAGE_FONTS_MISSING,
                format!("{} is not a font", f.display()),
            )
            .fix(format!("git -C {} lfs pull", bb.display())));
        }
    }
    Ok(())
}

/// The inputs and their mkosi options, as the table says: the development key only with the profile's own
/// board support package (it opens root SSH, for the virtual board only).
fn inputs(
    sys: &dyn System,
    env: Env,
    req: &Request,
    bb: &Path,
) -> Result<(Inputs, Vec<String>), Error> {
    let (bsp, key, fonts) = row(sys, bb, &req.profile)?;
    let own = bsp.map(|b| bb.join(b));
    let chosen = req
        .bsp
        .as_ref()
        .map(|b| normal(&req.project.join(b)))
        .or(own.clone());
    let (mut got, mut args) = (Inputs::default(), Vec::new());
    if key && chosen.is_some() && chosen == own {
        let paths = KeyPaths::from_env(env);
        if !sys.is_file(&paths.authorized_keys()) {
            return Err(Error::new(
                &codes::DEV_KEY_MISSING,
                format!("no {}", paths.authorized_keys().display()),
            )
            .fix("opendap dev-key create"));
        }
        args.push(format!("--extra-tree={}", paths.tree.display()));
        got.dev_key = Some(paths.tree.display().to_string());
    }
    if let Some(b) = chosen {
        if !sys.is_file(&b.join("mkosi.conf")) {
            return Err(Error::new(
                &codes::IMAGE_BSP_INVALID,
                format!("{} has no mkosi.conf", b.display()),
            )
            .fix(format!("ls {}", b.display())));
        }
        args.push(format!("--include={}", b.display()));
        got.bsp = Some(b.display().to_string());
    }
    if let Some(f) = fonts.map(|f| bb.join(f)) {
        check_fonts(sys, &f, bb)?;
        args.push(format!("--extra-tree={}:{FONTS_TARGET}", f.display()));
        got.fonts = Some(f.display().to_string());
    }
    Ok((got, args))
}

fn vm_name(env: Env) -> String {
    env("OPENDAP_BUILD_VM")
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| DEFAULT_VM.into())
}

fn resolve(sys: &dyn System, env: Env, req: &Request) -> Result<Resolved, Error> {
    let conf_file = req.project.join("mkosi.conf");
    if !sys.is_file(&conf_file) {
        return Err(Error::new(
            &codes::IMAGE_PROJECT_INVALID,
            format!("no {}", conf_file.display()),
        )
        .fix("opendap image build --dir DIR"));
    }
    let conf = read_text(sys, &conf_file)?;
    let bb = blackbird(sys, req, &conf)?;
    let (inputs, args) = inputs(sys, env, req, &bb)?;
    let mkosi = Cmd::new("sudo")
        .args(["mkosi", "-C"])
        .arg(req.project.display().to_string())
        .arg(format!("--profile={}", req.profile))
        .args(args)
        .args(["-f", "build"]);
    let mut mounts = vec![
        Mount {
            path: req.project.clone(),
            writable: true,
        },
        Mount {
            path: bb.clone(),
            writable: true,
        },
    ];
    for p in [&inputs.bsp, &inputs.dev_key].into_iter().flatten() {
        mounts.push(Mount {
            path: PathBuf::from(p),
            writable: false,
        });
    }
    let out = conf_values(&conf, "Output", "OutputDirectory")
        .pop()
        .unwrap_or_else(|| "mkosi.output".into());
    let doc = BuildDoc {
        profile: req.profile.clone(),
        project: req.project.display().to_string(),
        blackbird: bb.display().to_string(),
        vm: vm_name(env),
        inputs,
        command: mkosi.line(),
        output_dir: normal(&req.project.join(out)).display().to_string(),
        vm_started: false,
    };
    Ok(Resolved { doc, mkosi, mounts })
}

fn state(sys: &dyn System, env: Env, name: &str) -> Result<State, Error> {
    if sys.which("limactl").is_none() {
        return Err(Error::new(
            &codes::HOST_TOOL_MISSING,
            "limactl not found: the image build VM runs on Lima",
        )
        .fix("opendap doctor"));
    }
    let home = env("HOME").map(PathBuf::from).unwrap_or_default();
    Ok(lima::parse(
        sys.capture(&lima::list(name)).as_deref(),
        &home,
    ))
}

/// The VM steps before the build, and whether they start a VM that was not running.
fn vm_steps(r: &Resolved, st: &State, file: &Path) -> (Vec<Cmd>, bool) {
    let name = &r.doc.vm;
    match st {
        State::Absent => (vec![lima::create(name, file), lima::start(name)], true),
        State::Stopped(have) => {
            let add = lima::missing(&r.mounts, have);
            let mut v: Vec<Cmd> = (!add.is_empty())
                .then(|| lima::edit(name, &add))
                .into_iter()
                .collect();
            v.push(lima::start(name));
            (v, true)
        }
        State::Running(have) => {
            let add = lima::missing(&r.mounts, have);
            if add.is_empty() {
                (vec![], false)
            } else {
                (
                    vec![lima::stop(name), lima::edit(name, &add), lima::start(name)],
                    false,
                )
            }
        }
    }
}

/// What a build would do, as shell lines; checks the definition and its inputs, changes nothing.
pub fn plan(sys: &dyn System, env: Env, req: &Request) -> Result<(BuildDoc, Vec<String>), Error> {
    let r = resolve(sys, env, req)?;
    let st = state(sys, env, &r.doc.vm)?;
    let file = PathBuf::from("<temporary>/build-vm.yaml");
    let (steps, started) = vm_steps(&r, &st, &file);
    let mut lines: Vec<String> = steps.iter().map(Cmd::line).collect();
    lines.push(lima::shell(&r.doc.vm, &req.project, &r.mkosi).line());
    if started && !req.keep_vm {
        lines.push(lima::stop(&r.doc.vm).line());
    }
    Ok((
        BuildDoc {
            vm_started: started,
            ..r.doc
        },
        lines,
    ))
}

fn run(
    sys: &dyn System,
    cmd: &Cmd,
    code: &'static codes::ErrorCode,
    what: &str,
) -> Result<(), Error> {
    match sys.run(cmd)? {
        0 => Ok(()),
        n => Err(Error::new(
            code,
            format!("{what} failed (exit {n}): {}", cmd.line()),
        )),
    }
}

/// Builds the image; mkosi's and Lima's messages go to stderr.
pub fn build(sys: &dyn System, env: Env, req: &Request) -> Result<BuildDoc, Error> {
    let r = resolve(sys, env, req)?;
    let st = state(sys, env, &r.doc.vm)?;
    let tmp = sys.temp_dir()?;
    let file = tmp.join("build-vm.yaml");
    if st == State::Absent {
        sys.write(&file, lima::definition(&r.mounts).as_bytes())?;
    }
    let (steps, started) = vm_steps(&r, &st, &file);
    let prepared = steps
        .iter()
        .try_for_each(|c| run(sys, c, &codes::IMAGE_VM_FAILED, "limactl"));
    let _ = sys.remove_all(&tmp);
    prepared?;
    let built = run(
        sys,
        &lima::shell(&r.doc.vm, &req.project, &r.mkosi),
        &codes::IMAGE_BUILD_FAILED,
        "mkosi",
    );
    if started && !req.keep_vm {
        run(
            sys,
            &lima::stop(&r.doc.vm),
            &codes::IMAGE_VM_FAILED,
            "limactl",
        )?;
    }
    built.map(|()| BuildDoc {
        vm_started: started,
        ..r.doc
    })
}
