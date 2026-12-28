use crate::theme;
use gpui_kit::{
    App, Div, InteractiveElement, IntoElement, ParentElement, Pixels, ScrollHandle, SharedString,
    StatefulInteractiveElement, Styled, Window,
    base::{Scrollbar, ScrollbarMode},
    div,
};

pub fn at_most(
    tallest: Pixels,
    id: SharedString,
    content: impl IntoElement,
    window: &mut Window,
    cx: &mut App,
) -> Div {
    let palette = theme::palette(cx);
    let position = window.use_keyed_state(id.clone(), cx, |_, _| ScrollHandle::new());
    let position = position.read(cx).clone();
    let scrollbar = Scrollbar::vertical(&position)
        .id(SharedString::from(format!("{id} scrollbar")))
        .mode(ScrollbarMode::Always)
        .styles(move |styles| styles.thumb(|thumb| thumb.bg(palette.on_surface_muted)));
    div()
        .relative()
        .child(
            div()
                .id(id)
                .max_h(tallest)
                .overflow_y_scroll()
                .track_scroll(&position)
                .child(content),
        )
        .child(div().absolute().inset_0().child(scrollbar))
}
