use crate::{
    button,
    menu::OpenProject,
    theme::{self, TypographyExt},
};
use gpui_kit::{
    App, Div, IntoElement, ParentElement, Pixels, SharedString, Styled, base::TestTextExt, div, px,
};

pub const TEXT_WIDTH: Pixels = px(440.);

pub fn project_screen(agent_name: &str, cx: &App) -> impl IntoElement {
    centred()
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme::SPACING_SM)
                .max_w(TEXT_WIDTH)
                .text_center()
                .child("Open a project that uses Git. Each session gets its own branch, and its own copy of the files in a worktree.")
                .child(format!(
                    "Only open projects you trust. A project's own settings can make {agent_name} run commands without asking you."
                )),
        )
        .child(
            button::secondary("open-project", "Open project…", cx)
                .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenProject), cx)),
        )
}

pub fn message_screen(message: SharedString) -> impl IntoElement {
    centred().child(
        div()
            .max_w(TEXT_WIDTH)
            .text_center()
            .child(message.clone())
            .test_text(message),
    )
}

pub fn centred() -> Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .items_center()
        .justify_center()
        .gap(theme::SPACING_MD)
        .typography(theme::BODY)
}
