mod menu;
pub mod theme;
mod title_bar;
mod workspace;

use gpui_kit::App;

pub fn start(cx: &mut App) {
    gpui_kit::init(cx);
    menu::install(cx);
    workspace::open(cx);
}
