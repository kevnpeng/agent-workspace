use super::*;
use agent_core::{Storage, Worktree};
use std::{env, fs, process};

#[test]
fn projects_and_sessions_are_ordered_by_the_last_message() {
    let ids = ids("order");
    let mut list = list(&[
        (ids[0], "/code/ferry-web", 10),
        (ids[1], "/code/ferry-api", 30),
        (ids[2], "/code/ferry-web", 20),
        (ids[3], "/code/ferry-web", 20),
    ]);
    assert_eq!(rows(&list), ["ferry-api", "1", "ferry-web", "3", "2", "0"]);

    let rows_of = ids.map(|id| list.row_of(id).expect("it is listed"));
    assert_eq!(rows_of, [5, 1, 4, 3]);

    let newer = session(ids[0], "/code/ferry-web", 40, Activity::Working);
    assert!(list.update(newer.clone()));
    assert!(!list.update(newer));
    assert_eq!(rows(&list), ["ferry-web", "0", "3", "2", "ferry-api", "1"]);
}

#[test]
fn projects_with_the_same_name_also_show_what_they_are_in() {
    let ids = ids("names");
    let list = list(&[
        (ids[0], "/work/api", 30),
        (ids[1], "/home/api", 20),
        (ids[2], "/home/web", 10),
        (ids[3], "/", 5),
    ]);
    assert_eq!(
        rows(&list),
        ["work/api", "0", "home/api", "1", "web", "2", "/", "3"]
    );
}

#[test]
fn projects_show_as_much_of_their_path_as_it_takes_to_tell_them_apart() {
    let ids = ids("paths");
    let list = list(&[
        (ids[0], "/work/client-a/app/api", 30),
        (ids[1], "/work/client-b/app/api", 20),
        (ids[2], "/app/api", 10),
        (ids[3], "/api", 5),
    ]);
    assert_eq!(
        rows(&list),
        [
            "client-a/app/api",
            "0",
            "client-b/app/api",
            "1",
            "/app/api",
            "2",
            "/api",
            "3"
        ]
    );
}

#[test]
fn moving_to_the_next_session_goes_round() {
    let ids = ids("next");
    let list = list(&[(ids[0], "/a", 30), (ids[1], "/b", 20), (ids[2], "/a", 10)]);
    assert_eq!(list.after(Some(ids[0])), Some(ids[2]));
    assert_eq!(list.after(Some(ids[1])), Some(ids[0]));
    assert_eq!(list.before(Some(ids[0])), Some(ids[1]));
    assert_eq!(list.after(None), Some(ids[0]));
    let empty = SessionList::new(Vec::new());
    assert_eq!(empty.after(None), None);
    assert_eq!(empty.before(None), None);
    assert_eq!(empty.row_of(ids[0]), None);
}

#[test]
fn only_other_sessions_ask_for_the_user() {
    let ids = ids("needs");
    let mut list = list(&[(ids[0], "/a", 30), (ids[1], "/a", 20)]);
    for (activity, needs_user) in [
        (Activity::NeedsApproval, true),
        (Activity::NeedsReview, true),
        (Activity::Failed { needs_review: true }, true),
        (
            Activity::Failed {
                needs_review: false,
            },
            false,
        ),
        (Activity::Working, false),
        (Activity::Quiet, false),
    ] {
        list.update(session(ids[1], "/a", 20, activity));
        assert_eq!(list.needs_user_besides(Some(ids[0])), needs_user);
        assert!(!list.needs_user_besides(Some(ids[1])));
        assert_eq!(list.needs_user_besides(None), needs_user);
    }
}

#[test]
fn times_are_short_and_whole() {
    for (seconds, expected) in [
        (0, "now"),
        (59, "now"),
        (60, "1 min"),
        (59 * 60 + 59, "59 min"),
        (60 * 60, "1 hour"),
        (2 * 60 * 60, "2 hours"),
        (24 * 60 * 60 - 1, "23 hours"),
        (24 * 60 * 60, "1 day"),
        (400 * 24 * 60 * 60, "400 days"),
    ] {
        assert_eq!(how_long(Duration::from_secs(seconds)), expected);
    }
}

fn ids(name: &str) -> [SessionId; 4] {
    let folder = env::temp_dir().join(format!("marimba-list-{}-{name}", process::id()));
    let opening = Storage::open(&folder.join("sessions.sqlite")).expect("the file opens");
    let storage = opening.end_leftover_agents().expect("no agent is left");
    let ids = [(); 4].map(|()| storage.new_session());
    drop(storage);
    fs::remove_dir_all(folder).ok();
    ids
}

fn list(sessions: &[(SessionId, &str, u64)]) -> SessionList {
    let titled = sessions
        .iter()
        .enumerate()
        .map(|(position, (id, project, time))| SessionSummary {
            title: position.to_string().into(),
            ..session(*id, project, *time, Activity::Quiet)
        });
    SessionList::new(titled.collect())
}

fn session(id: SessionId, project: &str, time: u64, activity: Activity) -> SessionSummary {
    SessionSummary {
        id,
        worktree: Worktree {
            project: Project::saved(Path::new(project).into()),
            folder: Path::new("/tree").into(),
        },
        title: "0".into(),
        last_message: SystemTime::UNIX_EPOCH + Duration::from_secs(time),
        activity,
    }
}

fn rows(list: &SessionList) -> Vec<String> {
    list.rows()
        .map(|row| match row {
            Row::Project(project) => list.label(project).to_string(),
            Row::Session(session) => session.title.to_string(),
        })
        .collect()
}
