use super::*;
use session_model::{
    Action, AgentProcess, ChangeKind, Event, FileChange, Look, MemoryChange, Progress, Session,
    Step, StepResult, StepState, Target, Work,
};
use std::{env, fs, process};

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
        is_working: true,
        agent: None,
    };
    storage.change_session(
        id,
        Path::new("/elsewhere"),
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
fn the_last_session_is_the_newest_one_saved() {
    let file = File::new("last");
    let storage = file.open();
    let last = || storage.last_session().expect("it reads");
    assert_eq!(last(), None);

    let older = save(&storage, vec![request(1)]);
    let newer = storage.new_session();
    assert_eq!(last().map(|last| last.id), Some(older));

    let folder = PathBuf::from("/code/tram");
    storage.change_session(newer, &folder, unsaved(vec![request(1)]));
    storage.write().expect("the session is saved");
    assert_eq!(last(), Some(LastSession { id: newer, folder }));
}

#[test]
fn a_failed_write_is_tried_again_with_the_next_one() {
    let file = File::new("failed");
    let storage = file.open();
    storage.refuse_changes(true);
    let id = storage.new_session();
    storage.change_session(
        id,
        Path::new("/code"),
        unsaved(vec![request(1), request(2)]),
    );
    assert!(storage.write().is_err());
    assert!(!storage.has_written(id));

    storage.change_session(
        id,
        Path::new("/code"),
        Unsaved {
            entries: BTreeMap::from([(1, Entry::Stopped)]),
            ..Unsaved::default()
        },
    );
    storage.refuse_changes(false);
    storage.write().expect("the changes are saved");
    assert!(storage.has_written(id));
    let saved = storage.load(id).expect("the session loads");
    assert_eq!(saved.latest, [request(1), Entry::Stopped]);
}

#[test]
fn a_session_still_being_written_does_not_count_as_saved() {
    let file = File::new("being-written");
    let storage = file.open();
    let id = storage.new_session();
    storage.change_session(id, Path::new("/code"), unsaved(vec![request(1)]));
    let _changes = storage.unwritten().start_writing();
    assert!(!storage.has_written(id));
}

#[test]
fn only_one_app_uses_the_file_at_a_time() {
    let file = File::new("shared");
    let storage = file.open();
    assert!(matches!(Storage::open(&file.0), Err(StorageError::InUse)));
    drop(storage);
    file.open();
}

#[test]
fn only_an_agent_that_is_still_running_is_left_over() {
    let id = process::id();
    let now = platform::started_at(id).expect("this test is running");
    for (started_at, is_left_over) in [(now, true), (now - 1, false)] {
        let file = File::new(&format!("agent-from-{started_at}"));
        let storage = file.open();
        let mut saved = unsaved(vec![request(1)]);
        saved.progress.agent = Some(AgentProcess { id, started_at });
        storage.change_session(storage.new_session(), Path::new("/code"), saved);
        storage.write().expect("the session is saved");
        drop(storage);

        let opening = Storage::open(&file.0).expect("the file opens");
        assert_eq!(opening.has_leftover_agents(), is_left_over);
    }
}

#[test]
fn sessions_from_the_first_version_go_on() {
    let file = File::new("first-version");
    fs::create_dir_all(file.0.parent().expect("it is in a folder")).expect("it is writable");
    let connection = Connection::open(&file.0).expect("the file opens");
    connection
        .execute_batch(database::FIRST_TABLES)
        .expect("the tables are made");
    connection
        .execute_batch(
            "INSERT INTO session VALUES (1, x'2f63', 'agent-1', 1);
             INSERT INTO entry (session, position, kind, text, request_number)
             VALUES (1, 0, 'request', 'Message 1', 1);
             PRAGMA user_version = 1;",
        )
        .expect("the session is saved");
    drop(connection);

    for _ in 0..2 {
        let storage = file.open();
        let last = storage
            .last_session()
            .expect("it reads")
            .expect("it is there");
        assert_eq!(last.folder, Path::new("/c"));
        let saved = storage.load(last.id).expect("the session loads");
        assert_eq!(saved.latest, [request(1)]);
        let progress = Progress {
            resume_from: Some("agent-1".into()),
            is_working: true,
            agent: None,
        };
        assert_eq!(saved.progress, progress);
    }
}

#[test]
fn a_file_from_a_newer_version_is_left_alone() {
    let file = File::new("newer");
    file.open()
        .connection()
        .pragma_update(None, "user_version", 99)
        .expect("the version changes");
    for _ in 0..2 {
        assert!(matches!(
            Storage::open(&file.0),
            Err(StorageError::FromANewerVersion)
        ));
    }
}

#[test]
fn sessions_made_after_reopening_get_their_own_id() {
    let file = File::new("ids");
    let first = save(&file.open(), vec![request(1)]);
    assert!(file.open().new_session() > first);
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
    storage.change_session(id, Path::new("/code/ferry"), unsaved(entries));
    storage.write().expect("the session is saved");
    id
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
