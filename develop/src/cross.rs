//! Cross-building a Cargo workspace for Blackbird OS on aarch64, against the image's own glibc and
//! libraries (the sysroot, [`crate::sysroot`]).
//!
//! Subcommands that link (`build`, `test`, `run`, `rustc`) link with zig (cargo-zigbuild) against
//! the image's glibc version; the others (`check`, `clippy`, `doc`…) need no linker and run as
//! plain cargo for the same target and sysroot. Tests for aarch64 do not run on the host:
//! `test --no-run` builds them, and they run on a device or the virtual T1.

use std::path::{Path, PathBuf};

use opendap_host_model::Error;
use opendap_host_model::error as codes;
use serde::Serialize;

use crate::{Cmd, Env, System};

pub const SCHEMA: &str = "opendap.cross-command/v1";
/// The Rust target of Blackbird OS devices.
pub const TARGET: &str = "aarch64-unknown-linux-gnu";
/// The image's glibc: Debian trixie's libc6 is 2.41. `OPENDAP_GLIBC` overrides it.
pub const DEFAULT_GLIBC: &str = "2.41";

/// The cargo command of one cross-build, with the sysroot it links against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossPlan {
    pub cmd: Cmd,
    pub sysroot: PathBuf,
    /// The sysroot's library folder: present once the sysroot is installed.
    pub lib: PathBuf,
}

/// `opendap.cross-command/v1`: the cargo command, the sysroot and whether both are there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CrossDoc {
    pub argv: String,
    pub sysroot: String,
    pub ready: bool,
}

/// The glibc version to link against.
pub fn glibc(env: Env) -> String {
    env("OPENDAP_GLIBC")
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| DEFAULT_GLIBC.to_string())
}

/// The command for `cargo <args…>` cross-built against `sysroot`; `rustflags` is the caller's
/// `RUSTFLAGS`, kept after the sysroot's library folder.
pub fn plan(
    args: &[String],
    sysroot: &Path,
    glibc: &str,
    rustflags: Option<&str>,
) -> Result<CrossPlan, Error> {
    let (sub, rest) = args.split_first().ok_or_else(|| {
        Error::new(&codes::INPUT_MISSING, "no cargo subcommand given")
            .fix("opendap cross build --release")
    })?;
    let zig_target = format!("{TARGET}.{glibc}");
    let cmd = match sub.as_str() {
        // cargo-zigbuild builds as `cargo zigbuild`; test, run and rustc are its own subcommands.
        "build" => Cmd::new("cargo").args(["zigbuild", "--target", &zig_target]),
        "test" | "run" | "rustc" => {
            Cmd::new("cargo-zigbuild").args([sub.as_str(), "--target", &zig_target])
        }
        _ => Cmd::new("cargo").args([sub.as_str(), "--target", TARGET]),
    };
    let lib = sysroot.join("usr/lib/aarch64-linux-gnu");
    let root = sysroot.display().to_string();
    let flags = format!("-L native={} {}", lib.display(), rustflags.unwrap_or(""));
    let cmd = cmd
        .args(rest.iter().cloned())
        .env("PKG_CONFIG_ALLOW_CROSS", "1")
        .env("PKG_CONFIG_SYSROOT_DIR", &root)
        .env(
            "PKG_CONFIG_LIBDIR",
            format!("{}/pkgconfig:{root}/usr/share/pkgconfig", lib.display()),
        )
        .env("PKG_CONFIG_PATH", "")
        // The sysroot's libraries; glibc itself comes from zig's stubs for that version.
        .env(
            "CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUSTFLAGS",
            flags.trim_end(),
        );
    Ok(CrossPlan {
        cmd,
        sysroot: sysroot.to_path_buf(),
        lib,
    })
}

/// Whether the sysroot and cargo-zigbuild are there.
pub fn ready(sys: &dyn System, plan: &CrossPlan) -> bool {
    sys.is_dir(&plan.lib) && sys.which("cargo-zigbuild").is_some()
}

