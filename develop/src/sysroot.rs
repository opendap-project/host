//! The cross-compilation sysroot of Blackbird OS images on the host: the image's own Debian
//! packages plus their `-dev` packages, which [`crate::cross`] links against.
//!
//! Developers never build images: `install` unpacks a sysroot archive (a tar). Blackbird OS
//! releases will publish one; until they do, `--from` names the archive by path or https URL,
//! checked against `--sha256` when one is given.
//!
//! macOS volumes are case-insensitive and Linux headers are not (`ipt_ecn.h` and `ipt_ECN.h`), so
//! on macOS the default sysroot lives in a case-sensitive APFS sparse image mounted at
//! `~/.cache/opendap/sysroot`; every use attaches it again after a reboot.

use std::path::{Path, PathBuf};

use opendap_host_model::Error;
use opendap_host_model::error as codes;
use serde::Serialize;

use crate::locations::cache_dir;
use crate::{Cmd, Env, HostOs, System};

pub const SCHEMA: &str = "opendap.sysroot/v1";
/// The Debian release and architecture of the images the sysroot comes from.
pub const NAME: &str = "trixie-arm64";
/// The sparse image's maximum size; it grows as it fills.
pub const VOLUME_SIZE: &str = "8g";

/// The case-sensitive volume that holds the default sysroot on macOS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Volume {
    pub image: PathBuf,
    pub mount: PathBuf,
}

/// Where the sysroot is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysrootPaths {
    pub dest: PathBuf,
    pub volume: Option<Volume>,
}

impl SysrootPaths {
    /// `$OPENDAP_SYSROOT_DIR`, else `~/.cache/opendap/sysroot/trixie-arm64` (in its volume on macOS).
    pub fn from_env(env: Env, os: HostOs) -> Self {
        if let Some(d) = env("OPENDAP_SYSROOT_DIR").filter(|v| !v.is_empty()) {
            return SysrootPaths {
                dest: PathBuf::from(d),
                volume: None,
            };
        }
        let cache = cache_dir(env);
        let mount = cache.join("sysroot");
        SysrootPaths {
            dest: mount.join(NAME),
            volume: (os == HostOs::MacOs).then(|| Volume {
                image: cache.join("sysroot.sparseimage"),
                mount,
            }),
        }
    }

    /// The library folder: present once installed.
    pub fn lib(&self) -> PathBuf {
        self.dest.join("usr/lib/aarch64-linux-gnu")
    }

    fn staging(&self) -> PathBuf {
        PathBuf::from(format!("{}.new", self.dest.display()))
    }
}

/// `opendap.sysroot/v1`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SysrootDoc {
    pub path: String,
    pub installed: bool,
    pub changed: bool,
    /// The archive's SHA-256, after an install.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
}

/// Where an archive comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    File(PathBuf),
    Url(String),
}

impl Source {
    /// A path, or an https URL; any other scheme is refused.
    pub fn parse(s: &str) -> Result<Source, Error> {
        if s.starts_with("https://") {
            return Ok(Source::Url(s.to_string()));
        }
        if s.contains("://") {
            return Err(Error::new(
                &codes::INPUT_INVALID,
                format!("--from {s}: only paths and https URLs are accepted"),
            ));
        }
        Ok(Source::File(PathBuf::from(s)))
    }
}

/// A SHA-256 given on the command line: 64 hex digits, any case.
pub fn parse_sha256(s: &str) -> Result<String, Error> {
    if s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit()) {
        Ok(s.to_ascii_lowercase())
    } else {
        Err(Error::new(
            &codes::INPUT_INVALID,
            format!("--sha256 {s}: not 64 hex digits"),
        ))
    }
}

/// Attaches the volume when there is one (making it first when `create`).
pub fn attach(sys: &dyn System, paths: &SysrootPaths, create: bool) -> Result<(), Error> {
    let Some(v) = &paths.volume else {
        return Ok(());
    };
    let exists = sys.is_file(&v.image);
    if !exists && !create {
        return Ok(());
    }
    sys.create_dir_all(&v.mount)?;
    let image = v.image.display().to_string();
    let mount = v.mount.display().to_string();
    if !exists {
        let make = Cmd::new("hdiutil")
            .args(["create", "-quiet", "-size", VOLUME_SIZE, "-type", "SPARSE"])
            .args(["-fs", "Case-sensitive APFS", "-volname", "opendap-sysroot"])
            .arg(&image);
        must(sys, &make, "make the sysroot's case-sensitive volume")?;
    }
    let mounted = sys
        .capture(&Cmd::new("mount"))
        .is_some_and(|m| m.lines().any(|l| l.contains(&format!(" on {mount} "))));
    if !mounted {
        let at = Cmd::new("hdiutil")
            .args(["attach", "-quiet", "-nobrowse", "-mountpoint", &mount])
            .arg(&image);
        must(sys, &at, "attach the sysroot's volume")?;
        // Spotlight has nothing to find in a sysroot; best effort.
        let _ = sys.run(&Cmd::new("mdutil").args(["-i", "off", &mount]).silent());
    }
    Ok(())
}

