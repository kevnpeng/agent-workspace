#[cfg(test)]
mod a_long_conversation_builds_no_more_rows;
mod activity;
mod approval;
mod following_the_agent;
mod formatted_replies;
mod message_box;
mod on_screen;
mod rows;
mod saving;

use crate::{
    button,
    storage_writer::{StorageWriter, Written},
    theme::{self, TypographyExt},
};
use agent_core::{LiveSession, Sent};
use following_the_agent::FollowingTheAgent;
use formatted_replies::FormattedReplies;
use gpui_kit::{
    App, Context, Div, Entity, FollowMode, IntoElement, ListAlignment, ListState, ParentElement,
    Pixels, Render, SharedString, Styled, Subscription, Window,
    base::input::{InputEvent, TextareaState},
    div, list, px,
};
use session_model::{Answer, Event};
use std::{path::Path, sync::Arc};

const COLUMN_WIDTH: Pixels = px(780.);
const DRAWN_BEYOND_THE_EDGES: Pixels = px(400.);

pub struct Conversation {
    session: LiveSession,
    writer: Entity<StorageWriter>,
    message: Entity<TextareaState>,
    rows: ListState,
    is_on_screen: bool,
    replies: FormattedReplies,
    following: FollowingTheAgent,
    _subscriptions: [Subscription; 3],
}

impl Conversation {
    pub fn new(
        session: LiveSession,
        writer: Entity<StorageWriter>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let message = message_box::message(session.agent_name(), window, cx);
        let subscriptions = [
            cx.subscribe_in(&message, window, |conversation, _, event, window, cx| {
                if let InputEvent::PressEnter { shift: false, .. } = event {
                    conversation.send(window, cx);
                }
            }),
            cx.subscribe(&writer, |conversation, _, _: &Written, cx| {
                conversation.forget_old_entries(cx);
            }),
            cx.on_app_quit(Self::close),
        ];
        let rows = ListState::new(
            rows::count(session.state()),
            ListAlignment::Top,
            DRAWN_BEYOND_THE_EDGES,
        );
        rows.set_follow_mode(FollowMode::Tail);
        let conversation = cx.weak_entity();
        rows.set_item_measurement_readiness(move |index, cx| {
            conversation
                .upgrade()
                .is_none_or(|conversation| conversation.read(cx).has_its_full_height(index, cx))
        });
        Self {
            session,
            writer,
            message,
            rows,
            is_on_screen: false,
            replies: FormattedReplies::default(),
            following: FollowingTheAgent::default(),
            _subscriptions: subscriptions,
        }
    }

    pub fn session(&self) -> &LiveSession {
        &self.session
    }

    pub fn title(&self) -> SharedString {
        match self.session.summary() {
            Some(summary) => summary.title.into(),
            None => "New session".into(),
        }
    }

    pub fn move_to(&mut self, folder: Arc<Path>) {
        self.session.move_to(folder);
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = self.session.state().entries().len();
        let request = self.message.read(cx).value();
        match self.session.send(&request) {
            None => return,
            Some(Sent::ToTheRunningAgent) => {}
            Some(Sent::ToANewAgent(events)) => self.listen(events, window, cx),
        }
        self.rows.splice(next..next + 1, 2);
        self.rows.set_follow_mode(FollowMode::Tail);
        self.message
            .update(cx, |message, cx| message.set_value("", window, cx));
        self.session_changed(cx);
    }

    pub fn stop_turn(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.session.stop_turn();
        self.focus_message(window, cx);
    }

    fn answer(
        &mut self,
        approval: &str,
        answer: Answer,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus_message(window, cx);
        if self.session.answer(approval, answer) {
            self.session_changed(cx);
        }
    }

    pub fn focus_message(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.message
            .update(cx, |message, cx| message.focus(window, cx));
    }

    fn show(&mut self, news: Vec<Event>, window: &mut Window, cx: &mut Context<Self>) {
        let entries_before = self.session.state().entries().len();
        let changed = self.session.receive(news);
        let state = self.session.state();
        let new_entries = state.entries().len() - entries_before;
        self.rows
            .splice(entries_before..entries_before, new_entries);
        self.rows
            .remeasure_items(changed.first_entry..rows::count(state));
        if let Some(request) = changed.undelivered {
            self.write_draft(&request, window, cx);
        }
        if self.is_on_screen {
            self.session.mark_reviewed();
        }
        self.session_changed(cx);
    }

    fn session_changed(&mut self, cx: &mut Context<Self>) {
        self.rest_once_idle(cx);
        self.save(cx);
        cx.notify();
    }

    fn write_draft(&self, draft: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.message.update(cx, |message, cx| {
            if message.value().trim().is_empty() {
                message.set_value(draft.to_owned(), window, cx);
            }
        });
    }

    fn has_its_full_height(&self, row: usize, cx: &App) -> bool {
        self.replies
            .is_formatted(self.session.state().first_loaded() + row, cx)
    }

    fn render_message_box(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let button = if self.session.state().is_in_a_turn() {
            let stop = cx.listener(|conversation, _, window, cx| {
                conversation.stop_turn(window, cx);
            });
            message_box::stop_button().on_click(button::first_click(stop))
        } else {
            let has_text = !self.message.read(cx).value().trim().is_empty();
            let send = cx.listener(|conversation, _, window, cx| conversation.send(window, cx));
            message_box::send_button(has_text).on_click(send)
        };
        let problems = self.problems(cx).enumerate().map(|(index, problem)| {
            div()
                .pb_2()
                .typography(theme::BODY)
                .child(rows::text(("storage-problem", index), problem))
        });
        let problems: Vec<_> = problems.collect();
        div().children(problems).child(message_box::message_box(
            &self.message,
            self.render_approval(window, cx),
            button,
        ))
    }

    fn render_approval(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        let (first, others) = self.session.state().approvals().split_first()?;
        let id = first.id.clone();
        let conversation = cx.entity();
        Some(approval::approval(
            first,
            others.len(),
            move |answer, window, cx| {
                conversation.update(cx, |conversation, cx| {
                    conversation.answer(&id, answer, window, cx);
                });
            },
            window,
            cx,
        ))
    }
}

impl Render for Conversation {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let footer = self.render_message_box(window, cx);
        let rows = list(
            self.rows.clone(),
            cx.processor(|conversation, index, _, cx| {
                if index == 0 {
                    conversation.load_older(cx);
                }
                let name = conversation.session.agent_name();
                rows::row(
                    conversation.session.state(),
                    &mut conversation.replies,
                    name,
                    index,
                    cx,
                )
            }),
        );
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(rows.flex_1().min_h_0())
            .child(in_column(footer).flex_none().pt_2().pb_5())
    }
}

fn in_column(content: impl IntoElement) -> Div {
    div()
        .w_full()
        .flex()
        .justify_center()
        .px(theme::SPACING_LG)
        .child(div().w_full().max_w(COLUMN_WIDTH).min_w_0().child(content))
}
