use super::{activity, formatted_replies::FormattedReplies};
use crate::{
    column::{TURN_NUMBER_WIDTH, in_column, text},
    theme::{self, Palette, TypographyExt},
};
use gpui_kit::{
    AnyElement, App, Div, IntoElement, ParentElement, Pixels, Styled, div, px, relative,
};
use session_model::{Entry, Session};
use std::sync::Arc;

const TURN_SPACING: Pixels = px(28.);
const ENTRY_SPACING: Pixels = px(12.);
const STEP_SPACING: Pixels = px(5.);
const WIDEST_REQUEST: f32 = 0.8;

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
    let palette = theme::palette(cx);
    let earlier = index
        .checked_sub(1)
        .and_then(|earlier| session.entries().get(earlier));
    let Some(entry) = session.entries().get(index) else {
        return end(session, earlier, palette).into_any_element();
    };
    let muted = palette.on_surface_muted;
    let position = session.first_loaded() + index;
    let answer = match entry {
        Entry::Request { number, text } => {
            return request(*number, text, palette).into_any_element();
        }
        Entry::Writing(written) => reply(replies.show(position, written, cx)),
        Entry::Reply(finished) => reply(replies.show(position, finished, cx)),
        Entry::Look(look) => activity::look(look, palette),
        Entry::Step(step) => activity::step(step, palette),
        Entry::MemoryChange(change) => activity::memory_change(*change, agent_name, palette),
        Entry::Stopped => activity::labelled("Stopped", muted),
        Entry::CutOff => {
            let reason = format!(
                "Marimba closed while {agent_name} was still working. {agent_name} may have kept changing files until you reopened Marimba, so check them before you go on."
            );
            explained(
                activity::labelled("Cut off", muted),
                position,
                &reason.into(),
            )
        }
        Entry::Blocked(reason) => {
            let reason = match reason {
                Some(reason) => format!("A hook stopped this: {reason}"),
                None => "A hook stopped this.".into(),
            };
            explained(
                activity::labelled("Blocked", muted),
                position,
                &reason.into(),
            )
        }
        Entry::Failure(reason) => explained(activity::failed(palette), position, reason),
    };
    let answer = beside_the_number(earlier, first_line(entry), answer, palette);
    in_column(answer.pt(space_between(earlier, entry))).into_any_element()
}

fn request(number: usize, request: &Arc<str>, palette: Palette) -> Div {
    let bubble = div()
        .max_w(relative(WIDEST_REQUEST))
        .min_w_0()
        .px_3p5()
        .py_2()
        .rounded(theme::ROUNDED_MD)
        .bg(palette.surface_selected)
        .typography(theme::BODY)
        .text_color(palette.on_surface)
        .child(text(("request", number), request));
    in_column(div().flex().justify_end().pt(TURN_SPACING).child(bubble))
}

fn beside_the_number(
    earlier: Option<&Entry>,
    first_line: Pixels,
    answer: Div,
    palette: Palette,
) -> Div {
    let number = earlier.and_then(|earlier| match earlier {
        Entry::Request { number, .. } => Some(number.to_string()),
        Entry::Writing(_)
        | Entry::Reply(_)
        | Entry::Look(_)
        | Entry::Step(_)
        | Entry::MemoryChange(_)
        | Entry::Stopped
        | Entry::CutOff
        | Entry::Blocked(_)
        | Entry::Failure(_) => None,
    });
    div()
        .flex()
        .child(
            div()
                .flex_none()
                .w(TURN_NUMBER_WIDTH)
                .typography(theme::UI)
                .line_height(first_line)
                .text_color(palette.on_surface_muted)
                .children(number),
        )
        .child(answer.flex_1().min_w_0())
}

fn first_line(entry: &Entry) -> Pixels {
    match entry {
        Entry::Writing(_) | Entry::Reply(_) => theme::BODY.line_height,
        Entry::Request { .. }
        | Entry::Look(_)
        | Entry::Step(_)
        | Entry::MemoryChange(_)
        | Entry::Stopped
        | Entry::CutOff
        | Entry::Blocked(_)
        | Entry::Failure(_) => theme::UI.line_height,
    }
}

fn explained(label: Div, position: usize, reason: &Arc<str>) -> Div {
    label.child(
        div()
            .flex_1()
            .min_w_0()
            .child(text(("reason", position), reason)),
    )
}

fn reply(text: impl IntoElement) -> Div {
    div().typography(theme::BODY).child(text)
}

fn end(session: &Session, last: Option<&Entry>, palette: Palette) -> Div {
    let is_working = session.is_in_a_turn() && session.approvals().is_empty();
    let working = if is_working {
        activity::labelled("Working", palette.on_surface_muted)
    } else {
        div()
    };
    let working = beside_the_number(last, theme::UI.line_height, working, palette);
    in_column(working.pt(ENTRY_SPACING).pb(theme::SPACING_LG))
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
        | Entry::CutOff
        | Entry::Blocked(_)
        | Entry::Failure(_) => false,
    }
}
