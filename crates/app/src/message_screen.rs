use crate::{
    button,
    menu::OpenFolder,
    theme::{self, TypographyExt},
};
use gpui_kit::{
    Div, IntoElement, ParentElement, Pixels, SharedString, Styled, base::TestTextExt, div, px,
};

const TEXT_WIDTH: Pixels = px(440.);

pub fn folder_screen(agent_name: &str) -> impl IntoElement {
    centred()
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme::SPACING_SM)
                .max_w(TEXT_WIDTH)
                .text_center()
                .child(format!(
                    "{agent_name} can read and change files in the folder you open."
                ))
                .child(format!(
                    "Only open folders you trust. A folder's own settings can make {agent_name} run commands without asking you."
                )),
        )
        .child(
            button::secondary("open-folder", "Open folder")
                .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenFolder), cx)),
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

fn centred() -> Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .items_center()
        .justify_center()
        .gap(theme::SPACING_MD)
        .typography(theme::BODY)
}
