use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{self, Command},
};

pub struct Folder(PathBuf);

impl Folder {
    pub fn new(name: &str) -> Self {
        Self::called("project", name)
    }

    pub fn called(project: &str, name: &str) -> Self {
        let temporary = env::temp_dir().join(format!("marimba-{}-{name}", process::id()));
        let path = temporary.join(project);
        fs::create_dir_all(&path).expect("the temporary folder is writable");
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

    fn temporary(&self) -> &Path {
        self.0.parent().expect("the project is in a folder")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(self.temporary()).ok();
    }
}
