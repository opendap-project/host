//! The command-line contract of the developer plugins (spec Appendix A), run without a device, a
//! VM or the network: --help, unknown flags, --json documents, --dry-run, errors as the envelope,
//! and dispatch through `opendap <tool>`. Every case runs in a temporary folder with its own
//! XDG folders, so no key, sysroot or cache of the person running the tests is read or written.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

struct Tmp(PathBuf);

impl Tmp {
    fn new(name: &str) -> Tmp {
        let p = std::env::temp_dir().join(format!("opendap-plugins-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Tmp(p)
    }
    fn path(&self, rel: &str) -> PathBuf {
        self.0.join(rel)
    }
    fn write(&self, rel: &str, text: &str) {
        let p = self.path(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn exe(tool: &str) -> &'static str {
    match tool {
        "opendap" => env!("CARGO_BIN_EXE_opendap"),
        "cross" => env!("CARGO_BIN_EXE_opendap-cross"),
        "deploy" => env!("CARGO_BIN_EXE_opendap-deploy"),
        "dev-key" => env!("CARGO_BIN_EXE_opendap-dev-key"),
        "sysroot" => env!("CARGO_BIN_EXE_opendap-sysroot"),
        "image" => env!("CARGO_BIN_EXE_opendap-image"),
        _ => unreachable!(),
    }
}

fn run(tmp: &Tmp, cwd: &Path, tool: &str, args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut c = Command::new(exe(tool));
    c.args(args).current_dir(cwd);
    // Tests never inherit a hook's GIT_* variables (HL-64), nor the person's opendap settings.
    for (k, _) in std::env::vars_os() {
        let k = k.to_string_lossy();
        if k.starts_with("GIT_") || k.starts_with("OPENDAP_") {
            c.env_remove(k.as_ref());
        }
    }
    c.env("XDG_DATA_HOME", tmp.path("data"))
        .env("XDG_CACHE_HOME", tmp.path("cache"))
        .env("OPENDAP_SYSROOT_DIR", tmp.path("sysroot"))
        .env("OPENDAP_AGENT", "0");
    for (k, v) in env {
        c.env(k, v);
    }
    c.output().expect("runs")
}

fn json(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
        panic!(
            "one JSON document: {}",
            String::from_utf8_lossy(&out.stdout)
        )
    })
}

fn code(out: &Output) -> Option<i32> {
    out.status.code()
}

#[test]
fn help_unknown_flags_and_schema_follow_the_contract() {
    let t = Tmp::new("contract");
    for (tool, help) in [
        ("cross", vec!["--help"]),
        ("deploy", vec!["--help"]),
        ("dev-key", vec!["get", "--help"]),
        ("sysroot", vec!["install", "--help"]),
        ("image", vec!["build", "--help"]),
    ] {
        let out = run(&t, &t.0, tool, &help, &[]);
        assert_eq!(code(&out), Some(0), "{tool} --help");
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(
            text.contains(&format!("Usage: opendap {tool}")),
            "{tool}: {text}"
        );
        assert!(
            text.contains("Examples:\n  opendap "),
            "{tool}: no examples"
        );
        let out = run(&t, &t.0, tool, &["--no-such-flag", "--json"], &[]);
        assert_eq!(code(&out), Some(2), "{tool} unknown flag");
        assert_eq!(json(&out)["error"]["code"], "input.invalid");
        let out = run(&t, &t.0, tool, &["--schema", "--json"], &[]);
        let v = json(&out);
        assert_eq!(v["schema"], "opendap.schema/v1");
        assert!(v["items"][0]["path"].as_str().unwrap().starts_with(tool));
        assert!(v["global_flags"].as_array().unwrap().len() == 5);
    }
}

#[test]
fn opendap_runs_plugins_and_asks_them_for_their_schema() {
    let t = Tmp::new("dispatch");
    let out = run(&t, &t.0, "opendap", &["--json", "dev-key", "get"], &[]);
    assert_eq!(code(&out), Some(0));
    assert_eq!(json(&out)["schema"], "opendap.dev-key/v1");
    let out = run(
        &t,
        &t.0,
        "opendap",
        &["schema", "sysroot", "install", "--json"],
        &[],
    );
    let v = json(&out);
    assert_eq!(v["command"], "opendap sysroot install");
    assert_eq!(v["output_schema"], "opendap.sysroot/v1");
    let out = run(&t, &t.0, "opendap", &["no-such-tool", "--json"], &[]);
    assert_eq!(code(&out), Some(3));
    assert_eq!(json(&out)["error"]["code"], "command.unknown");
}

#[test]
fn dev_key_create_is_planned_then_made_once() {
    let t = Tmp::new("devkey");
    let out = run(&t, &t.0, "dev-key", &["create", "--dry-run", "--json"], &[]);
    assert_eq!(code(&out), Some(0));
    assert_eq!(json(&out)["dry_run"], true);
    assert!(!t.path("data").exists(), "--dry-run wrote nothing");
    if which("ssh-keygen") {
        let v = json(&run(&t, &t.0, "dev-key", &["create", "--json"], &[]));
        assert_eq!(
            (v["exists"].as_bool(), v["changed"].as_bool()),
            (Some(true), Some(true))
        );
        let tree = PathBuf::from(v["tree"].as_str().unwrap());
        assert!(tree.join("root/.ssh/authorized_keys").is_file());
        let again = json(&run(&t, &t.0, "dev-key", &["create", "--json"], &[]));
        assert_eq!(again["changed"], false);
    }
}

fn which(program: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(program).is_file()))
}

