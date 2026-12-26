use crate::{
    theme,
    title_bar::{self, title_bar},
};
use gpui_kit::{App, AppContext, Context, IntoElement, ParentElement, Render, Styled, Window, div};
use std::process;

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
    let window = gpui_kit::open_window(title_bar::window_options(), cx, |_, cx| {
        cx.new(|_| Workspace)
    });
    cx.spawn(async move |_| {
        if let Err(error) = window.await {
            eprintln!("Couldn't open the window: {error:#}");
            process::exit(1);
        }
    })
    .detach();
    cx.activate(true);
}
