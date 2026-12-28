mod button;
mod conversation;
mod menu;
mod message_screen;
mod session_list;
mod startup;
mod storage_writer;
mod theme;
mod title_bar;
mod workspace;

use gpui_kit::{App, WindowAppearance};
use providers::Provider;
use std::path::PathBuf;

pub fn start(cx: &mut App, provider: Provider, sessions: PathBuf, folder: Option<PathBuf>) {
    gpui_kit::init(cx);
    cx.set_window_appearance(Some(WindowAppearance::Dark));
    theme::install(cx);
    menu::install(cx);
    startup::open(cx, provider, sessions, folder);
}
