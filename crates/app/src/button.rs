use crate::theme::{self, TypographyExt};
use gpui_kit::{
    App, ClickEvent, ElementId, InteractiveElement, ParentElement, Pixels, SharedString, Styled,
    Window,
    base::{Button, TestTextExt},
    div, px,
};

pub const HEIGHT: Pixels = px(30.);

pub fn primary(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    labelled(id, label)
        .bg(theme::PRIMARY)
        .typography(theme::UI_STRONG)
        .text_color(theme::ON_PRIMARY)
        .hover(|style| style.opacity(0.9))
        .focus_visible(|style| style.border_1().border_color(theme::ON_SURFACE))
}

pub fn secondary(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    labelled(id, label)
        .border_1()
        .border_color(theme::BORDER)
        .text_color(theme::ON_SURFACE)
        .hover(|style| style.bg(theme::SURFACE_SELECTED))
        .focus_visible(|style| style.border_color(theme::ON_SURFACE))
}

pub fn quiet(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    labelled(id, label)
        .text_color(theme::ON_SURFACE_SECONDARY)
        .hover(|style| style.text_color(theme::ON_SURFACE))
        .focus_visible(|style| style.border_1().border_color(theme::ON_SURFACE))
}

pub fn icon(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    Button::new(id)
        .accessibility_label(label)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(HEIGHT)
        .rounded(theme::ROUNDED_SM)
        .hover(|style| style.bg(theme::BORDER))
        .focus_visible(|style| style.border_1().border_color(theme::ON_SURFACE))
}

pub fn first_click(
    handle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    move |click, window, cx| {
        if click.click_count() == 1 {
            handle(click, window, cx);
        }
    }
}

fn labelled(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    let label = label.into();
    Button::new(id)
        .accessibility_label(label.clone())
        .flex()
        .flex_none()
        .items_center()
        .h(HEIGHT)
        .px_3()
        .rounded(theme::ROUNDED_SM)
        .typography(theme::UI)
        .child(div().child(label.clone()).test_text(label))
}
