use super::Workspace;
use crate::{
    button,
    menu::NewSession,
    session_list::{self, Row},
    theme::{self, Palette, TypographyExt},
};
use agent_core::{SessionId, SessionSummary};
use gpui_kit::{
    AnyElement, App, Context, Div, InteractiveElement, IntoElement, ParentElement, Pixels,
    ScrollStrategy, SharedString, Styled,
    base::{Button, TestTextExt},
    div,
    prelude::FluentBuilder,
    px, uniform_list,
};
use session_model::Activity;
use std::ops::Range;

const WIDTH: Pixels = px(280.);
const HEADER_HEIGHT: Pixels = px(40.);
const ROW_HEIGHT: Pixels = px(32.);
const STATUS_HEIGHT: Pixels = px(20.);
const PLUS_SIZE: Pixels = px(11.);
const PLUS_LINE: Pixels = px(1.);
const ROW: &str = "session-row";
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
                    Row::Project(shown) => project(sessions.label(shown), cx).into_any_element(),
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
        let palette = theme::palette(cx);
        div()
            .id("sessions-column")
            .flex()
            .flex_col()
            .flex_none()
            .w(WIDTH)
            .bg(palette.surface_sidebar)
            .border_r_1()
            .border_color(palette.line)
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
                    .text_color(palette.on_surface)
                    .child(div().child("Sessions").test_text("Sessions"))
                    .when(has_project, |header| header.child(add_button(cx))),
            )
            .child(rows.flex_1().min_h_0())
    }
}

fn add_button(cx: &App) -> Button {
    let palette = theme::palette(cx);
    let line = || div().absolute().bg(palette.on_surface_secondary);
    let middle = (PLUS_SIZE - PLUS_LINE) / 2.;
    button::icon("new-session", "New session", cx)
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

fn project(name: SharedString, cx: &App) -> Div {
    let palette = theme::palette(cx);
    div()
        .flex()
        .items_end()
        .w_full()
        .h(ROW_HEIGHT)
        .pb_0p5()
        .px(theme::SPACING_MD)
        .typography(theme::LABEL)
        .text_color(palette.on_surface_muted)
        .child(div().truncate().child(name.clone()).test_text(name))
}

fn session(
    summary: &SessionSummary,
    project: &str,
    shown: Option<SessionId>,
    cx: &mut Context<Workspace>,
) -> AnyElement {
    let palette = theme::palette(cx);
    let id = summary.id;
    let is_shown = shown == Some(id);
    let title = SharedString::from(summary.title.clone());
    let label = session_list::status(summary);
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
        .typography(theme::UI)
        .group(ROW)
        .hover(move |style| style.bg(palette.surface_selected))
        .focus_visible(move |style| style.border_1().border_color(palette.on_surface))
        .when(is_shown, |row| {
            row.bg(palette.surface_selected)
                .typography(theme::UI_STRONG)
                .text_color(palette.on_surface)
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(title.clone())
                .test_text(title),
        )
        .child(status(summary.activity, label, is_shown, palette))
        .on_click(go_there);
    div().px(theme::SPACING_SM).child(row).into_any_element()
}

fn status(activity: Activity, label: SharedString, is_shown: bool, palette: Palette) -> Div {
    let status = div().flex_none().typography(theme::LABEL);
    let status = match activity {
        Activity::NeedsApproval | Activity::NeedsReview => status
            .h(STATUS_HEIGHT)
            .px_2()
            .rounded(theme::ROUNDED_SM)
            .bg(palette.primary)
            .text_color(palette.on_primary),
        Activity::Failed { .. } => status
            .typography(theme::LABEL_STRONG)
            .text_color(palette.failed),
        Activity::Working | Activity::Quiet if is_shown => {
            status.text_color(palette.on_surface_secondary)
        }
        Activity::Working | Activity::Quiet => status
            .text_color(palette.on_surface_muted)
            .group_hover(ROW, move |style| {
                style.text_color(palette.on_surface_secondary)
            }),
    };
    status.child(div().child(label.clone()).test_text(label))
}
