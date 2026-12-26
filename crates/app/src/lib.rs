mod menu;
pub mod theme;
mod title_bar;
mod workspace;

use gpui_kit::{App, QuitMode, WindowAppearance};

pub fn start(cx: &mut App) {
    gpui_kit::init(cx);
    cx.set_quit_mode(QuitMode::LastWindowClosed);
    cx.set_window_appearance(Some(WindowAppearance::Dark));
    menu::install(cx);
    workspace::open(cx);
}
