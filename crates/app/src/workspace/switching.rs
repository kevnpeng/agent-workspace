use super::{LiveConversation, Loading, Showing, Workspace};
use crate::conversation::Conversation;
use agent_core::{Layout, SessionId, SessionSummary, StorageError};
use gpui_kit::{AppContext, Context, Entity, Window};
use session_model::{Activity, SavedSession};
use std::{path::Path, sync::Arc};

impl Workspace {
    pub(super) fn start_session(
        &mut self,
        folder: Arc<Path>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let unstarted = self.find_live(cx, |conversation| !conversation.has_started());
        let conversation = if let Some(conversation) = unstarted {
            conversation.update(cx, |conversation, _| conversation.move_to(folder));
            conversation
        } else {
            let (provider, writer) = (self.provider.clone(), self.writer.clone());
            let new = cx.new(|cx| Conversation::start(provider, writer, folder, window, cx));
            self.keep_live(new, cx)
        };
        self.show(Showing::Conversation(conversation), window, cx);
    }

    pub(super) fn go_to(&mut self, id: SessionId, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(live) = self.find_live(cx, |conversation| conversation.id() == id) {
            self.show(Showing::Conversation(live), window, cx);
            return;
        }
        let Some(session) = self.sessions.find(id).cloned() else {
            return;
        };
        let storage = self.writer.read(cx).storage().clone();
        let saved = cx.background_spawn(async move { storage.load(id) });
        let task = cx.spawn_in(window, async move |workspace, cx| {
            let saved = saved.await;
            workspace
                .update_in(cx, |workspace, window, cx| {
                    workspace.show_saved(session, saved, window, cx);
                })
                .ok();
        });
        self.loading = Some(Loading {
            session: id,
            _task: task,
        });
    }

    pub(super) fn show_saved(
        &mut self,
        session: SessionSummary,
        saved: Result<SavedSession, StorageError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let showing = match saved {
            Ok(saved) => {
                let (provider, writer) = (self.provider.clone(), self.writer.clone());
                let restored = cx
                    .new(|cx| Conversation::restore(provider, writer, session, saved, window, cx));
                Showing::Conversation(self.keep_live(restored, cx))
            }
            Err(error) => {
                let session = SessionSummary {
                    activity: Activity::Quiet,
                    ..session
                };
                self.sessions.update(session.clone());
                Showing::Unreadable {
                    session,
                    reason: format!("Marimba couldn't open this session: {error}.").into(),
                }
            }
        };
        self.show(showing, window, cx);
    }

    fn show(&mut self, showing: Showing, window: &mut Window, cx: &mut Context<Self>) {
        self.loading = None;
        if let Showing::Conversation(conversation) = &self.showing {
            conversation.update(cx, |conversation, _| conversation.leave_screen());
        }
        if let Showing::Conversation(conversation) = &showing {
            conversation.update(cx, Conversation::enter_screen);
        }
        self.showing = showing;
        self.focus_what_is_shown(window, cx);
        self.reveal_shown_session(cx);
        self.remember_shown_session(cx);
        self.drop_finished(cx);
        cx.notify();
    }

    fn find_live(
        &self,
        cx: &Context<Self>,
        is_wanted: impl Fn(&Conversation) -> bool,
    ) -> Option<Entity<Conversation>> {
        let mut live = self.live.iter().map(|live| &live.conversation);
        live.find(|conversation| is_wanted(conversation.read(cx)))
            .cloned()
    }

    fn keep_live(
        &mut self,
        conversation: Entity<Conversation>,
        cx: &mut Context<Self>,
    ) -> Entity<Conversation> {
        self.live.push(LiveConversation {
            conversation: conversation.clone(),
            _changes: cx.observe(&conversation, Self::conversation_changed),
        });
        conversation
    }

    fn conversation_changed(&mut self, conversation: Entity<Conversation>, cx: &mut Context<Self>) {
        if let Some(summary) = conversation.read(cx).summary() {
            let id = summary.id;
            let row_before = self.sessions.row_of(id);
            if self.sessions.update(summary) {
                if self.shown_session(cx) == Some(id) && self.sessions.row_of(id) != row_before {
                    self.reveal_shown_session(cx);
                    self.remember_shown_session(cx);
                }
                cx.notify();
            }
        }
        self.drop_finished(cx);
    }

    fn remember_shown_session(&mut self, cx: &mut Context<Self>) {
        let shown = self.shown_session(cx);
        if let Some(listed) = shown.and_then(|id| self.sessions.find(id)) {
            let layout = Layout {
                open_session: Some(listed.id),
                ..self.layout
            };
            self.change_layout(layout, cx);
        }
    }

    pub(super) fn drop_finished(&mut self, cx: &Context<Self>) {
        self.live
            .retain(|live| !live.conversation.read(cx).can_be_dropped(cx));
    }
}
