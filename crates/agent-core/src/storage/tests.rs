mod opening_a_saved_file;

use super::*;
use crate::Project;
use session_model::{
    Action, AgentProcess, ChangeKind, Event, FileChange, Look, MemoryChange, Progress,
    SavedActivity, Session, Step, StepResult, StepState, Target, Work,
};
use std::{
    env, fs,
    path::PathBuf,
    process,
    time::{Duration, UNIX_EPOCH},
};

struct File(PathBuf);

impl File {
    fn new(name: &str) -> Self {
        let folder = env::temp_dir().join(format!("marimba-storage-{}-{name}", process::id()));
        Self(folder.join("sessions.sqlite"))
    }

    fn open(&self) -> Storage {
        let opening = Storage::open(&self.0).expect("the file opens");
        opening.end_leftover_agents().expect("no agent is left")
    }
}

impl Drop for File {
    fn drop(&mut self) {
        let folder = self.0.parent().expect("the file is in a folder");
        fs::remove_dir_all(folder).ok();
    }
}

#[test]
fn every_kind_of_entry_comes_back_as_it_was() {
    let file = |name: &str| Target::File(name.into());
    let pattern = |text: &str| Target::Pattern(text.into());
    let changed = |kind| {
        StepResult::Changed(FileChange {
            file: "redirected (1).ts".into(),
            kind,
            added: 3,
            removed: 1,
        })
    };
    let entries = vec![
        request(1),
        Entry::Reply("".into()),
        Entry::Reply("line\nof 'text' \u{1f3b5}".into()),
        Entry::Look(Look::restore([
            (file("b.ts"), StepResult::Failed),
            (pattern("b.ts"), StepResult::Unknown),
            (file("a.ts"), StepResult::Denied),
            (file("b.ts"), StepResult::Done),
            (pattern("TODO"), StepResult::Stopped),
        ])),
        step(Work::Write("a".into()), changed(ChangeKind::Created)),
        step(Work::Edit("a".into()), changed(ChangeKind::Edited)),
        step(Work::Edit("a".into()), StepResult::Done),
        step(Work::Write("a".into()), StepResult::Failed),
        step(Work::Run("a".into()), StepResult::Denied),
        step(Work::Delegate("a".into()), StepResult::Stopped),
        step(Work::Fetch("a".into()), StepResult::Unknown),
        step(Work::UseTool("a".into()), StepResult::Done),
        Entry::MemoryChange(MemoryChange::Cleared),
        Entry::MemoryChange(MemoryChange::Compacted),
        Entry::Failure("It stopped.".into()),
        Entry::Blocked(Some("Tickets only please".into())),
        Entry::Blocked(None),
        Entry::Stopped,
        Entry::CutOff,
    ];
    let file = File::new("kinds");
    let id = save(&file.open(), entries.clone());

    let saved = file.open().load(id).expect("the session loads");
    assert_eq!(saved.latest, entries);
    assert_eq!((saved.requests, saved.first_loaded), (1, 0));
}

#[test]
fn work_that_was_still_going_comes_back_with_an_unknown_result() {
    let command = Work::Run("npm start".into());
    let unfinished = |state| {
        Entry::Step(Step {
            work: command.clone(),
            state,
        })
    };
    let mut session = Session::start("one".into());
    session.apply(Event::StepStarted {
        id: "a".into(),
        action: Action::Look(Target::File("a.ts".into())),
    });
    let running_look = session.entries()[1].clone();
    let file = File::new("unfinished");
    let id = save(
        &file.open(),
        vec![
            unfinished(StepState::Running),
            unfinished(StepState::Waiting),
            running_look,
            Entry::Writing("Once upon".into()),
        ],
    );
    let unknown = step(command.clone(), StepResult::Unknown);
    let unknown_look = Look::restore([(Target::File("a.ts".into()), StepResult::Unknown)]);
    assert_eq!(
        file.open().load(id).expect("the session loads").latest,
        [
            unknown.clone(),
            unknown,
            Entry::Look(unknown_look),
            Entry::Reply("Once upon".into())
        ]
    );
}

