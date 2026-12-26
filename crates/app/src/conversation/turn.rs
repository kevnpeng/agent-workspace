use super::in_column;
use crate::theme::{self, TypographyExt};
use gpui_kit::{
    ElementId, IntoElement, ParentElement, Pixels, SharedString, Styled,
    base::{SelectableText, TestTextExt},
    div,
    prelude::FluentBuilder,
    px,
};
use session_model::{Entry, Session, Status};
use std::sync::Arc;

const NUMBER_WIDTH: Pixels = px(44.);
const LABEL_WIDTH: Pixels = px(74.);

pub fn turn(session: &Session, index: usize) -> impl IntoElement {
    let is_latest = index + 1 == session.turn_count();
    let is_working = match session.status() {
        Status::Answering | Status::FollowingUp => is_latest,
        Status::Ready | Status::Ended { .. } => false,
    };
    in_column(div().children(session.turn(index).map(|turn| {
        div()
            .flex()
            .py_5()
            .when(index > 0, |row| row.border_t_1().border_color(theme::LINE))
            .child(
                div()
                    .flex_none()
                    .w(NUMBER_WIDTH)
                    .typography(theme::UI)
                    .line_height(px(24.))
                    .text_color(theme::ON_SURFACE_MUTED)
                    .child((index + 1).to_string()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap_3()
                    .child(
                        div()
                            .typography(theme::MESSAGE)
                            .text_color(theme::ON_SURFACE)
                            .child(text(("request", index), turn.request())),
                    )
                    .children(turn.entries().iter().enumerate().map(|(position, entry)| {
                        let id = ElementId::from((
                            ElementId::from(("entry", index)),
                            position.to_string(),
                        ));
                        match entry {
                            Entry::Reply(reply) => {
                                div().typography(theme::BODY).child(text(id, reply))
                            }
                            Entry::Failure(reason) => labelled("Failed")
                                .child(div().flex_1().min_w_0().child(text(id, reason))),
                        }
                    }))
                    .when(is_working, |turn| turn.child(labelled("Working"))),
            )
    })))
}

pub fn text(id: impl Into<ElementId>, text: &Arc<str>) -> impl IntoElement {
    let text = SharedString::from(text.clone());
    SelectableText::new(id, text.clone()).test_text(text)
}

fn labelled(label: &'static str) -> gpui_kit::Div {
    div().flex().typography(theme::UI).child(
        div()
            .flex_none()
            .w(LABEL_WIDTH)
            .text_color(theme::ON_SURFACE_MUTED)
            .child(div().child(label).test_text(label)),
    )
}
