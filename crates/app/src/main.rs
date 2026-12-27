mod launch;

use providers::Provider;
use std::{env, process};

fn main() {
    let folder = launch::folder(env::args_os().skip(1)).unwrap_or_else(|problem| {
        eprintln!("{problem}");
        process::exit(1);
    });
    let provider = Provider::installed().unwrap_or_else(|error| {
        eprintln!("Couldn't start the thread that talks to agents: {error}");
        process::exit(1);
    });
    gpui_kit::application().run(|cx| app::start(cx, provider, folder));
}
