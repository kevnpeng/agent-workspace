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
fn a_file_from_another_version_is_left_alone() {
    let file = File::new("another-version");
    let id = save(&file.open(), vec![request(1)]);
    let set_version = |version: i64| {
        let connection = Connection::open(&file.0).expect("the file opens");
        let current = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .expect("it has a version");
        connection
            .pragma_update(None, "user_version", version)
            .expect("the version changes");
        current
    };
    let current = set_version(99);
    for version in [99, 1] {
        set_version(version);
        assert!(matches!(
            Storage::open(&file.0),
            Err(StorageError::FromAnotherVersion)
        ));
    }
    set_version(current);
    let saved = file.open().load(id).expect("the session loads");
    assert_eq!(saved.latest, [request(1)]);
}

#[test]
fn sessions_made_after_reopening_get_their_own_id() {
    let file = File::new("ids");
    let first = save(&file.open(), vec![request(1)]);
    assert!(file.open().new_session() > first);
}
