use super::{
    EXECUTABLE, arguments::arguments, message_id, outgoing, stream_json, tools::ProjectFolder,
};
use crate::{
    agent::{Connection, Instruction},
    outbox::Outbox,
    provider::Launch,
};
use session_model::{AgentProcess, Event};
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{ExitStatus, Stdio},
    sync::Arc,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader},
    process::{Child, ChildStderr, ChildStdin, ChildStdout, Command},
    sync::{Notify, mpsc},
};

const CARRY_ON: &str = "Send another message to carry on.";
const MOST_REFUSALS: usize = 8;

struct RunningProcess(Child);

impl RunningProcess {
    fn identity(&self) -> Option<AgentProcess> {
        let id = self.0.id()?;
        let started_at = platform::started_at(id)?;
        Some(AgentProcess { id, started_at })
    }
}

impl Drop for RunningProcess {
    fn drop(&mut self) {
        if let Some(process_id) = self.0.id() {
            platform::terminate(process_id).ok();
        }
    }
}

pub async fn run(executable: PathBuf, launch: Launch, connection: Connection) {
    let Connection {
        instructions,
        stop_turn,
        mut outbox,
    } = connection;
    let folder = &launch.folder;
    let arguments = arguments(launch.resume_from.as_deref(), &launch.allowed);
    let (mut process, input, output, complaints) = match start(&executable, folder, &arguments) {
        Ok(started) => started,
        Err(error) => {
            let reason = why_it_did_not_start(&error, folder);
            outbox.put(Event::AgentStopped { reason });
            outbox.deliver().await;
            return;
        }
    };
    if let Some(process) = process.identity() {
        outbox.put(Event::AgentStarted(process));
    }
    let (refusals, unsent_refusals) = mpsc::channel(MOST_REFUSALS);
    tokio::select! {
        biased;
        () = write_until_released(input, instructions, &stop_turn, unsent_refusals) => {}
        () = read_until_ended(&mut process, output, complaints, folder, &mut outbox, &refusals) => {}
    }
}

fn start(
    executable: &Path,
    folder: &Path,
    arguments: &[String],
) -> io::Result<(RunningProcess, ChildStdin, ChildStdout, ChildStderr)> {
    let mut process = Command::new(executable)
        .args(arguments)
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
    mut input: impl AsyncWrite + Unpin,
    mut instructions: mpsc::Receiver<Instruction>,
    stop: &Notify,
    mut refusals: mpsc::Receiver<String>,
) {
    loop {
        let line = tokio::select! {
            biased;
            instruction = instructions.recv() => match instruction {
                Some(Instruction::Send(request)) => {
                    outgoing::user_message(&message_id::random(), &request)
                }
                Some(Instruction::Answer { approval, answer }) => {
                    outgoing::answer(&approval, answer)
                }
                None => return,
            },
            Some(request) = refusals.recv() => outgoing::refusal(&request),
            () = stop.notified() => outgoing::stop_turn(),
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
    outbox.put(Event::AgentStopped { reason });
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
        Some(complaint) => format!("{reason} It last said: {complaint}\n{CARRY_ON}").into(),
        None => format!("{reason} {CARRY_ON}").into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent;
    use tokio::{
        io::{AsyncReadExt, duplex},
        task::yield_now,
    };

    const MORE_THAN_IS_SENT: usize = 64 * 1024;

    #[tokio::test]
    async fn stopping_works_when_no_more_messages_fit_and_goes_out_after_them() {
        let (input, mut sent) = duplex(MORE_THAN_IS_SENT);
        let (_refusals, unsent_refusals) = mpsc::channel(1);
        let (agent, _events) = agent::connect("Hello".into(), |connection| {
            let Connection {
                instructions,
                stop_turn,
                ..
            } = connection;
            tokio::spawn(async move {
                write_until_released(input, instructions, &stop_turn, unsent_refusals).await;
            })
        });
        let mut messages = 1;
        while let Some(line) = agent.free_line() {
            line.send("Hello".into());
            messages += 1;
        }
        agent.stop_turn();
        yield_now().await;
        agent.stop().await;

        let mut text = String::new();
        sent.read_to_string(&mut text).await.expect("it is text");
        let lines: Vec<_> = text.lines().collect();
        let (last, earlier) = lines.split_last().expect("something is sent");
        assert!(last.contains("interrupt"), "{text}");
        assert_eq!(earlier.len(), messages);
        assert!(earlier.iter().all(|line| line.contains("Hello")), "{text}");
    }
}
