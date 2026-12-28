#[cfg(test)]
mod a_hidden_session_leaves_memory;
mod last_time;
mod sessions_column;
mod switching;

use crate::{
    conversation::Conversation,
    menu::{NewSession, NextSession, OpenFolder, PreviousSession, StopTurn, ToggleSessions},
    message_screen::{folder_screen, message_screen},
    session_list::SessionList,
    storage_writer::{StorageWriter, Written},
    theme,
    title_bar::{sessions_button, title, title_bar},
};
use agent_core::{Layout, SessionId, SessionSummary};
use gpui_kit::{
    App, AppContext, Context, Entity, FocusHandle, InteractiveElement, IntoElement, ParentElement,
    PathPromptOptions, Render, SharedString, Styled, Subscription, Task, UniformListScrollHandle,
    Window, base::TextSelectionLayer, div, prelude::FluentBuilder,
};
use providers::Provider;
use std::{
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
};

pub use last_time::LastTime;

pub struct Workspace {
    provider: Rc<Provider>,
    writer: Entity<StorageWriter>,
    focus: FocusHandle,
    sessions: SessionList,
    session_rows: UniformListScrollHandle,
    layout: Layout,
    live: Vec<LiveConversation>,
    showing: Showing,
    loading: Option<Loading>,
    _subscriptions: [Subscription; 2],
}

struct Loading {
    session: SessionId,
    _task: Task<()>,
}

struct LiveConversation {
    conversation: Entity<Conversation>,
    _changes: Subscription,
}

enum Showing {
    NoFolder,
    Conversation(Entity<Conversation>),
    Unreadable {
        session: SessionSummary,
        reason: SharedString,
    },
}

impl Workspace {
    pub fn new(
        provider: Provider,
        last_time: LastTime,
        folder: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let writer = cx.new(|_| StorageWriter::new(last_time.storage));
        let subscriptions = [
            cx.on_focus_lost(window, |_, window, cx| {
                cx.defer_in(window, |workspace, window, cx| {
                    workspace.focus_what_is_shown(window, cx);
                });
            }),
            cx.subscribe(&writer, |workspace, _, _: &Written, cx| {
                workspace.drop_finished(cx);
            }),
        ];
        let mut workspace = Self {
            provider: Rc::new(provider),
            writer,
            focus,
            sessions: SessionList::new(last_time.sessions),
            session_rows: UniformListScrollHandle::new(),
            layout: last_time.layout,
            live: Vec::new(),
            showing: Showing::NoFolder,
            loading: None,
            _subscriptions: subscriptions,
        };
        if let Some(folder) = folder {
            workspace.start_session(folder.into(), window, cx);
        } else if let Some((session, saved)) = last_time.open {
            workspace.show_saved(session, saved, window, cx);
        }
        workspace
    }

    fn shown_session(&self, cx: &App) -> Option<SessionId> {
        match &self.showing {
            Showing::NoFolder => None,
            Showing::Conversation(conversation) => Some(conversation.read(cx).session().id()),
            Showing::Unreadable { session, .. } => Some(session.id),
        }
    }

    fn heading(&self, cx: &App) -> Option<(SharedString, Arc<Path>)> {
        match &self.showing {
            Showing::NoFolder => None,
            Showing::Conversation(conversation) => {
                let conversation = conversation.read(cx);
                Some((
                    conversation.title(),
                    conversation.session().folder().clone(),
                ))
            }
            Showing::Unreadable { session, .. } => {
                Some((session.title.clone().into(), session.folder.clone()))
            }
        }
    }

    fn next_from(&self, cx: &App) -> Option<SessionId> {
        let loading = self.loading.as_ref().map(|loading| loading.session);
        loading.or_else(|| self.shown_session(cx))
    }