pub fn doc(sys: &dyn System, plan: &CrossPlan) -> CrossDoc {
    CrossDoc {
        argv: plan.cmd.line(),
        sysroot: plan.sysroot.display().to_string(),
        ready: ready(sys, plan),
    }
}

/// Fails with what is missing before a build starts.
pub fn check(sys: &dyn System, plan: &CrossPlan) -> Result<(), Error> {
    if !sys.is_dir(&plan.lib) {
        return Err(Error::new(
            &codes::SYSROOT_MISSING,
            format!("no sysroot at {}", plan.sysroot.display()),
        )
        .hint("Cross-builds link against the Blackbird OS sysroot; install it first.")
        .fix("opendap sysroot install --from PATH|URL"));
    }
    if sys.which("cargo-zigbuild").is_none() {
        return Err(Error::new(
            &codes::HOST_TOOL_MISSING,
            "`cargo-zigbuild` is not on PATH (it links cross-builds with zig)",
        )
        .hint("Install zig and cargo-zigbuild.")
        .fix("cargo install --locked cargo-zigbuild"));
    }
    Ok(())
}

/// Runs the build with the terminal's output; returns cargo's exit code.
pub fn run(sys: &dyn System, plan: &CrossPlan) -> Result<i32, Error> {
    check(sys, plan)?;
    sys.run(&plan.cmd)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::HostOs;
    use crate::fake::{Fake, env_of};

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn linking_subcommands_go_through_zig_and_the_rest_through_cargo() {
        let s = Path::new("/s");
        let p = plan(&args(&["build", "-p", "x"]), s, "2.41", None).unwrap();
        assert_eq!(
            p.cmd.line(),
            "cargo zigbuild --target aarch64-unknown-linux-gnu.2.41 -p x"
        );
        let p = plan(&args(&["test", "--no-run"]), s, "2.41", None).unwrap();
        assert_eq!(
            p.cmd.line(),
            "cargo-zigbuild test --target aarch64-unknown-linux-gnu.2.41 --no-run"
        );
        let p = plan(
            &args(&["clippy", "--", "-D", "warnings"]),
            s,
            "2.41",
            Some("-C x"),
        )
        .unwrap();
        assert_eq!(
            p.cmd.line(),
            "cargo clippy --target aarch64-unknown-linux-gnu -- -D warnings"
        );
        let flags = &p
            .cmd
            .env
            .iter()
            .find(|(k, _)| k.ends_with("RUSTFLAGS"))
            .unwrap()
            .1;
        assert_eq!(flags, "-L native=/s/usr/lib/aarch64-linux-gnu -C x");
    }

    #[test]
    fn no_subcommand_is_a_usage_error() {
        let e = plan(&[], Path::new("/s"), "2.41", None).unwrap_err();
        assert_eq!(e.code.code, "input.missing");
        assert_eq!(e.exit_code(), 2);
    }

    #[test]
    fn glibc_defaults_to_the_images() {
        assert_eq!(glibc(&env_of(&[])), "2.41");
        assert_eq!(glibc(&env_of(&[("OPENDAP_GLIBC", "2.42")])), "2.42");
    }

    #[test]
    fn missing_sysroot_and_zig_are_reported_before_building() {
        let p = plan(&args(&["build"]), Path::new("/s"), "2.41", None).unwrap();
        let sys = Fake::new(HostOs::Linux, &[]);
        assert!(!doc(&sys, &p).ready);
        assert_eq!(run(&sys, &p).unwrap_err().code.code, "sysroot.missing");
        sys.dir("/s/usr/lib/aarch64-linux-gnu");
        assert_eq!(run(&sys, &p).unwrap_err().code.code, "host.tool_missing");
        assert!(sys.ran.borrow().is_empty());
        let sys = Fake::new(HostOs::Linux, &["cargo-zigbuild"]);
        sys.dir("/s/usr/lib/aarch64-linux-gnu");
        assert!(doc(&sys, &p).ready);
        assert_eq!(run(&sys, &p).unwrap(), 0);
        assert_eq!(sys.lines().len(), 1);
    }
}
