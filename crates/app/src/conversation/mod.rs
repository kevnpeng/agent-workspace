mod message_box;
mod turn;

use crate::{
    button,
    theme::{self, TypographyExt},
};
use gpui_kit::{
    Context, Entity, FollowMode, IntoElement, ListAlignment, ListState, ParentElement, Pixels,
    Render, SharedString, Styled, Subscription, Task, Window,
    base::input::{InputEvent, TextareaState},
    div, list, px,
};
use providers::{Agent, Events, Provider};
use session_model::{Session, Status};
use std::{future::Future, mem, path::PathBuf, rc::Rc, sync::Arc};

const COLUMN_WIDTH: Pixels = px(780.);
const DRAWN_BEYOND_THE_EDGES: Pixels = px(400.);

pub struct Conversation {
    provider: Rc<Provider>,
    folder: PathBuf,
    message: Entity<TextareaState>,
    turns: ListState,
    stage: Stage,
    _subscriptions: [Subscription; 3],
}

enum Stage {
    Unstarted,
    Started {
        session: Session,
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
            cx.observe(&message, |_, _, cx| cx.notify()),
            cx.subscribe_in(&message, window, |conversation, _, event, window, cx| {
                if let InputEvent::PressEnter { shift: false, .. } = event {
                    conversation.send(window, cx);
                }
            }),
            cx.on_app_quit(|conversation, _| conversation.stop()),
        ];
        Self {
            provider,
            folder,
            message,
            turns: ListState::new(0, ListAlignment::Top, DRAWN_BEYOND_THE_EDGES),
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
                self.stage = Stage::Started {
                    session: Session::start(request),
                    agent,
                    _listening: Self::listen(events, cx),
                };
                self.turns.reset(1);
            }
            Stage::Started { session, agent, .. } => {
                let next = session.turn_count();
                if session.send(request.clone()).is_err() {
                    return;
                }
                agent.send(request);
                self.turns.splice(next..next, 1);
            }
        }
        self.turns.set_follow_mode(FollowMode::Tail);
        self.message
            .update(cx, |message, cx| message.set_value("", window, cx));
        cx.notify();
    }

    fn listen(mut events: Events, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |conversation, cx| {
            while let Some(event) = events.next().await {
                conversation
                    .update(cx, |conversation, cx| {
                        if let Stage::Started { session, .. } = &mut conversation.stage {
                            session.apply(event);
                            let latest = session.turn_count() - 1;
                            conversation.turns.remeasure_items(latest..latest + 1);
                            cx.notify();
                        }
                    })
                    .ok();
            }
        })
    }

    fn start_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stage = Stage::Unstarted;
        self.turns.reset(0);
        self.message
            .update(cx, |message, cx| message.focus(window, cx));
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

    fn render_message_box(&self, can_send: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let can_send = can_send && !self.message.read(cx).value().trim().is_empty();
        message_box::message_box(
            &self.message,
            can_send,
            cx.listener(|conversation, _, window, cx| conversation.send(window, cx)),
        )
    }
}

impl Render for Conversation {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let footer = match &self.stage {
            Stage::Unstarted => self.render_message_box(true, cx).into_any_element(),
            Stage::Started { session, .. } => match session.status() {
                Status::Ready => self.render_message_box(true, cx).into_any_element(),
                Status::Answering | Status::FollowingUp => {
                    self.render_message_box(false, cx).into_any_element()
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
                                .child(turn::text("why-it-ended", reason)),
                        )
                        .child(
                            button::secondary("new-session", "New session").on_click(start_again),
                        )
                        .into_any_element()
                }
            },
        };
        let turns = list(
            self.turns.clone(),
            cx.processor(|conversation, index, _, _| match &conversation.stage {
                Stage::Unstarted => div().into_any_element(),
                Stage::Started { session, .. } => turn::turn(session, index).into_any_element(),
            }),
        );
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(turns.flex_1().min_h_0())
            .child(in_column(footer).flex_none().pt_2().pb_5())
    }
}

fn in_column(content: impl IntoElement) -> gpui_kit::Div {
    div()
        .w_full()
        .flex()
        .justify_center()
        .px(theme::SPACING_LG)
        .child(div().w_full().max_w(COLUMN_WIDTH).min_w_0().child(content))
}
