use super::Workspace;
use crate::{
    button,
    menu::NewSession,
    session_list::{self, Row},
    theme::{self, TypographyExt},
};
use agent_core::{SessionId, SessionSummary};
use gpui_kit::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, ParentElement, Pixels,
    ScrollStrategy, SharedString, Styled,
    base::{Button, TestTextExt},
    div,
    prelude::FluentBuilder,
    px, uniform_list,
};
use std::ops::Range;

const WIDTH: Pixels = px(240.);
const HEADER_HEIGHT: Pixels = px(40.);
const ROW_HEIGHT: Pixels = px(30.);
const PLUS_SIZE: Pixels = px(11.);
const PLUS_LINE: Pixels = px(1.);
const ROWS_KEPT_ABOVE: usize = 1;

impl Workspace {
    pub(super) fn reveal_shown_session(&self, cx: &Context<Self>) {
        let shown = self.shown_session(cx);
        if let Some(row) = shown.and_then(|id| self.sessions.row_of(id)) {
            self.session_rows.scroll_to_item_with_offset(
                row,
                ScrollStrategy::Nearest,
                ROWS_KEPT_ABOVE,
            );
        }
    }

    pub(super) fn sessions_column(
        &self,
        shown: Option<SessionId>,
        has_project: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let rows = uniform_list(
            "sessions",
            self.sessions.rows().count(),
            cx.processor(move |workspace, drawn: Range<usize>, _, cx| {
                let sessions = &workspace.sessions;
                let rows = sessions.rows().skip(drawn.start).take(drawn.len());
                rows.map(|row| match row {
                    Row::Project(shown) => project(sessions.label(shown)).into_any_element(),
                    Row::Session(summary) => session(
                        summary,
                        &sessions.label(&summary.worktree.project),
                        shown,
                        cx,
                    ),
                })
                .collect()
            }),
        )
        .track_scroll(&self.session_rows);
        div()
            .id("sessions-column")
            .flex()
            .flex_col()
            .flex_none()
            .w(WIDTH)
            .border_r_1()
            .border_color(theme::LINE)
            .typography(theme::UI)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .h(HEADER_HEIGHT)
                    .pl(theme::SPACING_MD)
                    .pr(theme::SPACING_SM)
                    .typography(theme::UI_STRONG)
                    .text_color(theme::ON_SURFACE)
                    .child(div().child("Sessions").test_text("Sessions"))
                    .when(has_project, |header| header.child(add_button())),
            )
            .child(rows.flex_1().min_h_0())
    }
}

fn add_button() -> Button {
    let line = || div().absolute().bg(theme::ON_SURFACE_SECONDARY);
    let middle = (PLUS_SIZE - PLUS_LINE) / 2.;
    button::icon("new-session", "New session")
        .child(
            div()
                .relative()
                .size(PLUS_SIZE)
                .child(line().left(middle).w(PLUS_LINE).h_full())
                .child(line().top(middle).h(PLUS_LINE).w_full()),
        )
        .on_click(button::first_click(|_, window, cx| {
            window.dispatch_action(Box::new(NewSession), cx);
        }))
}

fn project(name: SharedString) -> Div {
    div()
        .flex()
        .items_end()
        .w_full()
        .h(ROW_HEIGHT)
        .pb_0p5()
        .px(theme::SPACING_MD)
        .text_color(theme::ON_SURFACE_MUTED)
        .child(div().truncate().child(name.clone()).test_text(name))
}

fn session(
    summary: &SessionSummary,
    project: &str,
    shown: Option<SessionId>,
    cx: &mut Context<Workspace>,
) -> AnyElement {
    let id = summary.id;
    let is_shown = shown == Some(id);
    let title = SharedString::from(summary.title.clone());
    let label = session_list::status(summary);
    let label_colour = if summary.activity.needs_user() {
        theme::PRIMARY
    } else {
        theme::ON_SURFACE_MUTED
    };
    let spoken = if is_shown {
        format!("{title}, {project}, {label}, open")
    } else {
        format!("{title}, {project}, {label}")
    };
    let go_there = cx.listener(move |workspace, _, window, cx| {
        workspace.go_to(id, window, cx);
    });
    let row = Button::new(SharedString::from(format!("{id:?}")))
        .accessibility_label(spoken)
        .flex()
        .items_center()
        .gap(theme::SPACING_SM)
        .h(ROW_HEIGHT)
        .px(theme::SPACING_SM)
        .rounded(theme::ROUNDED_SM)
        .hover(|style| style.bg(theme::SURFACE_SELECTED))
        .focus_visible(|style| style.border_1().border_color(theme::ON_SURFACE))
        .when(is_shown, |row| {
            row.bg(theme::SURFACE_SELECTED)
                .typography(theme::UI_STRONG)
                .text_color(theme::ON_SURFACE)
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(title.clone())
                .test_text(title),
        )
        .child(
            div()
                .flex_none()
                .typography(theme::UI)
                .text_color(label_colour)
                .child(label.clone())
                .test_text(label),
        )
        .on_click(go_there);
    div().px(theme::SPACING_SM).child(row).into_any_element()
}
