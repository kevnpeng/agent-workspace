use crate::{
    button,
    theme::{self, TypographyExt},
};
use gpui_kit::{
    AppContext, Context, Div, Entity, InteractiveElement, IntoElement, ParentElement, Role,
    SharedString, Styled, Window,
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
    approval: Option<Div>,
    button: Button,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .rounded(theme::ROUNDED_MD)
        .border_1()
        .border_color(theme::BORDER)
        .bg(theme::SURFACE_RAISED)
        .typography(theme::BODY)
        .text_color(theme::ON_SURFACE)
        .children(approval)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme::SPACING_SM)
                .p_3()
                .child(Textarea::new(message))
                .child(div().flex().justify_end().child(button)),
        )
}

pub fn send_button(can_send: bool) -> Button {
    icon("send", "Send", "↑")
        .disabled(!can_send)
        .when(!can_send, |send| send.text_color(theme::ON_SURFACE_MUTED))
}

pub fn stop_button() -> Button {
    icon("stop", "Stop", "■")
}

fn icon(id: &'static str, label: &'static str, symbol: &'static str) -> Button {
    Button::new(id)
        .accessibility_label(label)
        .flex()
        .items_center()
        .justify_center()
        .size(button::HEIGHT)
        .rounded(theme::ROUNDED_SM)
        .bg(theme::SURFACE_SELECTED)
        .hover(|style| style.bg(theme::BORDER))
        .focus_visible(|style| style.border_1().border_color(theme::ON_SURFACE))
        .child(symbol)
}
