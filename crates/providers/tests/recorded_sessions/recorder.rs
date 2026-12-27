use crate::{
    cleaning,
    player::{self, Session},
    scripted_api::{self, PROJECT},
};
use session_model::Event;
use std::{
    env, fs, io,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process,
    sync::LazyLock,
    thread,
    time::{Duration, Instant},
};

const PATIENCE: Duration = Duration::from_secs(10);

const RECORD: &str = r#"#!/bin/bash
root="$(dirname "$PWD")"
exec env -i PATH="$PATH" HOME="$root/home" TMPDIR="$root" CLAUDE_CODE_TMPDIR="$root" \
  ANTHROPIC_BASE_URL="http://$(cat "$root/address")" ANTHROPIC_API_KEY=scripted \
  CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1 DISABLE_AUTOUPDATER=1 \
  claude "$@" > >(tee "$root/output"; touch "$root/ended")
"#;
const REPLAY: &str = "#!/bin/bash\ncat ../output\nexec cat > /dev/null\n";

static RECORDER: LazyLock<PathBuf> = LazyLock::new(|| script("record", RECORD));
static REPLAYER: LazyLock<PathBuf> = LazyLock::new(|| script("replay", REPLAY));

pub struct Workspace(PathBuf);

pub struct Recording {
    pub text: String,
    pub problem: Option<String>,
}

impl Workspace {
    pub fn new(name: &str) -> io::Result<Self> {
        let path = env::temp_dir().join(format!("marimba-{}-{name}", process::id()));
        fs::create_dir_all(path.join("project"))?;
        fs::create_dir_all(path.join("home"))?;
        Ok(Self(path.canonicalize()?))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn project(&self) -> PathBuf {
        self.0.join("project")
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn script(name: &str, source: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if fs::read_to_string(&path).ok().as_deref() != Some(source) {
        fs::write(&path, source).expect("the target folder is writable");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700))
            .expect("the script belongs to us");
    }
    path
}

pub fn record(session: &Session) -> io::Result<Recording> {
    let workspace = Workspace::new(session.name)?;
    let project = workspace.project();
    let address = scripted_api::serve(&session.conversations, &project)?;
    fs::write(workspace.path().join("address"), address.to_string())?;
    let seen = player::play(session, &RECORDER, &project);
    let deadline = Instant::now() + PATIENCE;
    while !workspace.path().join("ended").exists() {
        assert!(
            Instant::now() < deadline,
            "{}: the CLI didn't stop",
            session.name
        );
        thread::sleep(Duration::from_millis(10));
    }
    let output = fs::read_to_string(workspace.path().join("output"))?;
    let text = cleaning::clean(&output, workspace.path());
    let problem = if session.is_finished(&seen) {
        None
    } else {
        let unfinished = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(session.name)
            .with_extension("jsonl");
        fs::write(&unfinished, &text)?;
        Some(format!(
            "{} didn't finish. The app saw {seen:#?}\nIts recording is in {}",
            session.name,
            unfinished.display()
        ))
    };
    Ok(Recording { text, problem })
}

pub fn replay(session: &Session) -> io::Result<Vec<Event>> {
    let workspace = Workspace::new(session.name)?;
    let project = workspace.project();
    let recording = fs::read_to_string(saved(session.name))?;
    fs::write(
        workspace.path().join("output"),
        recording.replace(PROJECT, &project.display().to_string()),
    )?;
    session.create_what_it_waits_for(&project)?;
    Ok(player::play(session, &REPLAYER, &project))
}

pub fn saved(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/recordings")
        .join(name)
        .with_extension("jsonl")
}
