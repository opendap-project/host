use std::path::Path;

use serde_json::json;

use super::*;
use crate::HostOs;
use crate::fake::Fake;

fn pkg(name: &str, deploy: Value, bins: &[&str]) -> Value {
    let targets: Vec<Value> = bins
        .iter()
        .map(|b| json!({"name": b, "kind": ["bin"]}))
        .collect();
    json!({"name": name, "metadata": {"opendap": {"deploy": deploy}}, "targets": targets})
}

fn workspace() -> Value {
    json!({"packages": [
        pkg("p-a", json!({"extension": "system", "restart": ["p-a.service"]}), &["a"]),
        pkg("p-b", json!({"extension": "board", "restart": ["p-b.service"]}), &["b"]),
        pkg("p-d", json!({"extension": "system", "restart": ["p-a.service", "d.service"]}), &["d"]),
        json!({"name": "p-c", "metadata": null, "targets": [{"name": "p_c", "kind": ["lib"]}]}),
    ], "target_directory": "/w/target"})
}

fn names(n: &[&str]) -> Vec<String> {
    n.iter().map(|s| s.to_string()).collect()
}

#[test]
fn the_default_is_every_crate_of_the_extension() {
    let p = plan(&workspace(), &[], "system", true).unwrap();
    assert_eq!(p.extension, "opendap-dev-system");
    assert_eq!(p.crates, ["p-a", "p-d"]);
    assert_eq!(p.binaries, ["a", "d"]);
    assert_eq!(
        p.restart,
        ["p-a.service", "d.service"],
        "units once, in order"
    );
    assert!(!p.keep);
    let b = plan(&workspace(), &[], "board", false).unwrap();
    assert_eq!(
        (b.extension.as_str(), b.profile()),
        ("opendap-dev-board", "debug")
    );
}

#[test]
fn named_crates_take_their_extension_and_keep_the_others() {
    let p = plan(&workspace(), &names(&["p-b"]), "system", true).unwrap();
    assert_eq!(p.extension, "opendap-dev-board");
    assert!(p.keep);
    let e = plan(&workspace(), &names(&["p-a", "p-b"]), "system", true).unwrap_err();
    assert_eq!((e.code.code, e.exit_code()), ("deploy.extensions", 2));
    let e = plan(&workspace(), &names(&["p-c"]), "system", true).unwrap_err();
    assert!(
        e.message.contains("p-c: no deploy metadata"),
        "{}",
        e.message
    );
}

#[test]
fn empty_and_binaryless_deploys_are_refused() {
    let e = plan(&workspace(), &[], "nothing", true).unwrap_err();
    assert_eq!(e.code.code, "deploy.no_crates");
    let ws = json!({"packages": [pkg("l", json!({"extension": "system"}), &[])]});
    assert_eq!(
        plan(&ws, &[], "system", true).unwrap_err().code.code,
        "deploy.no_binaries"
    );
}

#[test]
fn names_that_reach_the_device_shell_must_be_plain() {
    for deploy in [
        json!({"extension": "x;touch pwned"}),
        json!({"extension": "system", "restart": ["a.service; reboot"]}),
    ] {
        let ws = json!({"packages": [pkg("p", deploy, &["p"])]});
        let e = plan(&ws, &names(&["p"]), "system", true).unwrap_err();
        assert_eq!((e.code.code, e.exit_code()), ("deploy.unsafe", 2));
    }
    let e = plan(&workspace(), &[], "a b", true).unwrap_err();
    assert_eq!(e.code.code, "deploy.unsafe");
    assert!(plain("systemd-udevd@x.service", ":_.@-"));
    assert!(!plain("-x", "_-"));
}

#[test]
fn the_build_and_the_remote_script() {
    let p = plan(&workspace(), &names(&["p-a"]), "system", true).unwrap();
    assert_eq!(build_args(&p), ["build", "--release", "-p", "p-a"]);
    let s = remote_script(&p);
    assert!(s.contains("d=/var/lib/extensions/opendap-dev-system\n"));
    assert!(s.contains("if [ 1 = 1 ]"), "named crates keep the others");
    assert!(s.ends_with("for u in p-a.service; do systemctl restart $u; done"));
}

#[test]
fn metadata_needs_a_cargo_workspace() {
    let mut sys = Fake::new(HostOs::Linux, &[]);
    let e = metadata(&sys, Path::new("/w")).unwrap_err();
    assert_eq!((e.code.code, e.exit_code()), ("cargo.not_found", 2));
    sys.file("/w/Cargo.toml", "");
    assert_eq!(
        metadata(&sys, Path::new("/w")).unwrap_err().code.code,
        "cargo.metadata"
    );
    sys.outputs.insert("cargo".into(), workspace().to_string());
    assert_eq!(
        metadata(&sys, Path::new("/w")).unwrap()["target_directory"],
        "/w/target"
    );
}

#[test]
fn run_builds_stages_and_sends_the_extension() {
    let sys = Fake::new(HostOs::MacOs, &["cargo-zigbuild"]);
    sys.dir("/s/usr/lib/aarch64-linux-gnu");
    sys.file("/w/target/aarch64-unknown-linux-gnu/release/a", "A");
    sys.file("/w/target/aarch64-unknown-linux-gnu/release/d", "D");
    let p = plan(&workspace(), &[], "system", true).unwrap();
    let c = cross::plan(&build_args(&p), Path::new("/s"), "2.41", None).unwrap();
    let remote = names(&["opendap emulator", "ssh", "--"]);
    run(&sys, &p, &c, Path::new("/w/target"), &remote).unwrap();
    let ran = sys.ran.borrow();
    assert_eq!(ran.len(), 3);
    assert!(ran[0].quiet_stdout, "cargo's output stays off stdout");
    assert_eq!(
        ran[1].env,
        [("COPYFILE_DISABLE".to_string(), "1".to_string())]
    );
    assert_eq!(ran[2].program, "opendap emulator");
    assert_eq!(
        ran[2].stdin.as_deref(),
        Some(Path::new("/tmp/opendap-test/extension.tar"))
    );
    assert_eq!(ran[2].args.last().unwrap(), &remote_script(&p));
    drop(ran);
    assert!(sys.files.borrow().is_empty() || !sys.is_dir(Path::new("/tmp/opendap-test")));
}

#[test]
fn a_failed_build_or_send_says_which() {
    let mut sys = Fake::new(HostOs::Linux, &["cargo-zigbuild"]);
    sys.dir("/s/usr/lib/aarch64-linux-gnu");
    let p = plan(&workspace(), &names(&["p-b"]), "system", false).unwrap();
    let c = cross::plan(&build_args(&p), Path::new("/s"), "2.41", None).unwrap();
    sys.exits.insert("cargo".into(), 101);
    let e = run(
        &sys,
        &p,
        &c,
        Path::new("/w/target"),
        &names(&["ssh", "dev"]),
    )
    .unwrap_err();
    assert_eq!(e.code.code, "build.failed");
    sys.exits.clear();
    sys.exits.insert("ssh".into(), 255);
    sys.file("/w/target/aarch64-unknown-linux-gnu/debug/b", "B");
    let e = run(
        &sys,
        &p,
        &c,
        Path::new("/w/target"),
        &names(&["ssh", "dev"]),
    )
    .unwrap_err();
    assert_eq!(e.code.code, "transport.ssh_failed");
}
