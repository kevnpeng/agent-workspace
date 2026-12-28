mod button;
mod column;
mod conversation;
mod menu;
mod message_box;
mod message_screen;
mod new_session;
mod session_list;
mod startup;
mod storage_writer;
mod theme;
mod title_bar;
mod workspace;

use agent_core::Project;
use gpui_kit::{App, WindowAppearance};
use providers::Provider;
use std::path::PathBuf;

pub struct Places {
    pub sessions: PathBuf,
    pub worktrees: PathBuf,
}

pub fn start(cx: &mut App, provider: Provider, places: Places, project: Option<Project>) {
    gpui_kit::init(cx);
    cx.set_window_appearance(Some(WindowAppearance::Dark));
    theme::install(cx);
    menu::install(cx);
    startup::open(cx, provider, places, project);
}
