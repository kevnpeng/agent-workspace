use super::{LiveConversation, Loading, Showing, Unsent, Workspace};
use crate::{
    conversation::Conversation,
    message_box::{MessageBox, Submitted},
    new_session::NewSession,
};
use agent_core::{Layout, LiveSession, Project, SessionId, SessionSummary, StorageError, Worktree};
use gpui_kit::{AppContext, Context, Entity, Window};
use session_model::{Activity, SavedSession};

impl Workspace {
    pub(super) fn show_new_session(
        &mut self,
        project: Project,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let session = if let Some(unsent) = &self.unsent {
            let session = unsent.session.clone();
            session.update(cx, |session, _| session.project = project);
            session
        } else {
            let message = cx.new(|cx| MessageBox::new(self.provider.name(), window, cx));
            let submitted = cx.subscribe_in(
                &message,
                window,
                |workspace, _, Submitted(request), window, cx| {
                    workspace.start_session(request, window, cx);
                },
            );
            let writer = self.writer.clone();
            let session = cx.new(|_| NewSession::new(project, message, writer));
            self.unsent = Some(Unsent {
                session: session.clone(),
                _submitted: submitted,
            });
            session
        };
        self.show(Showing::NewSession(session), window, cx);
    }

    fn start_session(&mut self, request: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(unsent) = self.unsent.take() else {
            return;
        };
        let request = request.trim();
        let project = unsent.session.read(cx).project.clone();
        let worktree = Worktree::new(project, &self.worktrees, request);
        let storage = self.writer.read(cx).storage().clone();
        let (session, preparation) =
            LiveSession::start(self.provider.clone(), storage, worktree, request.into());
        let conversation = self.keep_live(session, window, cx);
        conversation.update(cx, |conversation, cx| {
            conversation.prepare(preparation, window, cx);
        });
        self.sessions
            .update(conversation.read(cx).session().summary());
        self.show(Showing::Conversation(conversation), window, cx);
    }

    pub(super) fn go_to(&mut self, id: SessionId, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(live) = self.find_live(cx, |conversation| conversation.session().id() == id) {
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
                let storage = self.writer.read(cx).storage().clone();
                let restored = LiveSession::restore(self.provider.clone(), storage, session, saved);
                Showing::Conversation(self.keep_live(restored, window, cx))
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
        session: LiveSession,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<Conversation> {
        let writer = self.writer.clone();
        let conversation = cx.new(|cx| Conversation::new(session, writer, window, cx));
        self.live.push(LiveConversation {
            conversation: conversation.clone(),
            _changes: cx.observe(&conversation, Self::conversation_changed),
        });
        conversation
    }

    fn conversation_changed(&mut self, conversation: Entity<Conversation>, cx: &mut Context<Self>) {
        let summary = conversation.read(cx).session().summary();
        let id = summary.id;
        let row_before = self.sessions.row_of(id);
        if self.sessions.update(summary) {
            if self.shown_session(cx) == Some(id) && self.sessions.row_of(id) != row_before {
                self.reveal_shown_session(cx);
            }
            cx.notify();
        }
        self.drop_finished(cx);
    }

    fn remember_shown_session(&mut self, cx: &mut Context<Self>) {
        if let Some(shown) = self.shown_session(cx) {
            let layout = Layout {
                open_session: Some(shown),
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
