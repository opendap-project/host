use super::*;
use crate::HostOs;
use crate::fake::{Fake, env_of};

const TABLE: &str = "schema = \"opendap.image-profiles/v1\"\n[profile.disk]\nbsp = \"emulator/export/bsp\"\n\
    dev_key = true\nfonts = \"ui/export/fonts\"\n[profile.oci]\nfonts = \"ui/export/fonts\"\n[profile.sysroot]\n";
const RUNNING: &str = r#"{"name":"opendap-build","status":"Running","config":{"mounts":[{"location":"/w","writable":true}]}}"#;

fn env() -> impl Fn(&str) -> Option<String> {
    env_of(&[("HOME", "/h"), ("XDG_DATA_HOME", "/d")])
}

/// A derivative at /w/rom including its submodule /w/rom/blackbird, with the blackbird checkout's
/// table, board support package, fonts and the development key's tree.
fn host() -> Fake {
    let f = Fake::new(HostOs::MacOs, &["limactl"]);
    f.file(
        "/w/rom/mkosi.conf",
        "[Include]\nInclude=blackbird/os/image\n\n[Output]\nOutputDirectory=mkosi.output\n",
    );
    f.dir("/w/rom/blackbird/os/image");
    f.file("/w/rom/blackbird/os/image/profiles.toml", TABLE);
    f.file(
        "/w/rom/blackbird/emulator/export/bsp/mkosi.conf",
        "[Content]\n",
    );
    f.file("/w/rom/blackbird/ui/export/fonts/A.otf", "OTTO....");
    f.file(
        "/d/opendap/dev-ssh/tree/root/.ssh/authorized_keys",
        "ssh-ed25519 K",
    );
    f
}

fn req(profile: &str) -> Request {
    Request {
        profile: profile.into(),
        project: "/w/rom".into(),
        blackbird: None,
        bsp: None,
        keep_vm: false,
    }
}

fn err(r: Result<(BuildDoc, Vec<String>), Error>) -> String {
    r.unwrap_err().body().code
}

#[test]
fn a_derivative_finds_blackbird_through_its_include_and_gets_the_profile_s_inputs() {
    let f = host();
    let (doc, _) = plan(&f, &env(), &req("disk")).unwrap();
    assert_eq!(doc.blackbird, "/w/rom/blackbird");
    assert_eq!(
        doc.inputs.bsp.as_deref(),
        Some("/w/rom/blackbird/emulator/export/bsp")
    );
    assert_eq!(
        doc.inputs.dev_key.as_deref(),
        Some("/d/opendap/dev-ssh/tree")
    );
    assert_eq!(
        doc.inputs.fonts.as_deref(),
        Some("/w/rom/blackbird/ui/export/fonts")
    );
    assert_eq!(
        doc.command,
        "sudo mkosi -C /w/rom --profile=disk --extra-tree=/d/opendap/dev-ssh/tree \
         --include=/w/rom/blackbird/emulator/export/bsp \
         --extra-tree=/w/rom/blackbird/ui/export/fonts:/usr/share/fonts/blackbird -f build"
    );
    assert_eq!(doc.output_dir, "/w/rom/mkosi.output");
    assert_eq!(doc.vm, "opendap-build");
}

#[test]
fn blackbird_s_own_definition_is_its_own_checkout_and_a_parent_include_is_normalised() {
    let f = host();
    f.file(
        "/w/bb/os/image/mkosi.conf",
        "[Output]\nImageId=blackbird-os\n",
    );
    f.dir("/w/bb/os/image");
    f.file("/w/bb/os/image/profiles.toml", TABLE);
    let r = Request {
        project: "/w/bb/os/image".into(),
        ..req("sysroot")
    };
    assert_eq!(plan(&f, &env(), &r).unwrap().0.blackbird, "/w/bb");
    f.file("/w/other/mkosi.conf", "[Include]\nInclude=../bb/os/image\n");
    let r = Request {
        project: "/w/other".into(),
        ..req("sysroot")
    };
    let (doc, _) = plan(&f, &env(), &r).unwrap();
    assert_eq!(doc.blackbird, "/w/bb");
    assert_eq!(doc.output_dir, "/w/other/mkosi.output");
}