#[test]
fn a_look_that_changed_a_file_still_loads() {
    let mut session = Session::start("one".into());
    session.apply(Event::StepStarted {
        id: "a".into(),
        action: Action::Look(Target::File("a.ts".into())),
    });
    session.apply(Event::StepEnded {
        id: "a".into(),
        result: StepResult::Changed(FileChange {
            file: "a.ts".into(),
            kind: ChangeKind::Edited,
            added: 1,
            removed: 1,
        }),
    });
    let file = File::new("changing-look");
    let id = save(&file.open(), session.entries().to_vec());
    let look = Look::restore([(Target::File("a.ts".into()), StepResult::Done)]);
    let saved = file.open().load(id).expect("the session loads");
    assert_eq!(saved.latest[1], Entry::Look(look));
}

#[test]
fn a_changed_entry_replaces_the_earlier_one() {
    let file = File::new("changed");
    let storage = file.open();
    let look = |files: &[&str]| {
        let tries = files
            .iter()
            .map(|file| (Target::File((*file).into()), StepResult::Done));
        Entry::Look(Look::restore(tries))
    };
    let id = save(&storage, vec![request(1), look(&["a", "b"])]);
    let newer = look(&["a", "b", "c"]);
    let progress = Progress {
        resume_from: Some("agent-1".into()),
        activity: SavedActivity::Working,
        agent: Some(AgentProcess {
            id: 7,
            started_at: 70,
        }),
    };
    change(
        &storage,
        id,
        Unsaved {
            progress: progress.clone(),
            entries: BTreeMap::from([(1, newer.clone()), (2, Entry::Stopped)]),
        },
    );
    storage.write().expect("the change is saved");

    let saved = storage.load(id).expect("the session loads");
    assert_eq!(saved.latest, [request(1), newer, Entry::Stopped]);
    assert_eq!(saved.progress, progress);
}

#[test]
fn a_long_session_loads_a_part_at_a_time() {
    let file = File::new("long");
    let storage = file.open();
    let entries: Vec<_> = (1..=250).map(request).collect();
    let id = save(&storage, entries.clone());

    let saved = storage.load(id).expect("the session loads");
    assert_eq!((saved.first_loaded, saved.requests), (150, 250));
    assert_eq!(saved.latest, entries[150..]);
    let older = |before| storage.load_older(id, before).expect("older entries load");
    assert_eq!(older(150), entries[50..150]);
    assert_eq!(older(50), entries[..50]);
    assert_eq!(older(0), []);
}

#[test]
fn every_session_is_listed_with_its_first_line() {
    let file = File::new("listed");
    let storage = file.open();
    let worktree = Worktree {
        project: Project::saved(Path::new("/code/tram").into()),
        folder: Path::new("/trees/tram/one").into(),
    };
    let last_message = UNIX_EPOCH + Duration::from_millis(1_798_000_000_123);
    let long = "\u{e9}".repeat(LONGEST_TITLE + 1);
    let expected = [
        (
            "Fix it\nplease",
            "Fix it",
            SavedActivity::Quiet,
            Activity::Quiet,
        ),
        (
            &long,
            &*"\u{e9}".repeat(LONGEST_TITLE),
            SavedActivity::Quiet,
            Activity::Quiet,
        ),
        (
            "Try it",
            "Try it",
            SavedActivity::NeedsReview,
            Activity::NeedsReview,
        ),
        (
            "Run it",
            "Run it",
            SavedActivity::Working,
            Activity::NeedsReview,
        ),
    ]
    .map(|(message, title, activity, listed_as)| {
        let id = storage.new_session();
        let mut session = unsaved(vec![Entry::Request {
            number: 1,
            text: message.into(),
        }]);
        session.progress.activity = activity;
        storage.change_session(id, worktree.clone(), last_message, session);
        SessionSummary {
            id,
            worktree: worktree.clone(),
            title: title.into(),
            last_message,
            activity: listed_as,
        }
    });
    storage.write().expect("the sessions are saved");
    assert_eq!(storage.sessions().expect("they are listed"), expected);
}

