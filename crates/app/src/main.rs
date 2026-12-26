mod launch;

use platform::folder;
use providers::Provider;
use std::{env, process};

const SESSIONS: &str = "sessions.sqlite";

fn main() {
    let opened = launch::folder(env::args_os().skip(1)).unwrap_or_else(|problem| {
        eprintln!("{problem}");
        process::exit(1);
    });
    let Some(data) = folder::app_data() else {
        eprintln!("Couldn't find your home folder.");
        process::exit(1);
    };
    let provider = Provider::installed().unwrap_or_else(|error| {
        eprintln!("Couldn't start the thread that talks to agents: {error}");
        process::exit(1);
    });
    gpui_kit::application().run(move |cx| app::start(cx, provider, data.join(SESSIONS), opened));
}
