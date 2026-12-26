use super::{EXECUTABLE, approvals, message_id, stream_json, tools::ProjectFolder};
use crate::{agent::Instruction, outbox::Outbox};
use session_model::Event;
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{ExitStatus, Stdio},
    sync::Arc,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncWriteExt, BufReader},
    process::{Child, ChildStderr, ChildStdin, ChildStdout, Command},
    sync::mpsc,
};

const ARGUMENTS: [&str; 11] = [
    "--print",
    "--input-format",
    "stream-json",
    "--output-format",
    "stream-json",
    "--verbose",
    "--include-partial-messages",
    "--permission-prompt-tool",
    "stdio",
    "--disallowed-tools",
    "AskUserQuestion",
];
const MOST_REFUSALS: usize = 8;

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
    instructions: mpsc::Receiver<Instruction>,
    mut outbox: Outbox,
) {
    let (mut process, input, output, complaints) = match start(&executable, &folder) {
        Ok(started) => started,
        Err(error) => {
            let reason = why_it_did_not_start(&error, &folder);
            outbox.put(Event::SessionEnded { reason });
            outbox.deliver().await;
            return;
        }
    };
    let (refusals, unsent_refusals) = mpsc::channel(MOST_REFUSALS);
    tokio::select! {
        biased;
        () = write_until_released(input, instructions, unsent_refusals) => {}
        () = read_until_ended(&mut process, output, complaints, &folder, &mut outbox, &refusals) => {}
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

async fn write_until_released(
    mut input: ChildStdin,
    mut instructions: mpsc::Receiver<Instruction>,
    mut refusals: mpsc::Receiver<String>,
) {
    loop {
        let line = tokio::select! {
            instruction = instructions.recv() => match instruction {
                Some(Instruction::Send(request)) => {
                    stream_json::user_message(&message_id::random(), &request)
                }
                Some(Instruction::Answer { approval, answer }) => {
                    approvals::answer(&approval, &answer)
                }
                Some(Instruction::StopTurn) => approvals::stop_turn(),
                None => return,
            },
            Some(request) = refusals.recv() => approvals::refusal(&request),
        };
        input.write_all(line.as_bytes()).await.ok();
    }
}

async fn read_until_ended(
    process: &mut RunningProcess,
    output: ChildStdout,
    complaints: ChildStderr,
    folder: &Path,
    outbox: &mut Outbox,
    refusals: &mpsc::Sender<String>,
) {
    let last_complaint = tokio::spawn(last_line(complaints));
    let real_folder = fs::canonicalize(folder).unwrap_or_else(|_| folder.to_owned());
    let folder = ProjectFolder::new(real_folder);
    let mut lines = BufReader::new(output).split(b'\n');
    let reason = loop {
        tokio::select! {
            () = outbox.deliver(), if !outbox.is_empty() => {}
            line = lines.next_segment(), if outbox.has_room() => match line {
                Ok(Some(line)) => {
                    let received = stream_json::receive(&String::from_utf8_lossy(&line), &folder);
                    received.events.into_iter().for_each(|event| outbox.put(event));
                    if let Some(request) = received.refused {
                        refusals.send(request).await.ok();
                    }
                }
                Ok(None) => {
                    if !outbox.is_empty() {
                        outbox.deliver().await;
                    }
                    let status = process.0.wait().await;
                    break why_it_ended(status, last_complaint.await.ok().flatten());
                }
                Err(error) => break format!("Marimba lost touch with Claude Code: {error}").into(),
            },
        }
    };
    outbox.put(Event::SessionEnded { reason });
    outbox.deliver().await;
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
    let status = status.map_or_else(|error| error.to_string(), |status| status.to_string());
    let reason = format!("Claude Code stopped unexpectedly ({status}).");
    match last_complaint {
        Some(complaint) => format!("{reason} Its last warning or error was: {complaint}").into(),
        None => reason.into(),
    }
}
