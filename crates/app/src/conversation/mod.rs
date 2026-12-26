#[cfg(test)]
mod a_long_conversation_builds_no_more_rows;
mod activity;
mod approval;
mod formatted_replies;
mod message_box;
mod rows;

use crate::{
    button,
    theme::{self, TypographyExt},
};
use formatted_replies::FormattedReplies;
use gpui_kit::{
    App, Context, Div, Entity, FollowMode, IntoElement, ListAlignment, ListState, ParentElement,
    Pixels, Render, SharedString, Styled, Subscription, Task, Window,
    base::input::{InputEvent, TextareaState},
    div, list, px,
};
use providers::{Agent, Events, Provider};
use session_model::{Answer, Event, Session, Status};
use std::{future::Future, mem, path::PathBuf, rc::Rc, sync::Arc};

const COLUMN_WIDTH: Pixels = px(780.);
const DRAWN_BEYOND_THE_EDGES: Pixels = px(400.);

pub struct Conversation {
    provider: Rc<Provider>,
    folder: PathBuf,
    message: Entity<TextareaState>,
    rows: ListState,
    stage: Stage,
    _subscriptions: [Subscription; 2],
}

enum Stage {
    Unstarted,
    Started {
        session: Session,
        replies: FormattedReplies,
        agent: Agent,
        _listening: Task<()>,
    },
}

