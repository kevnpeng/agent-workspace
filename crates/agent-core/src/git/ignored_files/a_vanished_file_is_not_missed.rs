use super::{copying::copy_all, wanted::Wanted};
use crate::git::{
    Stop,
    command::{ask, git},
};
use std::{env, fs, process};

#[test]
fn a_file_that_vanished_is_not_missed() {
    let folder = env::temp_dir().join(format!("marimba-vanished-{}", process::id()));
    let project = folder.join("ferry-api");
    let worktree = folder.join("worktree");
    fs::create_dir_all(project.join("config")).expect("the temporary folder is writable");
    fs::create_dir_all(&worktree).expect("the temporary folder is writable");
    ask(git(&worktree).args(["init", "--quiet"])).expect("it is an empty folder");
    fs::write(worktree.join(".gitignore"), "config/\n").expect("the folder is writable");

    let wanted = Wanted {
        files: vec!["config/secrets.json".into()],
        ..Wanted::default()
    };
    let not_copied = copy_all(wanted, &project, &worktree, &Stop::default());
    let left_behind = worktree.join("config").exists();
    fs::remove_dir_all(folder).ok();
    assert!(not_copied.expect("Git answers").is_empty());
    assert!(!left_behind);
}
