use providers::Provider;
use std::process;

fn main() {
    let provider = Provider::installed().unwrap_or_else(|error| {
        eprintln!("Couldn't start the thread that talks to agents: {error}");
        process::exit(1);
    });
    gpui_kit::application().run(|cx| app::start(cx, provider));
}
