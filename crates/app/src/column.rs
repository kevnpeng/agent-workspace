use crate::theme;
use gpui_kit::{
    Div, ElementId, IntoElement, ParentElement, Pixels, SharedString, Styled,
    base::{SelectableText, TestTextExt},
    div, px,
};
use std::sync::Arc;

const WIDTH: Pixels = px(800.);
pub const TURN_NUMBER_WIDTH: Pixels = px(34.);

pub fn in_column(content: impl IntoElement) -> Div {
    div()
        .w_full()
        .flex()
        .justify_center()
        .px(theme::SPACING_LG)
        .child(div().w_full().max_w(WIDTH).min_w_0().child(content))
}

pub fn text(id: impl Into<ElementId>, text: &Arc<str>) -> impl IntoElement {
    let text = SharedString::from(text.clone());
    SelectableText::new(id, text.clone()).test_text(text)
}
