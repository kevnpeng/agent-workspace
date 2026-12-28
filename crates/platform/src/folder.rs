use std::{
    env,
    ffi::{OsStr, OsString},
    os::unix::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
};

pub fn app_data() -> Option<PathBuf> {
    Some(env::home_dir()?.join("Library/Application Support/Marimba"))
}

pub fn worktrees() -> Option<PathBuf> {
    Some(env::home_dir()?.join(".marimba/worktrees"))
}

pub fn to_bytes(folder: &Path) -> &[u8] {
    OsStr::as_bytes(folder.as_os_str())
}

pub fn from_bytes(folder: Vec<u8>) -> PathBuf {
    OsString::from_vec(folder).into()
}
