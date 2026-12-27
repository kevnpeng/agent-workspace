mod cleaning;
mod fields;
mod player;
mod recorder;
mod scripted_api;
mod sessions;

use player::Session;
use std::{collections::BTreeSet, fs, thread};

#[test]
fn recorded_sessions_show_what_happened() {
    side_by_side(|session| {
        let shown = recorder::replay(session).expect("the recording is readable");
        assert_eq!(shown, session.expected, "{}", session.name);
    });
}

#[test]
#[ignore = "it runs the installed CLI and replaces the recordings"]
fn record() {
    let recordings = side_by_side(|session| {
        let recording = recorder::record(session).expect("the workspace is writable");
        (recorder::saved(session.name), recording)
    });
    let earlier_fields = fields_of(
        recordings
            .iter()
            .filter_map(|(saved, _)| fs::read_to_string(saved).ok()),
    );
    let fields = fields_of(recordings.iter().map(|(_, recording)| &recording.text));
    for field in earlier_fields.difference(&fields) {
        println!("gone  {field}");
    }
    for field in fields.difference(&earlier_fields) {
        println!("new   {field}");
    }
    let problems: Vec<_> = recordings
        .iter()
        .filter_map(|(_, recording)| recording.problem.as_deref())
        .collect();
    assert!(
        problems.is_empty(),
        "nothing was saved:\n{}",
        problems.join("\n")
    );
    for (saved, recording) in recordings {
        let earlier = fs::read_to_string(&saved).unwrap_or_default();
        if !same_apart_from_order(&earlier, &recording.text) {
            fs::write(saved, recording.text).expect("the repository is writable");
        }
    }
}

fn side_by_side<T: Send>(run: impl Fn(&Session) -> T + Sync) -> Vec<T> {
    thread::scope(|scope| {
        let run = &run;
        let sessions: Vec<_> = sessions::all()
            .into_iter()
            .map(|session| {
                thread::Builder::new()
                    .name(session.name.into())
                    .spawn_scoped(scope, move || run(&session))
                    .expect("the thread starts")
            })
            .collect();
        sessions
            .into_iter()
            .map(|session| session.join().expect("every session succeeds"))
            .collect()
    })
}

fn same_apart_from_order(earlier: &str, recording: &str) -> bool {
    let sorted = |text: &str| {
        let mut lines: Vec<_> = text.lines().map(str::to_owned).collect();
        lines.sort_unstable();
        lines
    };
    sorted(earlier) == sorted(recording)
}

fn fields_of(recordings: impl Iterator<Item = impl AsRef<str>>) -> BTreeSet<String> {
    recordings
        .flat_map(|recording| fields::fields(recording.as_ref()))
        .collect()
}