    fn conversation_in_a_turn(&self, cx: &App) -> Option<Entity<Conversation>> {
        match &self.showing {
            Showing::Conversation(conversation) => {
                let session = conversation.read(cx).session();
                session.state().is_in_a_turn().then(|| conversation.clone())
            }
            Showing::NoFolder | Showing::Unreadable { .. } => None,
        }
    }

    fn choose_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let choice = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Open".into()),
        });
        cx.spawn_in(window, async move |workspace, cx| {
            let Ok(Ok(Some(mut folders))) = choice.await else {
                return;
            };
            let Some(folder) = folders.pop() else {
                return;
            };
            workspace
                .update_in(cx, |workspace, window, cx| {
                    workspace.start_session(folder.into(), window, cx);
                })
                .ok();
        })
        .detach();
    }

    fn toggle_sessions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let layout = Layout {
            sessions_are_hidden: !self.layout.sessions_are_hidden,
            ..self.layout
        };
        self.change_layout(layout, cx);
        self.focus_what_is_shown(window, cx);
        cx.notify();
    }

    fn focus_what_is_shown(&self, window: &mut Window, cx: &mut Context<Self>) {
        match &self.showing {
            Showing::Conversation(conversation) => conversation.update(cx, |conversation, cx| {
                conversation.focus_message(window, cx);
            }),
            Showing::NoFolder | Showing::Unreadable { .. } => window.focus(&self.focus, cx),
        }
    }

    fn change_layout(&mut self, layout: Layout, cx: &mut Context<Self>) {
        if layout == self.layout {
            return;
        }
        self.layout = layout;
        self.writer.update(cx, |writer, cx| {
            writer.storage().change_layout(layout);
            writer.write_changes(cx);
        });
    }
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown_session = self.shown_session(cx);
        let heading = self.heading(cx);
        let title = heading
            .clone()
            .map(|(name, folder)| title(name, self.sessions.folder_label(&folder)));
        let is_hidden = self.layout.sessions_are_hidden;
        let needs_user = is_hidden && self.sessions.needs_user_besides(shown_session);
        let content = match &self.showing {
            Showing::NoFolder => folder_screen(self.provider.name()).into_any_element(),
            Showing::Conversation(conversation) => conversation.clone().into_any_element(),
            Showing::Unreadable { reason, .. } => message_screen(reason.clone()).into_any_element(),
        };
        div()
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::SURFACE)
            .text_color(theme::ON_SURFACE_SECONDARY)
            .on_action(cx.listener(|workspace, _: &OpenFolder, window, cx| {
                workspace.choose_folder(window, cx);
            }))
            .on_action(cx.listener(|workspace, _: &ToggleSessions, window, cx| {
                workspace.toggle_sessions(window, cx);
            }))
            .on_action(cx.listener(|workspace, _: &NextSession, window, cx| {
                if let Some(next) = workspace.sessions.after(workspace.next_from(cx)) {
                    workspace.go_to(next, window, cx);
                }
            }))
            .on_action(cx.listener(|workspace, _: &PreviousSession, window, cx| {
                if let Some(previous) = workspace.sessions.before(workspace.next_from(cx)) {
                    workspace.go_to(previous, window, cx);
                }
            }))
            .when_some(heading, |workspace, (_, folder)| {
                workspace.on_action(cx.listener(move |workspace, _: &NewSession, window, cx| {
                    workspace.start_session(folder.clone(), window, cx);
                }))
            })
            .when_some(
                self.conversation_in_a_turn(cx),
                |workspace, conversation| {
                    workspace.on_action(move |_: &StopTurn, window, cx| {
                        conversation
                            .update(cx, |conversation, cx| conversation.stop_turn(window, cx));
                    })
                },
            )
            .child(TextSelectionLayer)
            .child(
                title_bar()
                    .child(sessions_button(!is_hidden, needs_user))
                    .children(title),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .when(!is_hidden, |columns| {
                        columns.child(self.sessions_column(shown_session, cx))
                    })
                    .child(div().flex().flex_col().flex_1().min_w_0().child(content)),
            )
    }
}