fn must(sys: &dyn System, cmd: &Cmd, what: &str) -> Result<(), Error> {
    let code = sys.run(cmd)?;
    if code == 0 {
        return Ok(());
    }
    Err(Error::new(
        &codes::HOST_IO,
        format!("could not {what}: `{}` exited {code}", cmd.line()),
    ))
}

/// Where the sysroot is and whether it is installed (attaching its volume when there is one).
pub fn get(sys: &dyn System, paths: &SysrootPaths) -> Result<SysrootDoc, Error> {
    attach(sys, paths, false)?;
    Ok(SysrootDoc {
        path: paths.dest.display().to_string(),
        installed: sys.is_dir(&paths.lib()),
        changed: false,
        sha256: None,
    })
}

/// No `--from`: releases do not publish a sysroot yet.
pub fn release_unavailable() -> Error {
    Error::new(
        &codes::SYSROOT_RELEASE_UNAVAILABLE,
        "no Blackbird OS release publishes a sysroot yet",
    )
    .fix("opendap sysroot install --from PATH|URL")
}

fn unpack(paths: &SysrootPaths, archive: &Path) -> Cmd {
    // Device nodes and ownership are not needed to link; unpack as the current user.
    Cmd::new("tar")
        .args(["-xf", &archive.display().to_string(), "-C"])
        .arg(paths.staging().display().to_string())
        .args(["--exclude", "./dev/*"])
}

fn download(url: &str, to: &Path) -> Cmd {
    Cmd::new("curl")
        .args(["--proto", "=https", "--tlsv1.2", "-fsSL", "-o"])
        .arg(to.display().to_string())
        .arg(url)
}

/// What [`install`] would do; fails as install would on a missing archive.
pub fn plan(
    sys: &dyn System,
    paths: &SysrootPaths,
    source: &Source,
    sha256: Option<&str>,
) -> Result<Vec<String>, Error> {
    let mut steps = Vec::new();
    let archive = match source {
        Source::File(p) => {
            exists(sys, p)?;
            p.clone()
        }
        Source::Url(u) => {
            let to = PathBuf::from("<temp>/sysroot.tar");
            steps.push(download(u, &to).line());
            to
        }
    };
    if let Some(s) = sha256 {
        steps.push(format!("check that {} has SHA-256 {s}", archive.display()));
    }
    if let Some(v) = &paths.volume {
        steps.push(format!(
            "attach {} at {}",
            v.image.display(),
            v.mount.display()
        ));
    }
    steps.push(unpack(paths, &archive).line());
    steps.push(format!(
        "replace {} with {}",
        paths.dest.display(),
        paths.staging().display()
    ));
    Ok(steps)
}

fn exists(sys: &dyn System, archive: &Path) -> Result<(), Error> {
    if sys.is_file(archive) {
        return Ok(());
    }
    Err(Error::new(
        &codes::SYSROOT_ARCHIVE_MISSING,
        format!("no sysroot archive at {}", archive.display()),
    )
    .fix("opendap sysroot install --from PATH|URL"))
}

/// Unpacks the archive into the sysroot's place, replacing what was there only once it unpacked.
pub fn install(
    sys: &dyn System,
    paths: &SysrootPaths,
    source: &Source,
    sha256: Option<&str>,
) -> Result<SysrootDoc, Error> {
    let mut temp = None;
    let archive = match source {
        Source::File(p) => {
            exists(sys, p)?;
            p.clone()
        }
        Source::Url(u) => {
            if sys.which("curl").is_none() {
                return Err(Error::new(
                    &codes::HOST_TOOL_MISSING,
                    "`curl` is not on PATH (it downloads the archive)",
                ));
            }
            let dir = sys.temp_dir()?;
            let to = dir.join("sysroot.tar");
            temp = Some(dir);
            if sys.run(&download(u, &to))? != 0 {
                cleanup(sys, &temp);
                return Err(Error::new(
                    &codes::SYSROOT_DOWNLOAD,
                    format!("could not download {u}"),
                ));
            }
            to
        }
    };
    let result = verify_and_unpack(sys, paths, &archive, sha256);
    cleanup(sys, &temp);
    result
}

fn cleanup(sys: &dyn System, temp: &Option<PathBuf>) {
    if let Some(d) = temp {
        let _ = sys.remove_all(d);
    }
}

