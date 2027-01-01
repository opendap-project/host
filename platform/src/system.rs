//! The developer workflow's port to the host ([`opendap_host_develop::System`]): programs through
//! `std::process`, files through `std::fs`. POSIX hosts.

use std::fs;
use std::io::Read;
use std::os::fd::AsFd;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use opendap_host_develop::{Cmd, HostOs, System};
use opendap_host_model::Error;
use opendap_host_model::error as codes;
use sha2::{Digest, Sha256};

/// The real host.
#[derive(Debug, Default, Clone, Copy)]
pub struct HostSystem;

fn io(what: &str, path: &Path, e: std::io::Error) -> Error {
    Error::new(
        &codes::HOST_IO,
        format!("could not {what} {}: {e}", path.display()),
    )
}

fn command(cmd: &Cmd) -> Command {
    let mut c = Command::new(&cmd.program);
    c.args(&cmd.args);
    for (k, v) in &cmd.env {
        c.env(k, v);
    }
    c
}

impl System for HostSystem {
    fn os(&self) -> HostOs {
        match std::env::consts::OS {
            "macos" => HostOs::MacOs,
            "linux" => HostOs::Linux,
            _ => HostOs::Other,
        }
    }

    fn which(&self, program: &str) -> Option<PathBuf> {
        crate::which(program)
    }

    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir()
    }

    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }

    fn list(&self, dir: &Path) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
            .map(|r| r.filter_map(|e| e.ok().map(|e| e.path())).collect())
            .unwrap_or_default();
        v.sort();
        v
    }

    fn run(&self, cmd: &Cmd) -> Result<i32, Error> {
        let mut c = command(cmd);
        if let Some(f) = &cmd.stdin {
            c.stdin(fs::File::open(f).map_err(|e| io("open", f, e))?);
        }
        if cmd.silent {
            c.stdout(Stdio::null()).stderr(Stdio::null());
        } else if cmd.quiet_stdout {
            // The program's stdout goes where stderr goes: stdout carries only the document.
            let err = std::io::stderr()
                .as_fd()
                .try_clone_to_owned()
                .map_err(|e| io("duplicate stderr for", Path::new(&cmd.program), e))?;
            c.stdout(Stdio::from(err));
        }
        let status = c.status().map_err(|e| {
            Error::new(
                &codes::HOST_TOOL_MISSING,
                format!("could not run `{}`: {e}", cmd.program),
            )
        })?;
        Ok(status
            .code()
            .unwrap_or_else(|| 128 + status.signal().unwrap_or(0)))
    }

    fn capture(&self, cmd: &Cmd) -> Option<String> {
        let out = command(cmd).stderr(Stdio::inherit()).output().ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    }

    fn read(&self, path: &Path) -> Result<Vec<u8>, Error> {
        fs::read(path).map_err(|e| io("read", path, e))
    }

    fn write(&self, path: &Path, data: &[u8]) -> Result<(), Error> {
        fs::write(path, data).map_err(|e| io("write", path, e))
    }

    fn create_dir_all(&self, path: &Path) -> Result<(), Error> {
        fs::create_dir_all(path).map_err(|e| io("create", path, e))
    }

    fn remove_all(&self, path: &Path) -> Result<(), Error> {
        let r = match fs::symlink_metadata(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => Err(e),
            Ok(m) if m.is_dir() => fs::remove_dir_all(path),
            Ok(_) => fs::remove_file(path),
        };
        r.map_err(|e| io("remove", path, e))
    }

    fn rename(&self, from: &Path, to: &Path) -> Result<(), Error> {
        fs::rename(from, to).map_err(|e| io("move", from, e))
    }

    fn copy(&self, from: &Path, to: &Path) -> Result<(), Error> {
        fs::copy(from, to)
            .map(|_| ())
            .map_err(|e| io("copy", from, e))
    }

    fn set_mode(&self, path: &Path, mode: u32) -> Result<(), Error> {
        fs::set_permissions(path, fs::Permissions::from_mode(mode))
            .map_err(|e| io("set the mode of", path, e))
    }

    fn sha256(&self, path: &Path) -> Result<String, Error> {
        let mut f = fs::File::open(path).map_err(|e| io("open", path, e))?;
        let mut hash = Sha256::new();
        let mut buf = vec![0u8; 1 << 16];
        loop {
            let n = f.read(&mut buf).map_err(|e| io("read", path, e))?;
            if n == 0 {
                break;
            }
            hash.update(&buf[..n]);
        }
        Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
    }

    fn temp_dir(&self) -> Result<PathBuf, Error> {
        let base = std::env::temp_dir();
        for n in 0..100u32 {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.subsec_nanos())
                .unwrap_or(0);
            let p = base.join(format!("opendap-{}-{nanos}-{n}", std::process::id()));
            match fs::create_dir(&p) {
                Ok(()) => {
                    self.set_mode(&p, 0o700)?;
                    return Ok(p);
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(io("create", &p, e)),
            }
        }
        Err(Error::new(
            &codes::HOST_IO,
            "could not make a temporary folder",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_programs_and_sums_on_the_real_host() {
        let sys = HostSystem;
        let dir = sys.temp_dir().unwrap();
        let f = dir.join("a/b.txt");
        sys.create_dir_all(f.parent().unwrap()).unwrap();
        sys.write(&f, b"abc").unwrap();
        assert_eq!(
            sys.sha256(&f).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        sys.set_mode(&f, 0o600).unwrap();
        assert_eq!(
            fs::metadata(&f).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(sys.run(&Cmd::new("sh").args(["-c", "exit 3"])).unwrap(), 3);
        assert_eq!(
            sys.run(
                &Cmd::new("sh")
                    .args(["-c", "read x; [ \"$x\" = abc ]"])
                    .stdin(&f)
                    .quiet()
            )
            .unwrap(),
            0
        );
        assert_eq!(
            sys.capture(&Cmd::new("sh").args(["-c", "printf \"$V\""]).env("V", "v")),
            Some("v".into())
        );
        assert_eq!(sys.capture(&Cmd::new("false")), None);
        sys.remove_all(&dir).unwrap();
        sys.remove_all(&dir).unwrap();
        assert!(!dir.exists());
    }
}
