//! Host-wide folders of the opendap tools (XDG base directories), shared with every tool that reads
//! them: the development key lives in the data folder, the sysroot in the cache folder.

use std::path::PathBuf;

use crate::Env;

fn set(env: Env, name: &str) -> Option<PathBuf> {
    env(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn home(env: Env) -> PathBuf {
    set(env, "HOME").unwrap_or_else(|| PathBuf::from("."))
}

/// `$XDG_DATA_HOME/opendap`, default `~/.local/share/opendap`.
pub fn data_dir(env: Env) -> PathBuf {
    set(env, "XDG_DATA_HOME")
        .unwrap_or_else(|| home(env).join(".local/share"))
        .join("opendap")
}

/// `$XDG_CACHE_HOME/opendap`, default `~/.cache/opendap`.
pub fn cache_dir(env: Env) -> PathBuf {
    set(env, "XDG_CACHE_HOME")
        .unwrap_or_else(|| home(env).join(".cache"))
        .join("opendap")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::env_of;

    #[test]
    fn xdg_folders_win_over_home() {
        let e = env_of(&[("HOME", "/h")]);
        assert_eq!(data_dir(&e), PathBuf::from("/h/.local/share/opendap"));
        assert_eq!(cache_dir(&e), PathBuf::from("/h/.cache/opendap"));
        let e = env_of(&[
            ("HOME", "/h"),
            ("XDG_DATA_HOME", "/d"),
            ("XDG_CACHE_HOME", ""),
        ]);
        assert_eq!(data_dir(&e), PathBuf::from("/d/opendap"));
        assert_eq!(cache_dir(&e), PathBuf::from("/h/.cache/opendap"));
    }
}