impl Conversation {
    pub fn new(
        provider: Rc<Provider>,
        folder: PathBuf,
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
            cx.on_app_quit(|conversation, _| conversation.stop()),
        ];
        let rows = ListState::new(0, ListAlignment::Top, DRAWN_BEYOND_THE_EDGES);
        let conversation = cx.weak_entity();
        rows.set_item_measurement_readiness(move |index, cx| {
            conversation
                .upgrade()
                .is_none_or(|conversation| conversation.read(cx).has_its_full_height(index, cx))
        });
        Self {
            provider,
            folder,
            message,
            rows,
            stage: Stage::Unstarted,
            _subscriptions: subscriptions,
        }
    }

    pub fn is_unstarted(&self) -> bool {
        match self.stage {
            Stage::Unstarted => true,
            Stage::Started { .. } => false,
        }
    }

    pub fn folder_name(&self) -> SharedString {
        self.folder
            .file_name()
            .unwrap_or(self.folder.as_os_str())
            .to_string_lossy()
            .into_owned()
            .into()
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let request: Arc<str> = self.message.read(cx).value().trim().into();
        if request.is_empty() {
            return;
        }
        match &mut self.stage {
            Stage::Unstarted => {
                let (agent, events) = self.provider.start(self.folder.clone(), request.clone());
                let session = Session::start(request);
                self.rows.reset(rows::count(&session));
                self.stage = Stage::Started {
                    session,
                    replies: FormattedReplies::default(),
                    agent,
                    _listening: Self::listen(events, cx),
                };
            }
            Stage::Started { session, agent, .. } => {
                let Some(line) = agent.free_line() else {
                    return;
                };
                let next = session.entries().len();
                if session.send(request.clone()).is_err() {
                    return;
                }
                line.send(request);
                self.rows.splice(next..next + 1, 2);
            }
        }
        self.rows.set_follow_mode(FollowMode::Tail);
        self.message
            .update(cx, |message, cx| message.set_value("", window, cx));
        cx.notify();
    }

    pub fn is_in_a_turn(&self) -> bool {
        match &self.stage {
            Stage::Unstarted => false,
            Stage::Started { session, .. } => match session.status() {
                Status::Answering | Status::FollowingUp => true,
                Status::Ready | Status::Ended { .. } => false,
            },
        }
    }

    pub fn stop_turn(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_in_a_turn()
            && let Stage::Started { agent, .. } = &self.stage
            && let Some(line) = agent.free_line()
        {
            line.stop_turn();
        }
        self.focus_message(window, cx);
    }

    fn answer(
        &mut self,
        approval: Arc<str>,
        answer: Answer,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Stage::Started { session, agent, .. } = &mut self.stage
            && let Some(line) = agent.free_line()
            && session.answer(&approval, &answer)
        {
            line.answer(approval, answer);
            cx.notify();
        }
        self.focus_message(window, cx);
    }

    fn focus_message(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.message
            .update(cx, |message, cx| message.focus(window, cx));
    }

    fn listen(mut events: Events, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |conversation, cx| {
            while let Some(news) = events.next().await {
                conversation
                    .update(cx, |conversation, cx| {
                        conversation.show(news);
                        cx.notify();
                    })
                    .ok();
            }
        })
    }

    fn show(&mut self, news: Vec<Event>) {
        let Stage::Started { session, .. } = &mut self.stage else {
            return;
        };
        let entries_before = session.entries().len();
        let first_changed = news
            .into_iter()
            .map(|event| session.apply(event))
            .fold(entries_before, usize::min);
        let new_entries = session.entries().len() - entries_before;
        self.rows
            .splice(entries_before..entries_before, new_entries);
        self.rows
            .remeasure_items(first_changed..rows::count(session));
    }

    fn has_its_full_height(&self, row: usize, cx: &App) -> bool {
        match &self.stage {
            Stage::Unstarted => true,
            Stage::Started { replies, .. } => replies.is_formatted(row, cx),
        }
    }

    fn start_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stage = Stage::Unstarted;
        self.rows.reset(0);
        self.focus_message(window, cx);
        cx.notify();
    }

    fn stop(&mut self) -> impl Future<Output = ()> + use<> {
        let stopping = match mem::replace(&mut self.stage, Stage::Unstarted) {
            Stage::Unstarted => None,
            Stage::Started { agent, .. } => Some(agent.stop()),
        };
        async {
            if let Some(stopping) = stopping {
                stopping.await;
            }
        }
    }

    fn render_message_box(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let button = if self.is_in_a_turn() {
            let stop = cx.listener(|conversation, (), window, cx| {
                conversation.stop_turn(window, cx);
            });
            message_box::stop_button()
                .on_click(button::first_click(move |window, cx| stop(&(), window, cx)))
        } else {
            let has_text = !self.message.read(cx).value().trim().is_empty();
            let send = cx.listener(|conversation, _, window, cx| conversation.send(window, cx));
            message_box::send_button(has_text).on_click(send)
        };
        message_box::message_box(&self.message, self.render_approval(cx), button)
    }

    fn render_approval(&self, cx: &mut Context<Self>) -> Option<Div> {
        let Stage::Started { session, .. } = &self.stage else {
            return None;
        };
        let (first, others) = session.approvals().split_first()?;
        let id = first.id.clone();
        let conversation = cx.entity();
        Some(approval::approval(
            first,
            others.len(),
            move |answer, window, cx| {
                conversation.update(cx, |conversation, cx| {
                    conversation.answer(id.clone(), answer, window, cx);
                });
            },
        ))
    }
}

impl Render for Conversation {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let footer = match &self.stage {
            Stage::Unstarted => self.render_message_box(cx).into_any_element(),
            Stage::Started { session, .. } => match session.status() {
                Status::Ready | Status::Answering | Status::FollowingUp => {
                    self.render_message_box(cx).into_any_element()
                }
                Status::Ended { reason } => {
                    let start_again = cx.listener(|conversation, _, window, cx| {
                        conversation.start_again(window, cx);
                    });
                    div()
                        .flex()
                        .items_center()
                        .gap(theme::SPACING_MD)
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .typography(theme::BODY)
                                .child(rows::text("why-it-ended", reason)),
                        )
                        .child(
                            button::secondary("new-session", "New session").on_click(start_again),
                        )
                        .into_any_element()
                }
            },
        };
        let rows = list(
            self.rows.clone(),
            cx.processor(|conversation, index, _, cx| match &mut conversation.stage {
                Stage::Unstarted => div().into_any_element(),
                Stage::Started {
                    session, replies, ..
                } => rows::row(session, replies, conversation.provider.name(), index, cx),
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
