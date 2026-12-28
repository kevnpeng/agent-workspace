use crate::cargo;
use std::{
    env, fs,
    io::{self, BufRead, BufReader, Lines, Write},
    path::{Path, PathBuf},
    process::{self, ChildStdin, ChildStdout, Command, Stdio},
    time::{Duration, Instant},
};

const WINDOW_SIZE: &str = "1100x700";
const PATIENCE: Duration = Duration::from_secs(30);
const MAKE_A_REPOSITORY: &str = "unset GIT_DIR GIT_COMMON_DIR GIT_INDEX_FILE GIT_WORK_TREE; git init --quiet && git -c user.name=Ferry -c user.email=ferry@example.com -c commit.gpgsign=false commit --quiet --allow-empty --message one";
const ANYTHING_TO_CLICK: &str = "role:button";

struct Sandbox(PathBuf);

impl Sandbox {
    fn new(built: &Path) -> io::Result<Self> {
        let sandbox = Self(env::temp_dir().join(format!("marimba-drive-{}", process::id())));
        for folder in [sandbox.project(), sandbox.home(), sandbox.programs()] {
            fs::create_dir_all(folder)?;
        }
        let made = Command::new("sh")
            .args(["-c", MAKE_A_REPOSITORY])
            .current_dir(sandbox.project())
            .status()?;
        if !made.success() {
            return Err(io::Error::other("Git couldn't create a repository"));
        }
        fs::copy(built.join("Marimba"), sandbox.app())?;
        fs::copy(built.join("fake-claude"), sandbox.programs().join("claude"))?;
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

    fn app(&self) -> PathBuf {
        self.0.join("Marimba")
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

struct App {
    commands: ChildStdin,
    replies: Lines<BufReader<ChildStdout>>,
}

impl App {
    fn ask(&mut self, command: &str) -> Result<String, String> {
        writeln!(self.commands, "{command}")
            .ok()
            .and_then(|()| self.replies.next()?.ok())
            .ok_or_else(|| format!("the app closed before it answered `{command}`"))
    }

    fn wait_until_shown(&mut self, element: &str) -> Result<String, String> {
        let deadline = Instant::now() + PATIENCE;
        loop {
            let reply = self.ask(&format!("find {element}"))?;
            if !reply.contains(r#""count":0,"#) {
                return Ok(reply);
            }
            if Instant::now() > deadline {
                return Err(format!("{element} never appeared"));
            }
            self.ask("wait 20")?;
        }
    }

    fn follow(&mut self, script: impl BufRead, project: &Path) -> Result<(), String> {
        for line in script.lines() {
            let line = line.map_err(|error| format!("couldn't read the commands: {error}"))?;
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let reply = match line.split_once(' ') {
                Some(("until", element)) => self.wait_until_shown(element)?,
                Some(("touch", file)) => {
                    fs::write(project.join(file), "")
                        .map_err(|error| format!("couldn't create {file}: {error}"))?;
                    continue;
                }
                Some(_) | None => self.ask(line)?,
            };
            println!("{reply}");
        }
        Ok(())
    }
}

pub fn drive(appearance: &str) -> Result<(), String> {
    cargo(&[
        "build",
        "--quiet",
        "--locked",
        "--package=app",
        "--bins",
        "--features=driver",
    ])?;
    let xtask = env::current_exe().map_err(|error| format!("couldn't find xtask: {error}"))?;
    let sandbox = Sandbox::new(&xtask.with_file_name(""))
        .map_err(|error| format!("couldn't set up the app and a project to open: {error}"))?;
    let mut programs = sandbox.programs().into_os_string();
    programs.push(":/usr/bin:/bin");
    let mut process = Command::new(sandbox.app())
        .arg(sandbox.project())
        .env("HOME", sandbox.home())
        .env("PATH", programs)
        .env("GPUI_KIT_DRIVER", "stdin")
        .env("GPUI_KIT_DRIVER_SIZE", WINDOW_SIZE)
        .env("MARIMBA_APPEARANCE", appearance)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| format!("couldn't start the app: {error}"))?;
    let mut app = App {
        commands: process.stdin.take().expect("the app's input is piped"),
        replies: BufReader::new(process.stdout.take().expect("the app's output is piped")).lines(),
    };
    let followed = app
        .wait_until_shown(ANYTHING_TO_CLICK)
        .and_then(|_| app.follow(io::stdin().lock(), &sandbox.project()));
    drop(app);
    let status = process
        .wait()
        .map_err(|error| format!("couldn't wait for the app: {error}"))?;
    followed?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("a command failed, or the app did: {status}"))
    }
}