#[test]
fn a_session_that_ended_in_a_failure_is_listed_as_failed() {
    let file = File::new("listed-failures");
    let storage = file.open();
    let failure = || Entry::Failure("It stopped.".into());
    let listed = [
        (vec![request(1), failure()], SavedActivity::NeedsReview),
        (vec![request(1), failure()], SavedActivity::Quiet),
        (
            vec![request(1), failure(), request(2)],
            SavedActivity::Quiet,
        ),
        (
            vec![request(1), Entry::Blocked(None)],
            SavedActivity::NeedsReview,
        ),
    ]
    .map(|(entries, activity)| {
        let id = storage.new_session();
        let mut session = unsaved(entries);
        session.progress.activity = activity;
        change(&storage, id, session);
        storage.write().expect("the session is saved");
        let sessions = storage.sessions().expect("they are listed");
        let summary = sessions.into_iter().find(|summary| summary.id == id);
        summary.expect("it is listed").activity
    });
    assert_eq!(
        listed,
        [
            Activity::Failed { needs_review: true },
            Activity::Failed {
                needs_review: false
            },
            Activity::Quiet,
            Activity::NeedsReview,
        ]
    );
}

#[test]
fn the_layout_is_remembered() {
    let file = File::new("layout");
    let storage = file.open();
    let at_first = Layout {
        open_session: None,
        sessions_are_hidden: false,
    };
    assert_eq!(storage.layout().expect("it reads"), at_first);
    let layout = Layout {
        open_session: Some(save(&storage, vec![request(1)])),
        sessions_are_hidden: true,
    };
    storage.change_layout(layout);
    storage.refuse_changes(true);
    assert!(storage.write().is_err());
    assert!(!storage.has_written_everything());
    storage.refuse_changes(false);
    storage.write().expect("the layout is saved");
    assert!(storage.has_written_everything());
    assert_eq!(storage.layout().expect("it reads"), layout);
}

#[test]
fn a_failed_write_is_tried_again_with_the_next_one() {
    let file = File::new("failed");
    let storage = file.open();
    storage.refuse_changes(true);
    let id = storage.new_session();
    change(&storage, id, unsaved(vec![request(1), request(2)]));
    assert!(storage.write().is_err());
    assert!(!storage.has_written(id));

    let later = UNIX_EPOCH + Duration::from_secs(60);
    let newer = Unsaved {
        entries: BTreeMap::from([(1, Entry::Stopped)]),
        ..Unsaved::default()
    };
    storage.change_session(id, ferry(), later, newer);
    storage.refuse_changes(false);
    storage.write().expect("the changes are saved");
    assert!(storage.has_written(id));
    let saved = storage.load(id).expect("the session loads");
    assert_eq!(saved.latest, [request(1), Entry::Stopped]);
    let listed = storage.sessions().expect("it is listed");
    assert_eq!(listed[0].last_message, later);
}

#[test]
fn a_session_still_being_written_does_not_count_as_saved() {
    let file = File::new("being-written");
    let storage = file.open();
    let id = storage.new_session();
    change(&storage, id, unsaved(vec![request(1)]));
    let _changes = storage.unwritten().start_writing();
    assert!(!storage.has_written(id));
}

impl Storage {
    fn refuse_changes(&self, refuse: bool) {
        self.connection()
            .pragma_update(None, "query_only", refuse)
            .expect("the setting changes");
    }
}

fn save(storage: &Storage, entries: Vec<Entry>) -> SessionId {
    let id = storage.new_session();
    change(storage, id, unsaved(entries));
    storage.write().expect("the session is saved");
    id
}

fn change(storage: &Storage, id: SessionId, unsaved: Unsaved) {
    storage.change_session(id, ferry(), UNIX_EPOCH, unsaved);
}

fn ferry() -> Worktree {
    Worktree {
        project: Project::saved(Path::new("/code/ferry").into()),
        folder: Path::new("/trees/ferry/one").into(),
    }
}

fn unsaved(entries: Vec<Entry>) -> Unsaved {
    Unsaved {
        progress: Progress::default(),
        entries: entries.into_iter().enumerate().collect(),
    }
}

fn request(number: usize) -> Entry {
    Entry::Request {
        number,
        text: format!("Message {number}").into(),
    }
}

fn step(work: Work, result: StepResult) -> Entry {
    Entry::Step(Step {
        work,
        state: StepState::Ended(result),
    })
}
