use crate::folder::{
    Folder, add_hook, commit_file, finish, finish_the_turn, git, give_it_a_remote, send,
    send_again, start, wait_for,
};
use agent_core::Project;
use session_model::Entry;
use std::{
    fs,
    path::{Path, PathBuf},
};

#[test]
fn it_starts_from_the_latest_code_and_leaves_the_project_alone() {
    let folder = Folder::new("latest");
    let upstream = give_it_a_remote(&folder);
    commit_file(&upstream, "deliver.ts");
    let project = folder.project();
    fs::write(project.join("unfinished.ts"), "").expect("the project is writable");
    let before = state_of(&project);

    let (mut session, preparation) = start("Fix the /login page: it's SLOW!", &folder);
    let mut events = finish(&mut session, preparation);
    finish_the_turn(&mut session, &mut events);

    let worktree = &session.worktree().folder;
    assert_eq!(folder.last_worked_in(), real(worktree));
    assert!(worktree.join("deliver.ts").exists());
    assert!(!worktree.join("unfinished.ts").exists());
    let name = worktree.file_name().and_then(|name| name.to_str());
    let name = name.expect("it is text");
    assert!(name.starts_with("fix-the-login-page-it-s-slow-"), "{name}");
    let branch = git(worktree, "branch --show-current");
    assert_eq!(branch, format!("marimba/{name}"));
    let tracked = git(
        worktree,
        "for-each-ref --format=%(upstream) refs/heads/marimba",
    );
    assert_eq!(tracked, "");
    assert_eq!(state_of(&project), before);
    assert_eq!(session.setup_notices().len(), 0);
}

#[test]
fn sessions_that_start_alike_do_not_share_one() {
    let folder = Folder::new("alike");
    let names = ["Fix it", "Fix it", "直して"].map(|asked| {
        let (mut session, preparation) = start(asked, &folder);
        finish(&mut session, preparation);
        let name = session.worktree().folder.file_name();
        name.expect("it has a name").to_string_lossy().into_owned()
    });
    assert_ne!(names[0], names[1]);
    assert!(names[2].starts_with("session-"), "{names:?}");
    assert_eq!(git(&folder.project(), "worktree list").lines().count(), 4);
}

#[test]
fn work_in_it_survives_a_conversation_that_was_lost() {
    let folder = Folder::new("lost");
    let (mut session, preparation) = start("Say hello", &folder);
    let mut events = finish(&mut session, preparation);
    finish_the_turn(&mut session, &mut events);
    let work = session.worktree().folder.join("work.ts");
    fs::write(&work, "").expect("the worktree is writable");
    session.receive(vec![session_model::Event::ConversationLost {
        reason: "It is gone.".into(),
    }]);

    let preparation = send_again("Again", &mut session);
    finish(&mut session, preparation);
    assert!(work.exists());
}

#[test]
fn it_follows_a_default_branch_that_was_renamed() {
    let folder = Folder::new("renamed");
    let upstream = give_it_a_remote(&folder);
    git(&upstream, "branch --move main trunk");
    commit_file(&upstream, "deliver.ts");

    let (mut session, preparation) = start("Say hello", &folder);
    finish(&mut session, preparation);
    assert!(session.worktree().folder.join("deliver.ts").exists());
    assert_eq!(session.setup_notices().len(), 0);
}

#[test]
fn it_tries_again_when_something_else_was_fetching() {
    let folder = Folder::new("raced");
    let upstream = give_it_a_remote(&folder);
    commit_file(&upstream, "deliver.ts");
    let fails_once = "#!/bin/sh\nrm \"$0\"\nexit 1\n";
    add_hook(&folder.project(), "reference-transaction", fails_once);

    let (mut session, preparation) = start("Say hello", &folder);
    finish(&mut session, preparation);
    assert!(session.worktree().folder.join("deliver.ts").exists());
    assert_eq!(session.setup_notices().len(), 0);
}

#[test]
fn one_deleted_before_the_agent_answered_comes_back_with_its_branch() {
    let folder = Folder::new("deleted");
    let (mut session, preparation) = start("Say hello", &folder);
    let mut events = finish(&mut session, preparation);
    finish_the_turn(&mut session, &mut events);
    let worktree = session.worktree().folder.clone();
    commit_file(&worktree, "work.ts");
    fs::remove_dir_all(&worktree).expect("the worktree is ours");
    session.receive(vec![session_model::Event::ConversationLost {
        reason: "It is gone.".into(),
    }]);

    let preparation = send_again("Again", &mut session);
    finish(&mut session, preparation);
    assert!(worktree.join("work.ts").exists());
}

#[test]
fn a_worktree_that_was_removed_is_named() {
    let folder = Folder::new("removed");
    let (mut session, preparation) = start("Say hello", &folder);
    let mut events = finish(&mut session, preparation);
    finish_the_turn(&mut session, &mut events);
    session.rest();
    let worktree = session.worktree().folder.to_owned();
    fs::remove_dir_all(&worktree).expect("the worktree is ours");

    let mut events = send("Again", &mut session);
    let news = wait_for(events.next()).expect("the agent says why");
    session.receive(news);
    let reason = format!("The folder {} isn't there any more.", worktree.display());
    let last = session.state().entries().last();
    assert_eq!(last, Some(&Entry::Failure(reason.into())));
}

#[test]
fn a_project_is_found_from_anywhere_inside_it() {
    let folder = Folder::new("inside");
    let project = folder.project();
    let inside = project.join("src/webhooks");
    fs::create_dir_all(&inside).expect("the project is writable");
    let linked = folder.path().join("linked");
    let add = format!("worktree add --quiet {}", linked.display());
    git(&project, &add);

    for opened in [&project, &inside, &linked] {
        let found = Project::containing(opened).expect("it is in the project");
        assert_eq!(found.folder(), real(&project), "{opened:?}");
    }
    assert!(Project::containing(folder.path()).is_err());
}

fn state_of(project: &Path) -> [String; 2] {
    ["status --porcelain --branch", "rev-parse HEAD"].map(|command| {
        let state = git(project, command);
        state.replace(" [behind 1]", "")
    })
}

fn real(folder: &Path) -> PathBuf {
    folder.canonicalize().expect("it exists")
}
