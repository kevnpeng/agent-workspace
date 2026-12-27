use crate::cargo;
use std::{
    env, fs, io,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::{self, Command},
};

const WINDOW_SIZE: &str = "1100x700";

struct Sandbox(PathBuf);

impl Sandbox {
    fn new(fake_agent: &Path) -> io::Result<Self> {
        let sandbox = Self(env::temp_dir().join(format!("marimba-drive-{}", process::id())));
        for folder in [sandbox.project(), sandbox.home(), sandbox.programs()] {
            fs::create_dir_all(folder)?;
        }
        symlink(fake_agent, sandbox.programs().join("claude"))?;
        Ok(sandbox)
    }

    fn project(&self) -> PathBuf {
        self.0.join("ferry-api")
    }

    fn home(&self) -> PathBuf {
        self.0.join("home")
    }

    fn programs(&self) -> PathBuf {
        self.0.join("programs")
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

pub fn drive() -> Result<(), String> {
    cargo(&[
        "build",
        "--quiet",
        "--locked",
        "--package=app",
        "--bins",
        "--features=gpui-kit/driver",
    ])?;
    let xtask = env::current_exe().map_err(|error| format!("couldn't find xtask: {error}"))?;
    let sandbox = Sandbox::new(&xtask.with_file_name("fake-claude"))
        .map_err(|error| format!("couldn't set up a project to open: {error}"))?;
    let mut programs = sandbox.programs().into_os_string();
    programs.push(":/usr/bin:/bin");
    let status = Command::new(xtask.with_file_name("Marimba"))
        .arg(sandbox.project())
        .env("HOME", sandbox.home())
        .env("PATH", programs)
        .env("GPUI_KIT_DRIVER", "stdin")
        .env("GPUI_KIT_DRIVER_SIZE", WINDOW_SIZE)
        .status()
        .map_err(|error| format!("couldn't start the app: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("a command failed, or the app did: {status}"))
    }
}
