mod button;
mod column;
mod conversation;
mod dead_end;
mod menu;
mod message_box;
mod message_screen;
mod new_session;
mod notice;
mod scrolling;
mod session_list;
mod startup;
mod storage_writer;
mod theme;
mod title_bar;
mod workspace;

use agent_core::Project;
use gpui_kit::App;
use providers::Provider;
use std::path::PathBuf;

pub struct Places {
    pub sessions: PathBuf,
    pub worktrees: PathBuf,
}

#[cfg(feature = "driver")]
fn driven_appearance() -> Option<gpui_kit::WindowAppearance> {
    match std::env::var("MARIMBA_APPEARANCE").as_deref() {
        Ok("dark") => Some(gpui_kit::WindowAppearance::Dark),
        Ok("light") => Some(gpui_kit::WindowAppearance::Light),
        _ => None,
    }
}

pub fn start(cx: &mut App, provider: Provider, places: Places, project: Option<Project>) {
    gpui_kit::init(cx);
    #[cfg(feature = "driver")]
    cx.set_window_appearance(driven_appearance());
    theme::install(cx);
    menu::install(cx);
    startup::open(cx, provider, places, project);
}
