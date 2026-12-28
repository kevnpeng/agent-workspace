#[cfg(test)]
mod a_long_conversation_builds_no_more_rows;
mod activity;
mod approval;
mod following_the_agent;
mod formatted_replies;
mod on_screen;
mod rows;
mod saving;

use crate::{
    button,
    message_box::{self, MessageBox, Submitted},
    notice::notice,
    scrolling,
    storage_writer::{StorageWriter, Written},
    theme,
};
use agent_core::{Began, Changed, LiveSession, Preparation, Prepared, Sent};
use following_the_agent::FollowingTheAgent;
use formatted_replies::FormattedReplies;
use gpui_kit::{
    App, AppContext, Context, Div, Entity, FollowMode, IntoElement, ListAlignment, ListState,
    ParentElement, Pixels, Render, SharedString, Styled, Subscription, Window, div, list, px,
};
use session_model::{Answer, Event};

const DRAWN_BEYOND_THE_EDGES: Pixels = px(400.);
const MOST_FOR_NOTICES: f32 = 0.25;
const ROOM_FOR_AN_APPROVAL: Pixels = px(400.);
const SHORTEST_NOTICE: Pixels = px(44.);

pub struct Conversation {
    session: LiveSession,
    writer: Entity<StorageWriter>,
    message: Entity<MessageBox>,
    rows: ListState,
    is_on_screen: bool,
    replies: FormattedReplies,
    following: Option<FollowingTheAgent>,
    _subscriptions: [Subscription; 3],
}

impl Conversation {
    pub fn new(
        mut session: LiveSession,
        writer: Entity<StorageWriter>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let message = cx.new(|cx| MessageBox::new(session.agent_name(), window, cx));
        if let Some(draft) = session.take_undelivered() {
            message.update(cx, |message, cx| message.write_draft(&draft, window, cx));
        }
        let subscriptions = [
            cx.subscribe_in(
                &message,
                window,
                |conversation, _, Submitted(request), window, cx| {
                    conversation.send(request, window, cx);
                },
            ),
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
            following: None,
            _subscriptions: subscriptions,
        }
    }

    pub fn session(&self) -> &LiveSession {
        &self.session
    }

    fn send(&mut self, request: &str, window: &mut Window, cx: &mut Context<Self>) {
        let next = self.session.state().entries().len();
        match self.session.send(request) {
            None => return,
            Some(Sent::ToTheRunningAgent) => {}
            Some(Sent::ToANewAgent(events)) => self.follow_the_agent(events, window, cx),
            Some(Sent::OncePrepared(preparation)) => self.prepare(preparation, window, cx),
        }
        self.rows.splice(next..next + 1, 2);
        self.rows.set_follow_mode(FollowMode::Tail);
        self.message
            .update(cx, |message, cx| message.clear(window, cx));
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

    fn dismiss_setup_notice(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.session.dismiss_setup_notice(index);
        self.focus_message(window, cx);
        cx.notify();
    }

    pub fn focus_message(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.message
            .update(cx, |message, cx| message.focus(window, cx));
    }

    pub fn prepare(
        &mut self,
        preparation: Preparation,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let prepared = cx.background_spawn(async move { preparation.run() });
        cx.spawn_in(window, async move |conversation, cx| {
            let prepared = prepared.await;
            conversation
                .update_in(cx, |conversation, window, cx| {
                    conversation.finish_preparing(prepared, window, cx);
                })
                .ok();
        })
        .detach();
    }

    fn finish_preparing(
        &mut self,
        prepared: Prepared,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.session.finish_preparing(prepared) {
            Began::Working(events) => {
                self.follow_the_agent(events, window, cx);
                cx.notify();
            }
            Began::Nothing(changed) => self.show_changes(changed, window, cx),
        }
    }

    fn show(&mut self, news: Vec<Event>, window: &mut Window, cx: &mut Context<Self>) {
        let changed = self.session.receive(news);
        self.show_changes(changed, window, cx);
    }

    fn show_changes(&mut self, changed: Changed, window: &mut Window, cx: &mut Context<Self>) {
        let end = changed.entries_before;
        self.rows.splice(end..end, changed.new_entries);
        self.rows
            .remeasure_items(changed.first_entry..rows::count(self.session.state()));
        if let Some(request) = changed.undelivered {
            self.message
                .update(cx, |message, cx| message.write_draft(&request, window, cx));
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
            let stop = cx.listener(|conversation: &mut Self, _, window, cx| {
                conversation.stop_turn(window, cx);
            });
            message_box::stop_button(stop, cx)
        } else {
            message_box::send_button(&self.message, cx)
        };
        let approval = self.render_approval(window, cx);
        let notices = self.render_notices(window, cx);
        message_box::footer(notices, &self.message, approval, button, cx)
    }

    fn render_notices(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        let older = self.session.why_older_is_missing();
        let older = older.map(|older| notice("older", older, None, cx));
        let setup = self.session.setup_notices().iter().enumerate();
        let setup = setup.map(|(index, setup)| {
            let id = format!("setup {index}");
            let dismiss = cx.listener(move |conversation: &mut Self, _, window, cx| {
                conversation.dismiss_setup_notice(index, window, cx);
            });
            let dismiss =
                button::secondary(SharedString::from(format!("dismiss {id}")), "Dismiss", cx)
                    .on_click(button::first_click(dismiss));
            notice(&id, setup, Some(dismiss), cx)
        });
        let unsaved = self.writer.read(cx).problem();
        let unsaved = unsaved.map(|unsaved| notice("unsaved", unsaved, None, cx));
        let notices: Vec<_> = older.into_iter().chain(setup).chain(unsaved).collect();
        let height = window.viewport_size().height;
        let room = if self.session.state().approvals().is_empty() {
            height
        } else {
            height - ROOM_FOR_AN_APPROVAL
        };
        let tallest = room * MOST_FOR_NOTICES;
        (!notices.is_empty() && tallest >= SHORTEST_NOTICE).then(|| {
            let notices = div().pr(theme::SPACING_MD).children(notices);
            scrolling::at_most(tallest, "notices".into(), notices, window, cx)
                .mr(-theme::SPACING_MD)
        })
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
            .child(footer)
    }
}
