use super::{GitError, Stop, command::work};
use std::{
    process::Command,
    time::{Duration, Instant},
};

const SOON: Duration = Duration::from_millis(50);
const LONG: Duration = Duration::from_secs(20);

#[test]
fn a_slow_one_is_ended_when_its_time_is_up() {
    let started = Instant::now();
    let ended = work(&mut shell("sleep 60"), Some(SOON), &Stop::default());
    assert!(matches!(ended, Err(GitError::TookTooLong)), "{ended:?}");
    assert!(started.elapsed() < LONG);
}

#[test]
fn asking_it_to_stop_ends_it_without_anyone_watching() {
    let stop = Stop::default();
    let mut running = stop.start(&mut shell("sleep 60")).expect("it starts");
    let asked = Instant::now();
    stop.ask();
    let ended = running.wait().expect("it is our process");
    assert!(!ended.success());
    assert!(asked.elapsed() < LONG);
    let next = stop.start(&mut shell("true"));
    assert!(matches!(next, Err(GitError::Stopped)), "{next:?}");
}

#[test]
fn a_chatty_one_finishes() {
    let chatty = "head -c 300000 /dev/zero | tr '\\0' x >&2";
    let ended = work(&mut shell(chatty), Some(LONG), &Stop::default());
    assert!(ended.is_ok(), "{ended:?}");
}

#[test]
fn one_that_leaves_something_running_finishes() {
    let started = Instant::now();
    let ended = work(&mut shell("sleep 21 &"), None, &Stop::default());
    assert!(ended.is_ok(), "{ended:?}");
    assert!(started.elapsed() < LONG);
}

fn shell(script: &str) -> Command {
    let mut shell = Command::new("sh");
    shell.args(["-c", script]);
    shell
}
