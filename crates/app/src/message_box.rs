use crate::{
    button,
    column::{in_column, text},
    theme::{self, TypographyExt},
};
use gpui_kit::{
    App, AppContext, ClickEvent, Context, Div, Entity, EventEmitter, ParentElement, Role,
    SharedString, Styled, Subscription, Window,
    base::{
        Button, Textarea,
        input::{InputAccessibility, InputEvent, TextareaState},
    },
    div,
    prelude::FluentBuilder,
};
use std::sync::Arc;

const FEWEST_LINES: usize = 1;
const MOST_LINES: usize = 12;

pub struct MessageBox {
    text: Entity<TextareaState>,
    _enter: Subscription,
}

pub struct Submitted(pub SharedString);

impl EventEmitter<Submitted> for MessageBox {}

impl MessageBox {
    pub fn new(agent_name: &str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let label = SharedString::from(format!("Message {agent_name}"));
        let text = cx.new(|cx| {
            let mut text = TextareaState::new(window, cx)
                .auto_grow(FEWEST_LINES, MOST_LINES)
                .submit_on_enter(true)
                .placeholder(label.clone());
            text.set_accessibility(
                InputAccessibility::new(Some(Role::MultilineTextInput)).with_label(Some(label)),
            );
            text
        });
        text.update(cx, |text, cx| text.focus(window, cx));
        let enter = cx.subscribe(&text, |message, _, event, cx| {
            if let InputEvent::PressEnter { shift: false, .. } = event {
                message.submit(cx);
            }
        });
        Self {
            text,
            _enter: enter,
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.text.update(cx, |text, cx| text.focus(window, cx));
    }

    pub fn clear(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.text
            .update(cx, |text, cx| text.set_value("", window, cx));
    }

    pub fn write_draft(&self, draft: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_empty(cx) {
            self.text.update(cx, |text, cx| {
                text.set_value(draft.to_owned(), window, cx);
            });
        }
    }

    pub fn is_empty(&self, cx: &App) -> bool {
        self.text.read(cx).value().trim().is_empty()
    }

    fn submit(&self, cx: &mut Context<Self>) {
        if !self.is_empty(cx) {
            cx.emit(Submitted(self.text.read(cx).value()));
        }
    }
}

pub fn footer<'a>(
    problems: impl IntoIterator<Item = &'a Arc<str>>,
    message: &Entity<MessageBox>,
    approval: Option<Div>,
    button: Button,
    cx: &App,
) -> Div {
    let palette = theme::palette(cx);
    let problems = problems.into_iter().enumerate().map(|(index, problem)| {
        div()
            .pb_2()
            .typography(theme::BODY)
            .child(text(("problem", index), problem))
    });
    let message_box = div()
        .flex()
        .flex_col()
        .rounded(theme::ROUNDED_MD)
        .border_1()
        .border_color(palette.border)
        .bg(palette.surface_raised)
        .typography(theme::BODY)
        .text_color(palette.on_surface)
        .children(approval)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme::SPACING_SM)
                .p_3()
                .child(Textarea::new(&message.read(cx).text))
                .child(div().flex().justify_end().child(button)),
        );
    in_column(div().children(problems).child(message_box))
        .flex_none()
        .pt_2()
        .pb_5()
}

pub fn send_button(message: &Entity<MessageBox>, cx: &App) -> Button {
    let palette = theme::palette(cx);
    let can_send = !message.read(cx).is_empty(cx);
    let message = message.clone();
    icon("send", "Send", "↑", cx)
        .disabled(!can_send)
        .when(!can_send, |send| send.text_color(palette.on_surface_muted))
        .on_click(move |_, _, cx| message.update(cx, |message, cx| message.submit(cx)))
}

pub fn stop_button(
    stop: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Button {
    icon("stop", "Stop", "■", cx).on_click(button::first_click(stop))
}

fn icon(id: &'static str, label: &'static str, symbol: &'static str, cx: &App) -> Button {
    button::icon(id, label, cx)
        .bg(theme::palette(cx).surface_selected)
        .child(symbol)
}