fn verify_and_unpack(
    sys: &dyn System,
    paths: &SysrootPaths,
    archive: &Path,
    sha256: Option<&str>,
) -> Result<SysrootDoc, Error> {
    let actual = sys.sha256(archive)?;
    if let Some(want) = sha256
        && want != actual
    {
        return Err(Error::new(
            &codes::SYSROOT_CHECKSUM,
            format!("{} has SHA-256 {actual}, not {want}", archive.display()),
        )
        .details(serde_json::json!({ "expected": want, "actual": actual })));
    }
    attach(sys, paths, true)?;
    let staging = paths.staging();
    sys.remove_all(&staging)?;
    sys.create_dir_all(&staging)?;
    if let Err(e) = must(sys, &unpack(paths, archive), "unpack the sysroot archive") {
        let _ = sys.remove_all(&staging);
        return Err(e);
    }
    sys.remove_all(&paths.dest)?;
    sys.rename(&staging, &paths.dest)?;
    Ok(SysrootDoc {
        path: paths.dest.display().to_string(),
        installed: sys.is_dir(&paths.lib()),
        changed: true,
        sha256: Some(actual),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::{Fake, env_of};

    fn linux() -> SysrootPaths {
        SysrootPaths::from_env(&env_of(&[("HOME", "/h")]), HostOs::Linux)
    }

    #[test]
    fn locations_by_host() {
        let p = linux();
        assert_eq!(
            p.dest,
            PathBuf::from("/h/.cache/opendap/sysroot/trixie-arm64")
        );
        assert!(p.volume.is_none());
        let m = SysrootPaths::from_env(&env_of(&[("HOME", "/h")]), HostOs::MacOs);
        let v = m.volume.unwrap();
        assert_eq!(
            v.image,
            PathBuf::from("/h/.cache/opendap/sysroot.sparseimage")
        );
        assert_eq!(v.mount, PathBuf::from("/h/.cache/opendap/sysroot"));
        let o = SysrootPaths::from_env(&env_of(&[("OPENDAP_SYSROOT_DIR", "/s")]), HostOs::MacOs);
        assert_eq!((o.dest, o.volume), (PathBuf::from("/s"), None));
    }

    #[test]
    fn sources_and_checksums() {
        assert_eq!(
            Source::parse("a.tar").unwrap(),
            Source::File("a.tar".into())
        );
        assert!(matches!(
            Source::parse("https://x/a.tar").unwrap(),
            Source::Url(_)
        ));
        assert_eq!(
            Source::parse("http://x/a.tar").unwrap_err().code.code,
            "input.invalid"
        );
        assert_eq!(parse_sha256(&"AB".repeat(32)).unwrap(), "ab".repeat(32));
        assert!(parse_sha256("abc").is_err());
    }

    #[test]
    fn install_from_a_file_checks_the_sum_then_swaps_in_the_new_tree() {
        let sys = Fake::new(HostOs::Linux, &[]);
        sys.file("/a.tar", "x");
        let p = linux();
        let src = Source::File("/a.tar".into());
        let e = install(&sys, &p, &src, Some("sha-of-y")).unwrap_err();
        assert_eq!(e.code.code, "sysroot.checksum");
        assert!(sys.ran.borrow().is_empty(), "nothing unpacked on a bad sum");
        let d = install(&sys, &p, &src, Some("sha-of-x")).unwrap();
        assert!(d.changed);
        assert_eq!(d.sha256.as_deref(), Some("sha-of-x"));
        assert_eq!(
            sys.lines(),
            ["tar -xf /a.tar -C /h/.cache/opendap/sysroot/trixie-arm64.new --exclude './dev/*'"]
        );
        assert!(sys.is_dir(&p.dest));
    }

    #[test]
    fn missing_archives_fail_in_plans_too() {
        let sys = Fake::new(HostOs::Linux, &[]);
        let src = Source::File("/none.tar".into());
        assert_eq!(
            plan(&sys, &linux(), &src, None).unwrap_err().code.code,
            "sysroot.archive_missing"
        );
        assert_eq!(
            install(&sys, &linux(), &src, None).unwrap_err().exit_code(),
            3
        );
        assert_eq!(release_unavailable().exit_code(), 11);
    }

    #[test]
    fn urls_are_downloaded_over_https_into_a_temp_folder() {
        let mut sys = Fake::new(HostOs::Linux, &["curl"]);
        sys.creates
            .insert("curl".into(), vec!["/tmp/opendap-test/sysroot.tar".into()]);
        let d = install(&sys, &linux(), &Source::Url("https://r/s.tar".into()), None).unwrap();
        assert_eq!(d.sha256.as_deref(), Some("sha-of-made"));
        let lines = sys.lines();
        assert!(
            lines[0].starts_with(
                "curl --proto =https --tlsv1.2 -fsSL -o /tmp/opendap-test/sysroot.tar"
            )
        );
        assert!(
            !sys.is_dir(Path::new("/tmp/opendap-test")),
            "the temp folder is removed"
        );
    }

    #[test]
    fn macos_makes_and_attaches_the_case_sensitive_volume() {
        let sys = Fake::new(HostOs::MacOs, &[]);
        sys.file("/a.tar", "x");
        let p = SysrootPaths::from_env(&env_of(&[("HOME", "/h")]), HostOs::MacOs);
        get(&sys, &p).unwrap();
        assert!(sys.ran.borrow().is_empty(), "get never makes the volume");
        install(&sys, &p, &Source::File("/a.tar".into()), None).unwrap();
        let lines = sys.lines();
        assert!(
            lines[0].starts_with(
                "hdiutil create -quiet -size 8g -type SPARSE -fs 'Case-sensitive APFS'"
            )
        );
        assert!(lines.iter().any(|l| l.starts_with("hdiutil attach")));
    }
}
