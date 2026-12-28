use crate::theme::{self, TypographyExt};
use gpui_kit::{
    App, ClickEvent, ElementId, InteractiveElement, ParentElement, Pixels, SharedString, Styled,
    Window,
    base::{Button, TestTextExt},
    div, px,
};

pub const HEIGHT: Pixels = px(30.);

pub fn primary(id: impl Into<ElementId>, label: impl Into<SharedString>, cx: &App) -> Button {
    let palette = theme::palette(cx);
    labelled(id, label)
        .bg(palette.primary)
        .typography(theme::UI_STRONG)
        .text_color(palette.on_primary)
        .hover(move |style| style.opacity(0.9))
        .focus_visible(move |style| style.border_1().border_color(palette.on_primary))
}

pub fn secondary(id: impl Into<ElementId>, label: impl Into<SharedString>, cx: &App) -> Button {
    let palette = theme::palette(cx);
    labelled(id, label)
        .bg(palette.surface_raised)
        .border_1()
        .border_color(palette.border)
        .text_color(palette.on_surface)
        .hover(move |style| style.bg(palette.surface_selected))
        .focus_visible(move |style| style.border_color(palette.on_surface))
}

pub fn quiet(id: impl Into<ElementId>, label: impl Into<SharedString>, cx: &App) -> Button {
    let palette = theme::palette(cx);
    labelled(id, label)
        .text_color(palette.on_surface_secondary)
        .hover(move |style| style.text_color(palette.on_surface))
        .focus_visible(move |style| style.border_1().border_color(palette.on_surface))
}

pub fn icon(id: impl Into<ElementId>, label: impl Into<SharedString>, cx: &App) -> Button {
    let palette = theme::palette(cx);
    Button::new(id)
        .accessibility_label(label)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(HEIGHT)
        .rounded(theme::ROUNDED_SM)
        .hover(move |style| style.bg(palette.border))
        .focus_visible(move |style| style.border_1().border_color(palette.on_surface))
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
