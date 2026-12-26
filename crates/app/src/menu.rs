use gpui_kit::{App, KeyBinding, Menu, MenuItem, actions};

actions!(marimba, [Quit]);

pub fn install(cx: &mut App) {
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
    cx.set_menus([Menu::new("Marimba").items([MenuItem::action("Quit Marimba", Quit)])]);
}
