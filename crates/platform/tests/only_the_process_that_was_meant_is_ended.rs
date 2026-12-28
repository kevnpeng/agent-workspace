use std::{
    process::{Child, Command, ExitStatus},
    time::{Duration, Instant},
};

const PATIENCE: Duration = Duration::from_secs(10);

#[test]
fn a_process_that_started_at_another_time_is_left_alone() {
    let mut process = wait_a_minute();
    let started = platform::started_at(process.id()).expect("it is running");

    end(process.id(), started - 1);
    assert_eq!(status(&mut process), None);

    end(process.id(), started);
    assert!(status(&mut process).is_some_and(|status| !status.success()));
    end(process.id(), started);
}

#[test]
fn processes_started_one_after_the_other_can_be_told_apart() {
    let mut processes = [wait_a_minute(), wait_a_minute()];
    let [first, second] = processes.each_ref().map(|process| {
        let started = platform::started_at(process.id());
        assert_eq!(platform::started_at(process.id()), started);
        started.expect("it is running")
    });
    assert!(first < second);
    for process in &mut processes {
        process.kill().expect("it is running");
        process.wait().expect("it ends");
        assert_eq!(platform::started_at(process.id()), None);
    }
}

fn end(process_id: u32, started: u64) {
    platform::ask_to_end(process_id, started);
    platform::wait_for_end(process_id, started, Instant::now() + PATIENCE).expect("it is gone");
}

fn wait_a_minute() -> Child {
    let process = Command::new("sleep").arg("60").spawn();
    process.expect("sleep runs")
}

fn status(process: &mut Child) -> Option<ExitStatus> {
    process.try_wait().expect("it is our process")
}