#[test]
fn another_board_s_bsp_replaces_the_profile_s_and_never_carries_the_key() {
    let f = host();
    f.file("/w/rom/boards/t1/mkosi.conf", "[Content]\n");
    let r = Request {
        bsp: Some("boards/t1".into()),
        ..req("disk")
    };
    let (doc, _) = plan(&f, &env(), &r).unwrap();
    assert_eq!(doc.inputs.bsp.as_deref(), Some("/w/rom/boards/t1"));
    assert_eq!(doc.inputs.dev_key, None);
    let r = Request {
        bsp: Some("nope".into()),
        ..req("disk")
    };
    assert_eq!(err(plan(&f, &env(), &r)), "image.bsp_invalid");
}

#[test]
fn a_profile_takes_only_the_inputs_its_row_lists() {
    let f = host();
    let (doc, _) = plan(&f, &env(), &req("oci")).unwrap();
    assert_eq!((doc.inputs.bsp, doc.inputs.dev_key), (None, None));
    assert!(doc.inputs.fonts.is_some());
    let (doc, _) = plan(&f, &env(), &req("sysroot")).unwrap();
    assert_eq!(doc.inputs, Inputs::default());
}

#[test]
fn what_is_missing_is_refused_before_anything_runs() {
    let f = host();
    assert_eq!(
        err(plan(&f, &env(), &req("floppy"))),
        "image.profile_unknown"
    );
    let r = Request {
        project: "/w/none".into(),
        ..req("disk")
    };
    assert_eq!(err(plan(&f, &env(), &r)), "image.project_invalid");
    f.file("/w/plain/mkosi.conf", "[Output]\nImageId=x\n");
    let r = Request {
        project: "/w/plain".into(),
        ..req("disk")
    };
    assert_eq!(err(plan(&f, &env(), &r)), "image.blackbird_not_found");
    f.file(
        "/w/rom/blackbird/ui/export/fonts/B.otf",
        "version https://git-lfs",
    );
    assert_eq!(err(plan(&f, &env(), &req("oci"))), "image.fonts_missing");
    f.files
        .borrow_mut()
        .remove(Path::new("/w/rom/blackbird/ui/export/fonts/B.otf"));
    f.files.borrow_mut().remove(Path::new(
        "/d/opendap/dev-ssh/tree/root/.ssh/authorized_keys",
    ));
    assert_eq!(err(plan(&f, &env(), &req("disk"))), "dev_key.missing");
    f.files
        .borrow_mut()
        .remove(Path::new("/w/rom/blackbird/os/image/profiles.toml"));
    assert_eq!(err(plan(&f, &env(), &req("oci"))), "image.profiles_missing");
    let f = Fake::new(HostOs::MacOs, &[]);
    f.file(
        "/w/rom/mkosi.conf",
        "[Include]\nInclude=blackbird/os/image\n",
    );
    f.dir("/w/rom/blackbird/os/image");
    f.file("/w/rom/blackbird/os/image/profiles.toml", TABLE);
    assert_eq!(err(plan(&f, &env(), &req("sysroot"))), "host.tool_missing");
    assert!(f.lines().is_empty(), "nothing ran");
}

#[test]
fn a_new_vm_is_created_with_the_build_s_folders_and_stopped_after() {
    let f = host();
    let doc = build(&f, &env(), &req("oci")).unwrap();
    assert!(doc.vm_started);
    let lines = f.lines();
    assert_eq!(lines[0], "limactl list --json opendap-build");
    assert_eq!(
        lines[1],
        "limactl create --tty=false --name=opendap-build /tmp/opendap-test/build-vm.yaml"
    );
    assert_eq!(lines[2], "limactl start --tty=false opendap-build");
    assert!(lines[3].starts_with(
        "limactl shell --workdir /w/rom opendap-build -- sudo mkosi -C /w/rom --profile=oci"
    ));
    assert_eq!(lines[4], "limactl stop opendap-build");
    assert!(
        f.ran.borrow().iter().skip(1).all(|c| c.quiet_stdout),
        "stdout carries only the document"
    );
}

