use gpui_kit::{App, KeyBinding, Menu, MenuItem, actions};

actions!(marimba, [NewSession, OpenFolder, Quit, StopTurn]);

pub fn install(cx: &mut App) {
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.bind_keys([
        KeyBinding::new("cmd-n", NewSession, None),
        KeyBinding::new("cmd-o", OpenFolder, None),
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("escape", StopTurn, None),
    ]);
    cx.set_menus([
        Menu::new("Marimba").items([MenuItem::action("Quit Marimba", Quit)]),
        Menu::new("File").items([
            MenuItem::action("New Session", NewSession),
            MenuItem::action("Open Folder…", OpenFolder),
        ]),
        Menu::new("Session").items([MenuItem::action("Stop", StopTurn)]),
    ]);
}
