use crate::{
    theme,
    title_bar::{self, title_bar},
};
use gpui_kit::{
    App, AppContext, Context, IntoElement, ParentElement, Render, Styled, Window, WindowOptions,
    div,
};

struct Workspace;

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(theme::COLORS_SURFACE)
            .child(title_bar())
    }
}

pub fn open(cx: &mut App) {
    let options = WindowOptions {
        titlebar: Some(title_bar::options()),
        app_owns_titlebar_drag: true,
        ..WindowOptions::default()
    };
    let window = gpui_kit::open_window(options, cx, |_, cx| cx.new(|_| Workspace));
    cx.spawn(async move |cx| {
        if let Err(error) = window.await {
            eprintln!("Couldn't open the window: {error:#}");
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
    cx.activate(true);
}