#[test]
fn sysroot_installs_from_an_archive_and_checks_its_sum() {
    let t = Tmp::new("sysroot");
    let out = run(&t, &t.0, "sysroot", &["get", "--json"], &[]);
    assert_eq!(json(&out)["installed"], false);
    let out = run(&t, &t.0, "sysroot", &["install", "--json"], &[]);
    assert_eq!(code(&out), Some(11));
    assert_eq!(json(&out)["error"]["code"], "sysroot.release_unavailable");
    let out = run(
        &t,
        &t.0,
        "sysroot",
        &["install", "--from", "http://x/s.tar", "--json"],
        &[],
    );
    assert_eq!(code(&out), Some(2));
    t.write("root/usr/lib/aarch64-linux-gnu/libc.so", "x");
    let st = Command::new("tar")
        .args(["-cf", "s.tar", "-C", "root", "."])
        .current_dir(&t.0)
        .status()
        .unwrap();
    assert!(st.success());
    let archive = t.path("s.tar").display().to_string();
    let out = run(
        &t,
        &t.0,
        "sysroot",
        &["install", "--from", &archive, "--dry-run", "--json"],
        &[],
    );
    assert_eq!(code(&out), Some(0));
    assert!(!t.path("sysroot").exists(), "--dry-run unpacked nothing");
    let zeros = "0".repeat(64);
    let out = run(
        &t,
        &t.0,
        "sysroot",
        &["install", "--from", &archive, "--sha256", &zeros, "--json"],
        &[],
    );
    assert_eq!(code(&out), Some(1));
    assert_eq!(json(&out)["error"]["code"], "sysroot.checksum");
    let v = json(&run(
        &t,
        &t.0,
        "sysroot",
        &["install", "--from", &archive, "--json"],
        &[],
    ));
    assert_eq!(
        (v["installed"].as_bool(), v["changed"].as_bool()),
        (Some(true), Some(true))
    );
    let sum = v["sha256"].as_str().unwrap().to_string();
    let v = json(&run(
        &t,
        &t.0,
        "sysroot",
        &["install", "--from", &archive, "--sha256", &sum, "--json"],
        &[],
    ));
    assert_eq!(v["installed"], true);
    assert_eq!(
        json(&run(&t, &t.0, "sysroot", &["get", "--json"], &[]))["installed"],
        true
    );
}

#[test]
fn cross_dry_run_names_the_cargo_command_or_what_is_missing() {
    let t = Tmp::new("cross");
    let out = run(
        &t,
        &t.0,
        "cross",
        &["--dry-run", "--json", "build", "-p", "x"],
        &[],
    );
    assert_eq!(code(&out), Some(10));
    let v = json(&out);
    assert_eq!(v["error"]["code"], "sysroot.missing");
    assert_eq!(
        v["error"]["details"]["argv"],
        "cargo zigbuild --target aarch64-unknown-linux-gnu.2.41 -p x"
    );
    std::fs::create_dir_all(t.path("sysroot/usr/lib/aarch64-linux-gnu")).unwrap();
    let out = run(
        &t,
        &t.0,
        "cross",
        &["--dry-run", "--json", "clippy", "--", "-D", "warnings"],
        &[],
    );
    if which("cargo-zigbuild") {
        let v = json(&out);
        assert_eq!(v["schema"], "opendap.cross-command/v1");
        assert_eq!(
            v["argv"],
            "cargo clippy --target aarch64-unknown-linux-gnu -- -D warnings"
        );
        assert_eq!(v["ready"], true);
    } else {
        assert_eq!(json(&out)["error"]["code"], "host.tool_missing");
    }
    let out = run(&t, &t.0, "cross", &["--json"], &[]);
    assert_eq!(code(&out), Some(2));
}

/// A Cargo workspace of three crates: two extensions and one crate without deploy metadata.
fn workspace(t: &Tmp) -> PathBuf {
    t.write(
        "pk/Cargo.toml",
        "[workspace]\nmembers = [\"a\", \"b\", \"c\"]\nresolver = \"3\"\n",
    );
    for (dir, name, deploy) in [
        (
            "a",
            "p-a",
            "[package.metadata.opendap.deploy]\nextension = \"system\"\nrestart = [\"p-a.service\"]\n",
        ),
        (
            "b",
            "p-b",
            "[package.metadata.opendap.deploy]\nextension = \"board\"\nrestart = [\"p-b.service\"]\n",
        ),
        ("c", "p-c", ""),
    ] {
        t.write(&format!("pk/{dir}/src/main.rs"), "fn main() {}\n");
        t.write(
            &format!("pk/{dir}/Cargo.toml"),
            &format!(
                "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n{deploy}"
            ),
        );
    }
    t.path("pk")
}

