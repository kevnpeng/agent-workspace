use crate::scripted_api::Conversation;
use providers::{Agent, Provider};
use session_model::{Answer, Event};
use std::{
    fs, io,
    path::Path,
    thread,
    time::{Duration, Instant},
};
use tokio::{runtime::Builder, time::timeout};

const PATIENCE: Duration = Duration::from_secs(20);

pub struct Session {
    pub name: &'static str,
    pub request: &'static str,
    pub conversations: Vec<Conversation>,
    pub responses: Vec<(Cue, Response)>,
    pub expected: Vec<Event>,
}

pub enum Cue {
    Writing,
    Asked(&'static str),
    TurnEnded,
}

pub enum Response {
    Answer(Answer),
    StopTurn,
    StopTurnOnceCreated(&'static str),
    CreateFile(&'static str),
}

impl Session {
    pub fn is_finished(&self, seen: &[Event]) -> bool {
        turns_ended(seen) >= turns_ended(&self.expected)
    }

    pub fn create_what_it_waits_for(&self, project: &Path) -> io::Result<()> {
        for (_, response) in &self.responses {
            if let Response::StopTurnOnceCreated(name) = response {
                fs::write(project.join(name), "")?;
            }
        }
        Ok(())
    }
}

pub fn play(session: &Session, executable: &Path, project: &Path) -> Vec<Event> {
    let provider = Provider::at(executable.to_owned()).expect("the agent thread starts");
    let (agent, mut events) = provider.start(project.to_owned(), session.request.into());
    let runtime = Builder::new_current_thread()
        .enable_time()
        .build()
        .expect("the timer starts");
    let mut seen = Vec::new();
    runtime.block_on(async {
        let turns = timeout(PATIENCE, async {
            while !session.is_finished(&seen) {
                let Some(batch) = events.next().await else {
                    break;
                };
                for event in batch {
                    respond(session, &event, &agent, project);
                    add(event, &mut seen);
                }
            }
        });
        turns.await.ok();
        agent.stop().await;
    });
    seen
}

fn respond(session: &Session, event: &Event, agent: &Agent, project: &Path) {
    let responses = session.responses.iter().filter(|(cue, _)| cue.is(event));
    for (_, response) in responses {
        match response {
            Response::Answer(answer) => {
                let Event::ApprovalRequested(approval) = event else {
                    panic!("{}: {event:?} can't be answered", session.name);
                };
                let line = agent.free_line().expect("few answers are waiting");
                line.answer(approval.clone(), *answer);
            }
            Response::StopTurn => agent.stop_turn(),
            Response::StopTurnOnceCreated(name) => {
                wait_for(&project.join(name), session.name);
                agent.stop_turn();
            }
            Response::CreateFile(name) => {
                fs::write(project.join(name), "").expect("the project is writable");
            }
        }
    }
}

pub fn wait_for(file: &Path, session: &str) {
    let deadline = Instant::now() + PATIENCE;
    while !file.exists() {
        assert!(
            Instant::now() < deadline,
            "{session}: {} wasn't created",
            file.display()
        );
        thread::sleep(Duration::from_millis(5));
    }
}

impl Cue {
    fn is(&self, event: &Event) -> bool {
        match self {
            Self::Writing => matches!(event, Event::Writing(_)),
            Self::Asked(step) => {
                matches!(event, Event::ApprovalRequested(approval) if &*approval.step == *step)
            }
            Self::TurnEnded => matches!(event, Event::TurnEnded { .. }),
        }
    }
}

fn turns_ended(events: &[Event]) -> usize {
    events
        .iter()
        .filter(|event| matches!(event, Event::TurnEnded { .. }))
        .count()
}

fn add(event: Event, seen: &mut Vec<Event>) {
    if let Event::Writing(text) = &event
        && let Some(Event::Writing(earlier_text)) = seen.last_mut()
    {
        earlier_text.push_str(text);
    } else {
        seen.push(event);
    }
}
