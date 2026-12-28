use crate::folder::{
    Folder, PATIENCE, add_hook, block_signals_as_the_apps_threads_do, commit_file, fail, finish,
    finish_the_turn, git, give_it_a_remote, request, send_again, start, write_program,
};
use agent_core::{Began, LiveSession};
use session_model::Entry;
use std::{
    fs,
    path::Path,
    process::Command,
    thread,
    time::{Duration, Instant},
};

const KILLS_GIT_ONCE: &str = "#!/bin/sh
rm \"$0\"
rm deliver.ts
kill -KILL $PPID
";
const SLOW: &str = "#!/bin/sh
touch \"$0-started\"
exec sleep 60
";
const STARTS_ANOTHER: &str = "#!/bin/sh
sleep 60 &
echo $! > \"$0-writing\"
mv \"$0-writing\" \"$0-started\"
wait
";

#[test]
fn it_says_so_when_the_latest_code_cannot_be_fetched() {
    let folder = Folder::new("offline");
    let upstream = give_it_a_remote(&folder);
    fs::remove_dir_all(upstream).expect("the remote is ours");

    let (mut session, preparation) = start("Say hello", &folder);
    let mut events = finish(&mut session, preparation);
    let problems: Vec<_> = session.problems().cloned().collect();
    assert!(
        problems[0].contains("the code you last fetched"),
        "{problems:?}"
    );
    finish_the_turn(&mut session, &mut events);
    session.send("Again");
    assert_eq!(session.problems().count(), 0);
}

#[test]
fn it_says_so_when_it_starts_from_what_is_checked_out() {
    let folder = Folder::new("no-default");
    let project = folder.project();
    git(&project, "remote add origin /nowhere");
    git(&project, "switch --quiet --create feature");
    commit_file(&project, "feature.ts");

    let (mut session, preparation) = start("Say hello", &folder);
    finish(&mut session, preparation);
    assert!(session.worktree().folder.join("feature.ts").exists());
    let problem = only_problem(&session);
    assert!(problem.contains("has checked out"), "{problem}");
}

#[test]
fn a_hook_that_fails_does_not_stop_the_session() {
    for (name, script, reason) in [
        ("loud", "#!/bin/sh\necho no pnpm >&2\nexit 3\n", "no pnpm"),
        ("silent", "#!/bin/sh\nexit 3\n", "code 3"),
    ] {
        let folder = Folder::new(name);
        commit_file(&folder.project(), "deliver.ts");
        add_hook(&folder.project(), "post-checkout", script);

        let (mut session, preparation) = start("Say hello", &folder);
        finish(&mut session, preparation);
        assert!(session.worktree().folder.join("deliver.ts").exists());
        let problem = only_problem(&session);
        assert!(problem.contains("hook failed"), "{problem}");
        assert!(problem.contains(reason), "{problem}");
    }
}

#[test]
fn one_that_was_cut_off_halfway_is_made_again() {
    let folder = Folder::new("cut-off");
    commit_file(&folder.project(), "deliver.ts");
    add_hook(&folder.project(), "post-checkout", KILLS_GIT_ONCE);

    let (mut session, preparation) = start("Say hello", &folder);
    let failed = fail(&mut session, preparation);
    assert_eq!(failed.undelivered.as_deref(), Some("Say hello"));
    let deliver = session.worktree().folder.join("deliver.ts");
    assert!(!deliver.exists());

    let preparation = send_again("Say hello", &mut session);
    finish(&mut session, preparation);
    assert!(deliver.exists());
}

#[test]
fn a_project_without_commits_can_get_one_and_try_again() {
    let folder = Folder::without_commits("no-commits");
    let (mut session, preparation) = start("Say hello", &folder);
    let failed = fail(&mut session, preparation);
    assert_eq!(failed.undelivered.as_deref(), Some("Say hello"));
    let [_, Entry::Failure(reason)] = session.state().entries() else {
        panic!("{:?}", session.state().entries());
    };
    assert!(reason.contains("no commits"), "{reason}");

    commit_file(&folder.project(), "deliver.ts");
    let preparation = send_again("Say hello", &mut session);
    finish(&mut session, preparation);
}

#[test]
fn stopping_does_not_wait_for_a_slow_remote() {
    let folder = Folder::new("slow");
    give_it_a_remote(&folder);
    let slow = folder.path().join("slow");
    write_program(&slow, SLOW);
    let program = format!("config remote.origin.uploadpack {}", slow.display());
    git(&folder.project(), &program);

    let started = folder.path().join("slow-started");
    stop_once_it_exists(&started, &folder);
}

#[test]
fn stopping_ends_a_slow_hook_and_all_it_started() {
    let folder = Folder::new("slow-hook");
    add_hook(&folder.project(), "post-checkout", STARTS_ANOTHER);
    let started = folder.project().join(".git/hooks/post-checkout-started");
    stop_once_it_exists(&started, &folder);

    let process = fs::read_to_string(&started).expect("the hook wrote it");
    let deadline = Instant::now() + PATIENCE;
    let is_running = || {
        let look = Command::new("kill").args(["-0", process.trim()]).output();
        look.expect("kill runs").status.success()
    };
    while is_running() {
        assert!(Instant::now() < deadline, "it is still running");
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn closing_while_it_is_made_hands_the_request_back() {
    let folder = Folder::new("closed-early");
    let (mut session, preparation) = start("Say hello", &folder);
    drop(session.close());
    let late = session.finish_preparing(preparation.run());
    let Began::Nothing(changed) = late else {
        panic!("it should not have started");
    };
    assert_eq!(changed.new_entries, 0);
    assert_eq!(changed.undelivered.as_deref(), Some("Say hello"));
    let expected = [request(1, "Say hello"), Entry::Stopped];
    assert_eq!(session.state().entries(), expected);
    assert!(session.is_resting());
}

fn stop_once_it_exists(started: &Path, folder: &Folder) {
    let (mut session, preparation) = start("Say hello", folder);
    let preparing = thread::Builder::new()
        .name("preparing".into())
        .spawn(|| {
            block_signals_as_the_apps_threads_do();
            preparation.run()
        })
        .expect("the thread starts");
    let deadline = Instant::now() + PATIENCE;
    while !started.exists() {
        assert!(Instant::now() < deadline, "it never started");
        thread::sleep(Duration::from_millis(5));
    }
    let asked = Instant::now();
    session.stop_turn();
    let prepared = preparing.join().expect("the thread finishes");
    assert!(asked.elapsed() < Duration::from_secs(10));

    let Began::Nothing(stopped) = session.finish_preparing(prepared) else {
        panic!("it should have stopped");
    };
    assert_eq!(stopped.undelivered.as_deref(), Some("Say hello"));
    let expected = [request(1, "Say hello"), Entry::Stopped];
    assert_eq!(session.state().entries(), expected);
    assert!(session.is_resting());
}

fn only_problem(session: &LiveSession) -> String {
    let problems: Vec<_> = session.problems().collect();
    assert_eq!(problems.len(), 1, "{problems:?}");
    problems[0].to_string()
}
