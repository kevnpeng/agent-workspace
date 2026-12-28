use super::*;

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
        change(&storage, storage.new_session(), saved);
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
            "INSERT INTO session VALUES (1, x'2f63', 'agent-1', 1), (2, x'2f63', 'agent-2', 0);
             INSERT INTO entry (session, position, kind, text, request_number)
             VALUES (1, 0, 'request', 'Message 1', 1), (2, 0, 'request', 'Message 1', 1);
             PRAGMA user_version = 1;",
        )
        .expect("the session is saved");
    drop(connection);

    for _ in 0..2 {
        let storage = file.open();
        let sessions = storage.sessions().expect("they are listed");
        let [session, newer] = &sessions[..] else {
            panic!("{sessions:?}");
        };
        assert_eq!(*session.folder, *Path::new("/c"));
        assert_eq!(&*session.title, "Message 1");
        assert!(session.last_message > UNIX_EPOCH);
        assert!(session.last_message < newer.last_message);
        assert_eq!(session.activity, Activity::NeedsReview);
        assert_eq!(newer.activity, Activity::Quiet);
        let layout = storage.layout().expect("it reads");
        assert_eq!(layout.open_session, Some(newer.id));
        let saved = storage.load(session.id).expect("the session loads");
        assert_eq!(saved.latest, [request(1)]);
        let progress = Progress {
            resume_from: Some("agent-1".into()),
            activity: SavedActivity::Working,
            agent: None,
        };
        assert_eq!(saved.progress, progress);
    }
}

#[test]
fn an_unknown_activity_counts_as_damage() {
    let file = File::new("unknown-activity");
    let storage = file.open();
    let id = save(&storage, vec![request(1)]);
    storage
        .connection()
        .execute("UPDATE session SET activity = 'resting'", [])
        .expect("the session changes");
    assert!(matches!(storage.load(id), Err(StorageError::Damaged(_))));
    assert!(matches!(storage.sessions(), Err(StorageError::Damaged(_))));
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