#[test]
fn deploy_plans_per_package_and_refuses_unsafe_names() {
    let t = Tmp::new("deploy");
    let out = run(&t, &t.0, "deploy", &["--dry-run", "--json"], &[]);
    assert_eq!(code(&out), Some(2));
    assert_eq!(json(&out)["error"]["code"], "cargo.not_found");
    let ws = workspace(&t);
    let v = json(&run(&t, &ws, "deploy", &["--dry-run", "--json"], &[]));
    assert_eq!(v["schema"], "opendap.deploy/v1");
    assert_eq!(v["extension"], "opendap-dev-system");
    assert_eq!(v["crates"], serde_json::json!(["p-a"]));
    assert_eq!(v["restart"], serde_json::json!(["p-a.service"]));
    assert_eq!(
        (v["target"].as_str(), v["done"].as_bool()),
        (Some("vm:default"), Some(false))
    );
    let v = json(&run(
        &t,
        &ws,
        "deploy",
        &["--dry-run", "--json", "--extension", "board"],
        &[],
    ));
    assert_eq!(v["crates"], serde_json::json!(["p-b"]));
    let v = json(&run(
        &t,
        &ws,
        "deploy",
        &["--dry-run", "--json", "p-b"],
        &[],
    ));
    assert_eq!(v["extension"], "opendap-dev-board");
    let v = json(&run(
        &t,
        &ws,
        "deploy",
        &["--dry-run", "--json", "--debug", "p-a"],
        &[("OPENDAP_DEVICE_SSH", "ssh root@t1")],
    ));
    assert_eq!(
        (v["profile"].as_str(), v["target"].as_str()),
        (Some("debug"), Some("ssh root@t1"))
    );
    let out = run(
        &t,
        &ws,
        "deploy",
        &["--dry-run", "--json", "p-a", "p-b"],
        &[],
    );
    assert_eq!(code(&out), Some(2));
    assert_eq!(json(&out)["error"]["code"], "deploy.extensions");
    let out = run(
        &t,
        &ws,
        "deploy",
        &["--dry-run", "--json", "-t", "usb:123"],
        &[],
    );
    assert_eq!(code(&out), Some(11));
    t.write(
        "pk/c/Cargo.toml",
        "[package]\nname = \"p-c\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[package.metadata.opendap.deploy]\nextension = \"system\"\nrestart = [\"a.service; reboot\"]\n",
    );
    let out = run(&t, &ws, "deploy", &["--dry-run", "--json"], &[]);
    assert_eq!(code(&out), Some(2));
    assert_eq!(json(&out)["error"]["code"], "deploy.unsafe");
    assert!(!ws.join("target").exists(), "--dry-run built nothing");
}

#[test]
fn image_build_plans_a_derivative_through_the_cli_with_a_stand_in_lima() {
    use std::os::unix::fs::PermissionsExt;
    let t = Tmp::new("image");
    t.write("rom/mkosi.conf", "[Include]\nInclude=blackbird/os/image\n");
    t.write(
        "rom/blackbird/os/image/profiles.toml",
        "schema = \"opendap.image-profiles/v1\"\n[profile.oci]\nfonts = \"ui/export/fonts\"\n",
    );
    t.write("rom/blackbird/ui/export/fonts/A.otf", "OTTO....");
    // Lima that knows no VM: the plan creates one; nothing else runs under --dry-run.
    t.write("bin/limactl", "#!/bin/sh\nexit 0\n");
    std::fs::set_permissions(
        t.path("bin/limactl"),
        std::fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    let path = format!(
        "{}:{}",
        t.path("bin").display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let env = [("PATH", path.as_str())];
    let out = run(
        &t,
        &t.path("rom"),
        "image",
        &["build", "oci", "--dry-run", "--json"],
        &env,
    );
    assert_eq!(
        code(&out),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v = json(&out);
    assert_eq!(v["schema"], "opendap.image-build/v1");
    assert_eq!(v["vm"], "opendap-build");
    assert_eq!(v["vm_started"], true);
    let plan: Vec<&str> = v["plan"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap())
        .collect();
    assert!(plan[0].starts_with("limactl create"), "{plan:?}");
    assert!(
        plan.iter()
            .any(|l| l.contains("sudo mkosi -C") && l.contains("--profile=oci"))
    );
    let out = run(
        &t,
        &t.path("rom"),
        "image",
        &["build", "floppy", "--json"],
        &env,
    );
    assert_eq!(code(&out), Some(2));
    assert_eq!(json(&out)["error"]["code"], "image.profile_unknown");
}
