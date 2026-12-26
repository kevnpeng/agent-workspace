use super::{activity, formatted_text::formatted_text, in_column};
use crate::theme::{self, TypographyExt};
use gpui_kit::{
    AnyElement, Div, ElementId, IntoElement, ParentElement, Pixels, SharedString, Styled,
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

pub fn row(session: &Session, agent_name: &str, index: usize) -> AnyElement {
    let Some(entry) = session.entries().get(index) else {
        return end(session.status()).into_any_element();
    };
    let id = ("answer", index);
    let answer = match entry {
        Entry::Request { number, text } => return request(*number, text).into_any_element(),
        Entry::Writing(written) => reply(id, written.clone().into()),
        Entry::Reply(finished) => reply(id, finished.clone().into()),
        Entry::Look(look) => activity::look(look),
        Entry::Step(step) => activity::step(step),
        Entry::MemoryChange(change) => activity::memory_change(*change, agent_name),
        Entry::Failure(reason) => {
            activity::labelled("Failed").child(div().flex_1().min_w_0().child(text(id, reason)))
        }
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

fn request(number: usize, request: &Arc<str>) -> Div {
    let row = div()
        .flex()
        .pt(TURN_SPACING)
        .child(
            div()
                .flex_none()
                .w(NUMBER_WIDTH)
                .typography(theme::UI)
                .line_height(px(24.))
                .text_color(theme::ON_SURFACE_MUTED)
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

fn reply(id: (&'static str, usize), text: SharedString) -> Div {
    div()
        .typography(theme::BODY)
        .child(formatted_text(id, text))
}

fn end(status: &Status) -> Div {
    let end = div().pb(TURN_SPACING);
    in_column(match status {
        Status::Answering | Status::FollowingUp => end
            .pl(NUMBER_WIDTH)
            .pt(ENTRY_SPACING)
            .child(activity::labelled("Working")),
        Status::Ready | Status::Ended { .. } => end,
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
        | Entry::Failure(_) => false,
    }
}
