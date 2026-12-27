mod visible_text;
mod wording;

use super::rows;
use crate::{
    button,
    theme::{self, TypographyExt},
};
use gpui_kit::{
    App, Div, InteractiveElement, IntoElement, ParentElement, Pixels, ScrollHandle, SharedString,
    StatefulInteractiveElement, Styled, Window,
    base::{Scrollbar, ScrollbarMode, TestTextExt},
    div, px,
};
use session_model::{Answer, Approval, AskedBy};
use std::{rc::Rc, sync::Arc};
use visible_text::{VisibleText, visible};

const LONGEST_NAMED_IN_THE_QUESTION: usize = 80;
const MOST_CHARACTERS: usize = 20_000;
const TALLEST_CODE: Pixels = px(240.);
const TALLEST_NOTE: Pixels = px(60.);

enum BlockLook {
    Code,
    Note,
}

pub fn approval(
    approval: &Approval,
    others_waiting: usize,
    answer: impl Fn(Answer, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> Div {
    let (verb, subject) = wording::question(&approval.action);
    let subject = visible(subject, MOST_CHARACTERS);
    let fits_in_the_question = subject.text.lines().count() == 1
        && subject.text.chars().count() <= LONGEST_NAMED_IN_THE_QUESTION;
    let question = if fits_in_the_question {
        question(verb, Some(subject.text.clone()))
    } else {
        question(verb, None)
    };
    let asked = [
        (!fits_in_the_question).then_some(subject),
        approval
            .change
            .as_ref()
            .map(|change| visible(&wording::changed_lines(change), MOST_CHARACTERS)),
        Some(visible(
            &wording::listed(&approval.settings),
            MOST_CHARACTERS,
        )),
    ];
    let asked_by = match approval.asked_by {
        AskedBy::Agent => None,
        AskedBy::Subagent => Some("Asked by a subagent"),
    };
    let about_the_change = approval.change.as_ref().and_then(wording::about_the_change);
    let mut block = |name: String, look: BlockLook, shown: VisibleText| {
        let id = SharedString::from(format!("{name} {}", approval.id));
        block(id, look, shown, window, cx)
    };
    let mut long_note = |name: &str, text: &str| {
        let shown = visible(text, MOST_CHARACTERS);
        block(name.into(), BlockLook::Note, shown)
    };
    let reason = approval
        .reason
        .as_deref()
        .map(|reason| long_note("reason", reason));
    let scope =
        wording::session_scope(&approval.for_session).map(|scope| long_note("scope", &scope));
    let asked: Vec<_> = asked
        .into_iter()
        .flatten()
        .filter(|shown| !shown.text.is_empty())
        .enumerate()
        .map(|(index, shown)| block(format!("asked {index}"), BlockLook::Code, shown))
        .collect();
    div()
        .flex()
        .flex_col()
        .gap(theme::SPACING_SM)
        .p_3()
        .border_b_1()
        .border_color(theme::LINE)
        .child(
            div()
                .flex()
                .items_center()
                .gap(theme::SPACING_SM)
                .child(question)
                .child(answers(approval, answer)),
        )
        .children(asked_by.map(note))
        .children(reason)
        .children(about_the_change.map(note))
        .children(asked)
        .children(scope)
        .children((others_waiting > 0).then(|| note(format!("{others_waiting} more waiting"))))
}

fn question(verb: &str, subject: Option<String>) -> Div {
    let question = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_wrap()
        .typography(theme::UI)
        .text_color(theme::ON_SURFACE);
    match subject {
        Some(subject) => question
            .child(words(format!("{verb}\u{a0}")))
            .child(
                div()
                    .min_w_0()
                    .typography(theme::CODE)
                    .child(words(subject)),
            )
            .child(words("?")),
        None => question.child(words(format!("{verb} this?"))),
    }
}

fn answers(approval: &Approval, answer: impl Fn(Answer, &mut Window, &mut App) + 'static) -> Div {
    let answer = Rc::new(answer);
    let on_first_click = |given: Answer| {
        let answer = answer.clone();
        button::first_click(move |_, window, cx| answer(given, window, cx))
    };
    let id = |name: &str| SharedString::from(format!("{name} {}", approval.id));
    let for_session = (!approval.for_session.is_empty()).then(|| {
        button::secondary(id("allow-for-session"), "Allow for this session")
            .on_click(on_first_click(Answer::AllowForSession))
    });
    div()
        .flex()
        .flex_none()
        .gap(theme::SPACING_SM)
        .child(button::quiet(id("deny"), "Deny").on_click(on_first_click(Answer::Deny)))
        .children(for_session)
        .child(
            button::primary(id("allow-once"), "Allow once")
                .on_click(on_first_click(Answer::AllowOnce)),
        )
}

fn block(
    id: SharedString,
    look: BlockLook,
    shown: VisibleText,
    window: &mut Window,
    cx: &mut App,
) -> Div {
    let VisibleText { text, left_out } = shown;
    let (tallest, content) = match look {
        BlockLook::Code => (TALLEST_CODE, code(text)),
        BlockLook::Note => (TALLEST_NOTE, note(text)),
    };
    let position = window.use_keyed_state(id.clone(), cx, |_, _| ScrollHandle::new());
    let position = position.read(cx).clone();
    let scrollbar = Scrollbar::vertical(&position)
        .id(SharedString::from(format!("{id} scrollbar")))
        .mode(ScrollbarMode::Always)
        .styles(|styles| styles.thumb(|thumb| thumb.bg(theme::ON_SURFACE_MUTED)));
    let scrolling = div()
        .relative()
        .child(
            div()
                .id(id)
                .max_h(tallest)
                .overflow_y_scroll()
                .track_scroll(&position)
                .child(content),
        )
        .child(div().absolute().inset_0().child(scrollbar));
    let cut = (left_out > 0).then(|| note(format!("{left_out} more characters aren't shown")));
    div()
        .flex()
        .flex_col()
        .gap(theme::SPACING_SM)
        .child(scrolling)
        .children(cut)
}

fn code(text: String) -> Div {
    let text: Arc<str> = text.into();
    div()
        .p_2()
        .rounded(theme::ROUNDED_SM)
        .bg(theme::SURFACE)
        .typography(theme::CODE)
        .text_color(theme::ON_SURFACE)
        .child(rows::text("text", &text))
}

fn note(text: impl Into<SharedString>) -> Div {
    div()
        .typography(theme::UI)
        .text_color(theme::ON_SURFACE_MUTED)
        .child(words(text))
}

fn words(text: impl Into<SharedString>) -> impl IntoElement {
    let text = text.into();
    div().min_w_0().child(text.clone()).test_text(text)
}
