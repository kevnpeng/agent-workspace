use crate::{
    button,
    menu::OpenFolder,
    theme::{self, TypographyExt},
};
use gpui_kit::{IntoElement, ParentElement, Styled, div};

pub fn folder_screen(agent_name: &str) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .items_center()
        .justify_center()
        .gap(theme::SPACING_MD)
        .typography(theme::BODY)
        .child(format!(
            "{agent_name} can read and change files in the folder you open."
        ))
        .child(
            button::secondary("open-folder", "Open folder")
                .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenFolder), cx)),
        )
}
