use super::{activity, formatted_replies::FormattedReplies, in_column};
use crate::theme::{self, TypographyExt};
use gpui_kit::{
    AnyElement, App, Div, ElementId, IntoElement, ParentElement, Pixels, SharedString, Styled,
    base::{SelectableText, TestTextExt},
    div, px,
};
use session_model::{Entry, Session, Status};
use std::sync::Arc;

const NUMBER_WIDTH: Pixels = px(44.);
const TURN_SPACING: Pixels = px(20.);
const ENTRY_SPACING: Pixels = px(12.);
const STEP_SPACING: Pixels = px(3.);

pub fn count(session: &Session) -> usize {
    session.entries().len() + 1
}

pub fn row(
    session: &Session,
    replies: &mut FormattedReplies,
    agent_name: &str,
    index: usize,
    cx: &mut App,
) -> AnyElement {
    let Some(entry) = session.entries().get(index) else {
        return end(session).into_any_element();
    };
    let answer = match entry {
        Entry::Request { number, text } => {
            return request(*number, text, needs_an_answer(session, index)).into_any_element();
        }
        Entry::Writing(written) => reply(replies.show(index, written, cx)),
        Entry::Reply(finished) => reply(replies.show(index, finished, cx)),
        Entry::Look(look) => activity::look(look),
        Entry::Step(step) => activity::step(step),
        Entry::MemoryChange(change) => activity::memory_change(*change, agent_name),
        Entry::Stopped => activity::labelled("Stopped"),
        Entry::Failure(reason) => activity::labelled("Failed").child(
            div()
                .flex_1()
                .min_w_0()
                .child(text(("failure", index), reason)),
        ),
    };
    let earlier = index
        .checked_sub(1)
        .and_then(|earlier| session.entries().get(earlier));
    let answer = answer.pl(NUMBER_WIDTH).pt(space_between(earlier, entry));
    in_column(answer).into_any_element()
}

pub fn text(id: impl Into<ElementId>, text: &Arc<str>) -> impl IntoElement {
    let text = SharedString::from(text.clone());
    SelectableText::new(id, text.clone()).test_text(text)
}

fn needs_an_answer(session: &Session, request: usize) -> bool {
    let mut later = session.entries().iter().skip(request + 1);
    !session.approvals().is_empty() && !later.any(|entry| matches!(entry, Entry::Request { .. }))
}

fn request(number: usize, request: &Arc<str>, needs_an_answer: bool) -> Div {
    let number_colour = if needs_an_answer {
        theme::PRIMARY
    } else {
        theme::ON_SURFACE_MUTED
    };
    let row = div()
        .flex()
        .pt(TURN_SPACING)
        .child(
            div()
                .flex_none()
                .w(NUMBER_WIDTH)
                .typography(theme::UI)
                .line_height(px(24.))
                .text_color(number_colour)
                .child(number.to_string()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .typography(theme::MESSAGE)
                .text_color(theme::ON_SURFACE)
                .child(text(("request", number), request)),
        );
    if number == 1 {
        in_column(row)
    } else {
        in_column(row.border_t_1().border_color(theme::LINE)).pt(TURN_SPACING)
    }
}

fn reply(text: impl IntoElement) -> Div {
    div().typography(theme::BODY).child(text)
}

fn end(session: &Session) -> Div {
    let end = div().pb(TURN_SPACING);
    in_column(match session.status() {
        Status::Answering | Status::FollowingUp if session.approvals().is_empty() => end
            .pl(NUMBER_WIDTH)
            .pt(ENTRY_SPACING)
            .child(activity::labelled("Working")),
        Status::Answering | Status::FollowingUp | Status::Ready | Status::Ended { .. } => end,
    })
}

fn space_between(earlier: Option<&Entry>, entry: &Entry) -> Pixels {
    if earlier.is_some_and(is_activity) && is_activity(entry) {
        STEP_SPACING
    } else {
        ENTRY_SPACING
    }
}

fn is_activity(entry: &Entry) -> bool {
    match entry {
        Entry::Look(_) | Entry::Step(_) => true,
        Entry::Request { .. }
        | Entry::Writing(_)
        | Entry::Reply(_)
        | Entry::MemoryChange(_)
        | Entry::Stopped
        | Entry::Failure(_) => false,
    }
}
