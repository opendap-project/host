//! The development SSH key that Blackbird OS images built for the virtual board accept for root (never device images).
//!
//! It is kept host-wide in `$XDG_DATA_HOME/opendap/dev-ssh`, so every checkout and tool uses one
//! key. The layout is a contract other tools read without running this one: the private key is
//! `id_ed25519` (its public half `id_ed25519.pub`), and `tree/` is the file tree that puts the
//! public half in an image (`tree/root/.ssh/authorized_keys`, an mkosi extra tree).

use std::path::PathBuf;

use opendap_host_model::Error;
use opendap_host_model::error as codes;
use serde::Serialize;

use crate::locations::data_dir;
use crate::{Cmd, Env, System};

pub const SCHEMA: &str = "opendap.dev-key/v1";

/// Where the key and its tree live.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyPaths {
    pub dir: PathBuf,
    pub key: PathBuf,
    pub tree: PathBuf,
}

impl KeyPaths {
    pub fn from_env(env: Env) -> Self {
        let dir = data_dir(env).join("dev-ssh");
        KeyPaths {
            key: dir.join("id_ed25519"),
            tree: dir.join("tree"),
            dir,
        }
    }

    pub fn public(&self) -> PathBuf {
        self.dir.join("id_ed25519.pub")
    }

    pub fn authorized_keys(&self) -> PathBuf {
        self.tree.join("root/.ssh/authorized_keys")
    }
}

/// `opendap.dev-key/v1`: the key, whether it exists, the image tree, and whether this run changed them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KeyDoc {
    pub key: String,
    pub exists: bool,
    pub tree: String,
    pub changed: bool,
}

fn doc(sys: &dyn System, paths: &KeyPaths, changed: bool) -> KeyDoc {
    KeyDoc {
        key: paths.key.display().to_string(),
        exists: sys.is_file(&paths.key),
        tree: paths.tree.display().to_string(),
        changed,
    }
}

/// The key as it is; changes nothing.
pub fn get(sys: &dyn System, paths: &KeyPaths) -> KeyDoc {
    doc(sys, paths, false)
}

fn keygen(paths: &KeyPaths) -> Cmd {
    Cmd::new("ssh-keygen")
        .args([
            "-q",
            "-t",
            "ed25519",
            "-N",
            "",
            "-C",
            "opendap development",
            "-f",
        ])
        .arg(paths.key.display().to_string())
        .quiet()
}

/// What [`create`] would do, as steps.
pub fn plan(sys: &dyn System, paths: &KeyPaths) -> Vec<String> {
    let mut steps = Vec::new();
    if !sys.is_file(&paths.key) {
        steps.push(keygen(paths).line());
    }
    steps.push(format!(
        "write {} from {}",
        paths.authorized_keys().display(),
        paths.public().display()
    ));
    steps
}

/// Makes the key when there is none (ed25519, no passphrase) and writes the image tree from it.
/// Idempotent: a second run changes nothing and reports `changed: false`.
pub fn create(sys: &dyn System, paths: &KeyPaths) -> Result<KeyDoc, Error> {
    let mut changed = false;
    if !sys.is_file(&paths.key) {
        if sys.which("ssh-keygen").is_none() {
            return Err(Error::new(
                &codes::HOST_TOOL_MISSING,
                "`ssh-keygen` is not on PATH (it makes the development key)",
            )
            .hint("Install OpenSSH's client tools."));
        }
        sys.create_dir_all(&paths.dir)?;
        let code = sys.run(&keygen(paths))?;
        if code != 0 || !sys.is_file(&paths.key) {
            return Err(Error::new(
                &codes::HOST_IO,
                format!(
                    "ssh-keygen exited {code} without making {}",
                    paths.key.display()
                ),
            ));
        }
        changed = true;
    }
    let public = sys.read(&paths.public())?;
    let authorized = paths.authorized_keys();
    if sys.read(&authorized).ok().as_deref() != Some(public.as_slice()) {
        let ssh = authorized.parent().expect("authorized_keys has a folder");
        sys.create_dir_all(ssh)?;
        sys.write(&authorized, &public)?;
        sys.set_mode(ssh, 0o700)?;
        sys.set_mode(&authorized, 0o600)?;
        changed = true;
    }
    sys.set_mode(&paths.key, 0o600)?;
    Ok(doc(sys, paths, changed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::HostOs;
    use crate::fake::{Fake, env_of};

    fn paths() -> KeyPaths {
        KeyPaths::from_env(&env_of(&[("XDG_DATA_HOME", "/d")]))
    }

    #[test]
    fn the_layout_is_the_shared_contract() {
        let p = paths();
        assert_eq!(p.key, PathBuf::from("/d/opendap/dev-ssh/id_ed25519"));
        assert_eq!(p.tree, PathBuf::from("/d/opendap/dev-ssh/tree"));
        assert_eq!(
            p.authorized_keys(),
            PathBuf::from("/d/opendap/dev-ssh/tree/root/.ssh/authorized_keys")
        );
    }

    #[test]
    fn create_makes_the_key_once_and_the_tree_from_it() {
        let mut sys = Fake::new(HostOs::Linux, &["ssh-keygen"]);
        let p = paths();
        sys.creates
            .insert("ssh-keygen".into(), vec![p.key.clone(), p.public()]);
        assert!(!get(&sys, &p).exists);
        assert_eq!(plan(&sys, &p).len(), 2);
        let d = create(&sys, &p).unwrap();
        assert!(d.exists && d.changed);
        assert_eq!(sys.read(&p.authorized_keys()).unwrap(), b"made");
        assert_eq!(sys.modes.borrow()[&p.authorized_keys()], 0o600);
        assert_eq!(sys.lines().len(), 1);
        let again = create(&sys, &p).unwrap();
        assert!(again.exists && !again.changed);
        assert_eq!(sys.lines().len(), 1, "ssh-keygen runs once");
        assert_eq!(plan(&sys, &p).len(), 1);
    }

    #[test]
    fn create_without_ssh_keygen_says_what_is_missing() {
        let sys = Fake::new(HostOs::Linux, &[]);
        let e = create(&sys, &paths()).unwrap_err();
        assert_eq!(e.code.code, "host.tool_missing");
        assert!(sys.files.borrow().is_empty());
    }
}
