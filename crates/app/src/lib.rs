mod button;
mod conversation;
mod folder_screen;
mod menu;
mod theme;
mod title_bar;
mod workspace;

use gpui_kit::{App, WindowAppearance};
use providers::Provider;

pub fn start(cx: &mut App, provider: Provider) {
    gpui_kit::init(cx);
    cx.set_window_appearance(Some(WindowAppearance::Dark));
    theme::install(cx);
    menu::install(cx);
    workspace::open(cx, provider);
}
