#[cfg(test)]
mod a_long_conversation_builds_no_more_rows;
mod activity;
mod approval;
mod formatted_replies;
mod message_box;
mod on_screen;
mod rows;
mod running_agent;
mod saving;
mod summary;

use crate::{
    button,
    storage_writer::{StorageWriter, Written},
    theme::{self, TypographyExt},
};
use agent_core::{SessionId, SessionSummary, Storage};
use formatted_replies::FormattedReplies;
use gpui_kit::{
    App, Context, Div, Entity, FollowMode, IntoElement, ListAlignment, ListState, ParentElement,
    Pixels, Render, Styled, Subscription, Window,
    base::input::{InputEvent, TextareaState},
    div, list, px,
};
use providers::Provider;
use running_agent::RunningAgent;
use saving::OlderEntries;
use session_model::{Answer, Event, SavedSession, Session};
use std::{path::Path, rc::Rc, sync::Arc, time::SystemTime};

const COLUMN_WIDTH: Pixels = px(780.);
const DRAWN_BEYOND_THE_EDGES: Pixels = px(400.);

pub struct Conversation {
    provider: Rc<Provider>,
    storage: Storage,
    writer: Entity<StorageWriter>,
    folder: Arc<Path>,
    message: Entity<TextareaState>,
    rows: ListState,
    id: SessionId,
    started: Option<Started>,
    session: Session,
    is_on_screen: bool,
    replies: FormattedReplies,
    agent: Option<RunningAgent>,
    older: OlderEntries,
    _subscriptions: [Subscription; 3],
}

struct Started {
    title: Arc<str>,
    last_message: SystemTime,
}

impl Conversation {
    pub fn start(
        provider: Rc<Provider>,
        writer: Entity<StorageWriter>,
        folder: Arc<Path>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let id = writer.read(cx).storage().new_session();
        Self::new(
            provider,
            writer,
            folder,
            (id, Session::default()),
            window,
            cx,
        )
    }

    pub fn restore(
        provider: Rc<Provider>,
        writer: Entity<StorageWriter>,
        summary: SessionSummary,
        saved: SavedSession,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let session = (summary.id, Session::restore(saved));
        let mut conversation = Self::new(provider, writer, summary.folder, session, window, cx);
        conversation.started = Some(Started {
            title: summary.title,
            last_message: summary.last_message,
        });
        conversation
    }

    fn new(
        provider: Rc<Provider>,
        writer: Entity<StorageWriter>,
        folder: Arc<Path>,
        (id, session): (SessionId, Session),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let message = message_box::message(provider.name(), window, cx);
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
            rows::count(&session),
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
            provider,
            storage: writer.read(cx).storage().clone(),
            writer,
            folder,
            message,
            rows,
            id,
            started: None,
            session,
            is_on_screen: false,
            replies: FormattedReplies::default(),
            agent: None,
            older: OlderEntries::NotLoading,
            _subscriptions: subscriptions,
        }
    }

    pub fn move_to(&mut self, folder: Arc<Path>) {
        self.folder = folder;
    }

    pub fn is_in_a_turn(&self) -> bool {
        self.session.is_in_a_turn()
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let request: Arc<str> = self.message.read(cx).value().trim().into();
        if request.is_empty() {
            return;
        }
        let title = match &self.started {
            Some(started) => started.title.clone(),
            None => SessionSummary::title_for(&request),
        };
        let next = self.session.entries().len();
        if let Some(running) = &self.agent {
            let Some(line) = running.agent.free_line() else {
                return;
            };
            if self.session.send(request.clone()).is_err() {
                return;
            }
            line.send(request);
        } else {
            if self.session.send(request.clone()).is_err() {
                return;
            }
            self.agent = Some(self.start_agent(request, window, cx));
        }
        self.started = Some(Started {
            title,
            last_message: SystemTime::now(),
        });
        self.rows.splice(next..next + 1, 2);
        self.rows.set_follow_mode(FollowMode::Tail);
        self.message
            .update(cx, |message, cx| message.set_value("", window, cx));
        self.session_changed(cx);
    }

    pub fn stop_turn(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(running) = &self.agent
            && self.session.is_in_a_turn()
        {
            running.agent.stop_turn();
        }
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
        let Some(line) = self
            .agent
            .as_ref()
            .and_then(|running| running.agent.free_line())
        else {
            return;
        };
        let Some(approval) = self.session.answer(approval, answer) else {
            return;
        };
        line.answer(approval, answer);
        self.session_changed(cx);
    }

    pub fn focus_message(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.message
            .update(cx, |message, cx| message.focus(window, cx));
    }

    fn show(&mut self, news: Vec<Event>, window: &mut Window, cx: &mut Context<Self>) {
        if news.iter().any(Event::ends_the_agent) {
            self.agent = None;
        }
        let entries_before = self.session.entries().len();
        let first_changed = news
            .into_iter()
            .map(|event| self.session.apply(event))
            .fold(entries_before, usize::min);
        let new_entries = self.session.entries().len() - entries_before;
        self.rows
            .splice(entries_before..entries_before, new_entries);
        self.rows
            .remeasure_items(first_changed..rows::count(&self.session));
        if let Some(request) = self.session.take_undelivered() {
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
            .is_formatted(self.session.first_loaded() + row, cx)
    }

    fn render_message_box(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let button = if self.is_in_a_turn() {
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
        let (first, others) = self.session.approvals().split_first()?;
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
                let name = conversation.provider.name();
                rows::row(
                    &conversation.session,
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
