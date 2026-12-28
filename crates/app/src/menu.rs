use gpui_kit::{App, KeyBinding, Menu, MenuItem, actions};

actions!(
    marimba,
    [
        NewSession,
        NextSession,
        OpenProject,
        PreviousSession,
        Quit,
        StopTurn,
        ToggleSessions
    ]
);

pub fn install(cx: &mut App) {
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.bind_keys([
        KeyBinding::new("cmd-n", NewSession, None),
        KeyBinding::new("cmd-o", OpenProject, None),
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("escape", StopTurn, None),
        KeyBinding::new("ctrl-tab", NextSession, None),
        KeyBinding::new("ctrl-shift-tab", PreviousSession, None),
        KeyBinding::new("ctrl-cmd-s", ToggleSessions, None),
    ]);
    cx.set_menus([
        Menu::new("Marimba").items([MenuItem::action("Quit Marimba", Quit)]),
        Menu::new("File").items([
            MenuItem::action("New Session", NewSession),
            MenuItem::action("Open Project…", OpenProject),
        ]),
        Menu::new("View").items([MenuItem::action("Show or Hide Sessions", ToggleSessions)]),
        Menu::new("Session").items([
            MenuItem::action("Stop", StopTurn),
            MenuItem::action("Next Session", NextSession),
            MenuItem::action("Previous Session", PreviousSession),
        ]),
    ]);
}