#[test]
fn the_vm_definition_mounts_the_definition_and_blackbird_writable_at_their_paths() {
    let def = lima::definition(&[
        Mount {
            path: "/w/rom".into(),
            writable: true,
        },
        Mount {
            path: "/d/opendap/dev-ssh/tree".into(),
            writable: false,
        },
    ]);
    assert!(def.contains("mounts:\n- location: \"/w/rom\"\n  writable: true\n- location: \"/d/opendap/dev-ssh/tree\"\n  writable: false\nprovision:"));
    assert!(def.contains("mkosi") && def.contains("template:_images/debian-13"));
}

#[test]
fn a_running_vm_that_holds_the_folders_is_used_as_it_is_and_left_running() {
    let mut f = host();
    f.outputs.insert("limactl".into(), RUNNING.into());
    f.file("/d/opendap/dev-ssh/tree/root/.ssh/authorized_keys", "k");
    let (doc, lines) = plan(&f, &env(), &req("oci")).unwrap();
    assert!(!doc.vm_started);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with("limactl shell --workdir /w/rom opendap-build --"));
}

#[test]
fn a_folder_the_vm_lacks_is_added_stopping_a_running_vm_only_for_that() {
    let mut f = host();
    f.outputs
        .insert("limactl".into(), RUNNING.replace("/w", "/elsewhere"));
    let (doc, lines) = plan(&f, &env(), &req("disk")).unwrap();
    assert!(!doc.vm_started, "it was running: left running");
    assert_eq!(lines[0], "limactl stop opendap-build");
    assert_eq!(
        lines[1],
        "limactl edit --tty=false opendap-build --mount /w/rom:w --mount /d/opendap/dev-ssh/tree"
    );
    assert_eq!(lines[2], "limactl start --tty=false opendap-build");
    let mut f = host();
    f.outputs.insert(
        "limactl".into(),
        RUNNING
            .replace("Running", "Stopped")
            .replace("/w", "/elsewhere"),
    );
    let r = Request {
        keep_vm: true,
        ..req("oci")
    };
    let (doc, lines) = plan(&f, &env(), &r).unwrap();
    assert!(doc.vm_started);
    assert_eq!(
        lines[0],
        "limactl edit --tty=false opendap-build --mount /w/rom:w"
    );
    assert!(
        !lines.iter().any(|l| l.starts_with("limactl stop")),
        "--keep-vm: {lines:?}"
    );
}

#[test]
fn opendap_build_vm_names_another_vm_and_failures_carry_their_codes() {
    let e = env_of(&[
        ("HOME", "/h"),
        ("XDG_DATA_HOME", "/d"),
        ("OPENDAP_BUILD_VM", "blackbird-os-build"),
    ]);
    let mut f = host();
    f.outputs.insert(
        "limactl".into(),
        RUNNING.replace("opendap-build", "blackbird-os-build"),
    );
    let (doc, _) = plan(&f, &e, &req("oci")).unwrap();
    assert_eq!(doc.vm, "blackbird-os-build");
    f.exits.insert("limactl".into(), 1);
    let r = build(&f, &e, &req("oci"));
    assert_eq!(r.unwrap_err().body().code, "image.build_failed");
    let mut f = host();
    f.exits.insert("limactl".into(), 1);
    assert_eq!(
        build(&f, &env(), &req("oci")).unwrap_err().body().code,
        "image.vm_failed"
    );
}

#[test]
fn lima_s_list_is_read_for_state_and_mounts() {
    let home = Path::new("/h");
    assert_eq!(lima::parse(None, home), State::Absent);
    assert_eq!(lima::parse(Some(""), home), State::Absent);
    let s = r#"{"status":"Stopped","config":{"mounts":[{"location":"~/src"},{"location":"/w"}]}}"#;
    assert_eq!(
        lima::parse(Some(s), home),
        State::Stopped(vec!["/h/src".into(), "/w".into()])
    );
    let want = [
        Mount {
            path: "/w/rom".into(),
            writable: true,
        },
        Mount {
            path: "/w/rom/blackbird".into(),
            writable: true,
        },
        Mount {
            path: "/d/tree".into(),
            writable: false,
        },
    ];
    assert_eq!(lima::missing(&want, &["/d".into()]), vec![want[0].clone()]);
}
