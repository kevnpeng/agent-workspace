use crate::{
    button,
    theme::{self, TypographyExt},
};
use gpui_kit::{
    App, AppContext, ClickEvent, Context, Entity, InteractiveElement, IntoElement, ParentElement,
    Role, SharedString, Styled, Window,
    base::{
        Button, Textarea,
        input::{InputAccessibility, TextareaState},
    },
    div,
    prelude::FluentBuilder,
};

const FEWEST_LINES: usize = 1;
const MOST_LINES: usize = 12;

pub fn message<V>(
    agent_name: &str,
    window: &mut Window,
    cx: &mut Context<V>,
) -> Entity<TextareaState> {
    let label = SharedString::from(format!("Message {agent_name}"));
    let message = cx.new(|cx| {
        let mut message = TextareaState::new(window, cx)
            .auto_grow(FEWEST_LINES, MOST_LINES)
            .submit_on_enter(true)
            .placeholder(label.clone());
        message.set_accessibility(
            InputAccessibility::new(Some(Role::MultilineTextInput)).with_label(Some(label)),
        );
        message
    });
    message.update(cx, |message, cx| message.focus(window, cx));
    message
}

pub fn message_box(
    message: &Entity<TextareaState>,
    can_send: bool,
    send: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(theme::SPACING_SM)
        .p_3()
        .rounded(theme::ROUNDED_MD)
        .border_1()
        .border_color(theme::BORDER)
        .bg(theme::SURFACE_RAISED)
        .typography(theme::BODY)
        .text_color(theme::ON_SURFACE)
        .child(Textarea::new(message))
        .child(
            div().flex().justify_end().child(
                Button::new("send")
                    .accessibility_label("Send")
                    .disabled(!can_send)
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(button::HEIGHT)
                    .rounded(theme::ROUNDED_SM)
                    .bg(theme::SURFACE_SELECTED)
                    .when(!can_send, |send| send.text_color(theme::ON_SURFACE_MUTED))
                    .hover(|style| style.bg(theme::BORDER))
                    .focus_visible(|style| style.border_1().border_color(theme::ON_SURFACE))
                    .on_click(send)
                    .child("↑"),
            ),
        )
}
