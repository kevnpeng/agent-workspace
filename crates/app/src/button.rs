use crate::theme::{self, TypographyExt};
use gpui_kit::{
    ElementId, InteractiveElement, ParentElement, Pixels, SharedString, Styled, base::Button, px,
};

pub const HEIGHT: Pixels = px(30.);

pub fn secondary(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    let label = label.into();
    Button::new(id)
        .accessibility_label(label.clone())
        .flex()
        .flex_none()
        .items_center()
        .h(HEIGHT)
        .px_3()
        .rounded(theme::ROUNDED_SM)
        .border_1()
        .border_color(theme::BORDER)
        .typography(theme::UI)
        .text_color(theme::ON_SURFACE)
        .hover(|style| style.bg(theme::SURFACE_SELECTED))
        .focus_visible(|style| style.border_color(theme::ON_SURFACE))
        .child(label)
}
