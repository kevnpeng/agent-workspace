use std::{
    io::{BufRead, BufReader},
    process::{Command, Stdio},
};

#[test]
fn a_terminated_process_can_clean_up() {
    let mut process = Command::new("sh")
        .args([
            "-c",
            "trap 'exit 7' TERM; echo ready; while :; do sleep 0.01; done",
        ])
        .stdout(Stdio::piped())
        .spawn()
        .expect("the shell starts");
    let mut output = BufReader::new(process.stdout.take().expect("the output is piped"));
    output
        .read_line(&mut String::new())
        .expect("the shell says it's ready");

    platform::terminate(process.id()).expect("the process is running");

    let status = process.wait().expect("the process stops");
    assert_eq!(status.code(), Some(7));
}
