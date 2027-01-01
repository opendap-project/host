//! A fake host for the use-case tests: an in-memory file tree and a log of the programs run.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use opendap_host_model::Error;

use crate::system::{Cmd, HostOs, System};

pub fn env_of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let map: HashMap<String, String> = pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    move |k: &str| map.get(k).cloned()
}

pub struct Fake {
    pub os: HostOs,
    pub programs: BTreeSet<String>,
    pub files: RefCell<BTreeMap<PathBuf, Vec<u8>>>,
    pub dirs: RefCell<BTreeSet<PathBuf>>,
    pub modes: RefCell<BTreeMap<PathBuf, u32>>,
    pub ran: RefCell<Vec<Cmd>>,
    /// Exit code per program (default 0).
    pub exits: HashMap<String, i32>,
    /// What `capture` returns per program.
    pub outputs: HashMap<String, String>,
    /// Files a program creates when it runs (for example ssh-keygen's key).
    pub creates: HashMap<String, Vec<PathBuf>>,
}

impl Fake {
    pub fn new(os: HostOs, programs: &[&str]) -> Self {
        Fake {
            os,
            programs: programs.iter().map(|p| p.to_string()).collect(),
            files: RefCell::default(),
            dirs: RefCell::default(),
            modes: RefCell::default(),
            ran: RefCell::default(),
            exits: HashMap::new(),
            outputs: HashMap::new(),
            creates: HashMap::new(),
        }
    }

    pub fn file(&self, path: &str, data: &str) {
        self.files
            .borrow_mut()
            .insert(PathBuf::from(path), data.as_bytes().to_vec());
    }

    pub fn dir(&self, path: &str) {
        self.dirs.borrow_mut().insert(PathBuf::from(path));
    }

    /// The programs run, as shell lines.
    pub fn lines(&self) -> Vec<String> {
        self.ran.borrow().iter().map(Cmd::line).collect()
    }
}

impl System for Fake {
    fn os(&self) -> HostOs {
        self.os
    }
    fn which(&self, program: &str) -> Option<PathBuf> {
        self.programs
            .contains(program)
            .then(|| PathBuf::from("/bin").join(program))
    }
    fn is_dir(&self, path: &Path) -> bool {
        self.dirs.borrow().contains(path)
    }
    fn is_file(&self, path: &Path) -> bool {
        self.files.borrow().contains_key(path)
    }
    fn list(&self, dir: &Path) -> Vec<PathBuf> {
        let files = self.files.borrow();
        let dirs = self.dirs.borrow();
        let mut v: Vec<PathBuf> = files
            .keys()
            .chain(dirs.iter())
            .filter(|p| p.parent() == Some(dir))
            .cloned()
            .collect();
        v.sort();
        v.dedup();
        v
    }
    fn run(&self, cmd: &Cmd) -> Result<i32, Error> {
        self.ran.borrow_mut().push(cmd.clone());
        for f in self.creates.get(&cmd.program).into_iter().flatten() {
            self.files.borrow_mut().insert(f.clone(), b"made".to_vec());
        }
        Ok(*self.exits.get(&cmd.program).unwrap_or(&0))
    }
    fn capture(&self, cmd: &Cmd) -> Option<String> {
        self.ran.borrow_mut().push(cmd.clone());
        self.outputs.get(&cmd.program).cloned()
    }
    fn read(&self, path: &Path) -> Result<Vec<u8>, Error> {
        self.files.borrow().get(path).cloned().ok_or_else(|| {
            Error::new(
                &opendap_host_model::error::HOST_IO,
                format!("no {}", path.display()),
            )
        })
    }
    fn write(&self, path: &Path, data: &[u8]) -> Result<(), Error> {
        self.files
            .borrow_mut()
            .insert(path.to_path_buf(), data.to_vec());
        Ok(())
    }
    fn create_dir_all(&self, path: &Path) -> Result<(), Error> {
        self.dirs.borrow_mut().insert(path.to_path_buf());
        Ok(())
    }
    fn remove_all(&self, path: &Path) -> Result<(), Error> {
        self.files.borrow_mut().retain(|p, _| !p.starts_with(path));
        self.dirs.borrow_mut().retain(|p| !p.starts_with(path));
        Ok(())
    }
    fn rename(&self, from: &Path, to: &Path) -> Result<(), Error> {
        let mut dirs = self.dirs.borrow_mut();
        let moved: Vec<PathBuf> = dirs
            .iter()
            .filter(|p| p.starts_with(from))
            .cloned()
            .collect();
        for p in moved {
            dirs.remove(&p);
            dirs.insert(to.join(p.strip_prefix(from).unwrap()));
        }
        Ok(())
    }
    fn copy(&self, from: &Path, to: &Path) -> Result<(), Error> {
        let data = self.read(from)?;
        self.write(to, &data)
    }
    fn set_mode(&self, path: &Path, mode: u32) -> Result<(), Error> {
        self.modes.borrow_mut().insert(path.to_path_buf(), mode);
        Ok(())
    }
    fn sha256(&self, path: &Path) -> Result<String, Error> {
        self.read(path)
            .map(|d| format!("sha-of-{}", String::from_utf8_lossy(&d)))
    }
    fn temp_dir(&self) -> Result<PathBuf, Error> {
        let p = PathBuf::from("/tmp/opendap-test");
        self.dirs.borrow_mut().insert(p.clone());
        Ok(p)
    }
}
