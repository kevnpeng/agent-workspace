use super::{EXECUTABLE, stream_json};
use session_model::Event;
use std::{
    io,
    path::{Path, PathBuf},
    process::{ExitStatus, Stdio},
    sync::Arc,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncWriteExt, BufReader},
    process::{Child, ChildStderr, ChildStdin, ChildStdout, Command},
    sync::mpsc,
};

const ARGUMENTS: [&str; 8] = [
    "--print",
    "--input-format",
    "stream-json",
    "--output-format",
    "stream-json",
    "--verbose",
    "--permission-prompts",
    "none",
];

struct RunningProcess(Child);

impl Drop for RunningProcess {
    fn drop(&mut self) {
        if let Some(process_id) = self.0.id() {
            platform::terminate(process_id).ok();
        }
    }
}

pub async fn run(
    executable: PathBuf,
    folder: PathBuf,
    requests: mpsc::Receiver<Arc<str>>,
    events: mpsc::Sender<Event>,
) {
    let (mut process, input, output, complaints) = match start(&executable, &folder) {
        Ok(started) => started,
        Err(error) => {
            let reason = why_it_did_not_start(&error, &folder);
            events.send(Event::SessionEnded { reason }).await.ok();
            return;
        }
    };
    tokio::select! {
        biased;
        () = write_until_released(input, requests) => {}
        reason = read_until_ended(&mut process, output, complaints, &events) => {
            events.send(Event::SessionEnded { reason }).await.ok();
        }
    }
}

fn start(
    executable: &Path,
    folder: &Path,
) -> io::Result<(RunningProcess, ChildStdin, ChildStdout, ChildStderr)> {
    let mut process = Command::new(executable)
        .args(ARGUMENTS)
        .current_dir(folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let input = process.stdin.take().expect("the input is piped");
    let output = process.stdout.take().expect("the output is piped");
    let complaints = process.stderr.take().expect("the errors are piped");
    Ok((RunningProcess(process), input, output, complaints))
}

async fn write_until_released(mut input: ChildStdin, mut requests: mpsc::Receiver<Arc<str>>) {
    while let Some(request) = requests.recv().await {
        input
            .write_all(stream_json::user_message(&request).as_bytes())
            .await
            .ok();
    }
}

async fn read_until_ended(
    process: &mut RunningProcess,
    output: ChildStdout,
    complaints: ChildStderr,
    events: &mpsc::Sender<Event>,
) -> Arc<str> {
    let last_complaint = tokio::spawn(last_line(complaints));
    let mut lines = BufReader::new(output).lines();
    loop {
        match lines.next_line().await {
            Ok(Some(line)) => match stream_json::events(&line) {
                Ok(new_events) => {
                    for event in new_events {
                        events.send(event).await.ok();
                    }
                }
                Err(error) => {
                    return format!("Claude Code sent something Marimba can't read: {error}")
                        .into();
                }
            },
            Ok(None) => break,
            Err(error) => return format!("Marimba lost touch with Claude Code: {error}").into(),
        }
    }
    let status = process.0.wait().await;
    why_it_ended(status, last_complaint.await.ok().flatten())
}

async fn last_line(stream: impl AsyncRead + Unpin) -> Option<String> {
    let mut lines = BufReader::new(stream).split(b'\n');
    let mut last = None;
    while let Ok(Some(line)) = lines.next_segment().await {
        let line = String::from_utf8_lossy(&line).trim().to_owned();
        if !line.is_empty() {
            last = Some(line);
        }
    }
    last
}

fn why_it_did_not_start(error: &io::Error, folder: &Path) -> Arc<str> {
    if !folder.is_dir() {
        format!("The folder {} isn't there any more.", folder.display()).into()
    } else if error.kind() == io::ErrorKind::NotFound {
        format!(
            "Marimba couldn't find Claude Code. Install it, and check that `{EXECUTABLE}` runs in a terminal."
        )
        .into()
    } else {
        format!("Claude Code didn't start: {error}").into()
    }
}

fn why_it_ended(status: io::Result<ExitStatus>, last_complaint: Option<String>) -> Arc<str> {
    match (last_complaint, status) {
        (Some(complaint), _) => format!("Claude Code stopped: {complaint}").into(),
        (None, Ok(status)) => format!("Claude Code stopped unexpectedly ({status}).").into(),
        (None, Err(error)) => format!("Claude Code stopped unexpectedly ({error}).").into(),
    }
}
