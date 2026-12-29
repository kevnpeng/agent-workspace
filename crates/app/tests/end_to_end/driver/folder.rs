use std::{
    env, fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{self, Command},
};

const MAKE_A_REPOSITORY: &str = "unset GIT_DIR GIT_COMMON_DIR GIT_INDEX_FILE GIT_WORK_TREE; git init --quiet && git -c user.name=Ferry -c user.email=ferry@example.com -c commit.gpgsign=false commit --quiet --allow-empty --message one";

pub struct Folder(PathBuf);

impl Folder {
    pub fn new(name: &str) -> Self {
        Self::called("project", name)
    }

    pub fn called(project: &str, name: &str) -> Self {
        let temporary = env::temp_dir().canonicalize();
        let temporary = temporary.expect("the temporary folder exists");
        let path = temporary
            .join(format!("marimba-{}-{name}", process::id()))
            .join(project);
        fs::create_dir_all(&path).expect("the temporary folder is writable");
        let made = Command::new("sh")
            .args(["-c", MAKE_A_REPOSITORY])
            .current_dir(&path)
            .status()
            .expect("sh runs");
        assert!(made.success(), "the repository wasn't made");
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn last_agent(&self) -> String {
        fs::read_to_string(self.0.join("process-id")).expect("the agent started")
    }

    pub fn copy_of_what_is_saved(&self, name: &str) -> Self {
        let copy = Self::new(name);
        let saved = copy.sessions().with_file_name("");
        fs::create_dir_all(&saved).expect("the temporary folder is writable");
        for file in fs::read_dir(self.sessions().with_file_name("")).expect("something is saved") {
            let file = file.expect("the folder is readable");
            fs::copy(file.path(), saved.join(file.file_name())).expect("the file is readable");
        }
        copy
    }

    pub fn change_what_is_saved(&self, change: &str) {
        let changed = Command::new("sqlite3")
            .arg(self.sessions())
            .arg(change)
            .status()
            .expect("sqlite3 runs");
        assert!(changed.success(), "{change}");
    }

    pub fn sessions(&self) -> PathBuf {
        self.temporary().join("data/sessions.sqlite")
    }

    pub fn give_it_a_failing_hook(&self) {
        let hook = self.path().join(".git/hooks/post-checkout");
        fs::create_dir_all(hook.with_file_name("")).expect("the project is writable");
        fs::write(
            &hook,
            "#!/bin/sh\necho Installing >&2\necho node not found >&2\nexit 1\n",
        )
        .expect("it is writable");
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o700)).expect("it is our file");
    }

    pub fn git(&self, arguments: &[&str]) {
        let git = Command::new("env")
            .args(["-u", "GIT_DIR", "-u", "GIT_COMMON_DIR"])
            .args(["-u", "GIT_INDEX_FILE", "-u", "GIT_WORK_TREE", "git"])
            .args(arguments)
            .current_dir(&self.0)
            .status();
        assert!(git.expect("git runs").success(), "{arguments:?}");
    }

    pub fn worktrees(&self) -> PathBuf {
        self.temporary().join("worktrees")
    }

    pub fn last_worked_in(&self) -> PathBuf {
        let folder = fs::read_to_string(self.0.join("worked-in"));
        folder.expect("the agent started").into()
    }

    fn temporary(&self) -> &Path {
        self.0.parent().expect("the project is in a folder")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(self.temporary()).ok();
    }
}
