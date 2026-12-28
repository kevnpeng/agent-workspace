#[cfg(test)]
mod a_hidden_session_leaves_memory;
mod last_time;
mod sessions_column;
mod switching;

use crate::{
    conversation::Conversation,
    menu::{self, NextSession, OpenProject, PreviousSession, StopTurn, ToggleSessions},
    message_screen::{message_screen, project_screen},
    new_session::NewSession,
    session_list::SessionList,
    storage_writer::{StorageWriter, Written},
    theme,
    title_bar::{sessions_button, title, title_bar},
};
use agent_core::{Layout, Project, SessionId, SessionSummary};
use gpui_kit::{
    App, AppContext, Context, Entity, FocusHandle, InteractiveElement, IntoElement, ParentElement,
    PathPromptOptions, PromptLevel, Render, SharedString, Styled, Subscription, Task,
    UniformListScrollHandle, Window, base::TextSelectionLayer, div, prelude::FluentBuilder,
};
use providers::Provider;
use std::{path::PathBuf, rc::Rc};

pub use last_time::LastTime;

pub struct Workspace {
    provider: Rc<Provider>,
    worktrees: PathBuf,
    writer: Entity<StorageWriter>,
    focus: FocusHandle,
    sessions: SessionList,
    session_rows: UniformListScrollHandle,
    layout: Layout,
    live: Vec<LiveConversation>,
    unsent: Option<Unsent>,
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

struct Unsent {
    session: Entity<NewSession>,
    _submitted: Subscription,
}

enum Showing {
    NoProject,
    NewSession(Entity<NewSession>),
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
        worktrees: PathBuf,
        project: Option<Project>,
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
            worktrees,
            writer,
            focus,
            sessions: SessionList::new(last_time.sessions),
            session_rows: UniformListScrollHandle::new(),
            layout: last_time.layout,
            live: Vec::new(),
            unsent: None,
            showing: Showing::NoProject,
            loading: None,
            _subscriptions: subscriptions,
        };
        if let Some(project) = project {
            workspace.show_new_session(project, window, cx);
        } else if let Some((session, saved)) = last_time.open {
            workspace.show_saved(session, saved, window, cx);
        }
        workspace
    }

    fn shown_session(&self, cx: &App) -> Option<SessionId> {
        match &self.showing {
            Showing::NoProject | Showing::NewSession(_) => None,
            Showing::Conversation(conversation) => Some(conversation.read(cx).session().id()),
            Showing::Unreadable { session, .. } => Some(session.id),
        }
    }

    fn heading(&self, cx: &App) -> Option<(SharedString, Project)> {
        match &self.showing {
            Showing::NoProject => None,
            Showing::NewSession(session) => {
                let project = session.read(cx).project.clone();
                Some(("New session".into(), project))
            }
            Showing::Conversation(conversation) => {
                let session = conversation.read(cx).session();
                let project = session.worktree().project.clone();
                Some((session.title().clone().into(), project))
            }
            Showing::Unreadable { session, .. } => {
                let project = session.worktree.project.clone();
                Some((session.title.clone().into(), project))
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
            Showing::NoProject | Showing::NewSession(_) | Showing::Unreadable { .. } => None,
        }
    }

    fn choose_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
            let name = folder.display().to_string();
            let project = cx.background_spawn(async move { Project::containing(&folder) });
            let project = project.await;
            workspace
                .update_in(cx, |workspace, window, cx| match project {
                    Ok(project) => workspace.show_new_session(project, window, cx),
                    Err(error) => {
                        let problem = format!("Marimba couldn't open {name} as a project");
                        let reason = error.to_string();
                        let warning = PromptLevel::Warning;
                        drop(window.prompt(warning, &problem, Some(&reason), &["OK"], cx));
                    }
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
            Showing::NewSession(session) => session.update(cx, |session, cx| {
                session.focus_message(window, cx);
            }),
            Showing::NoProject | Showing::Unreadable { .. } => window.focus(&self.focus, cx),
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
        let palette = theme::palette(cx);
        let shown_session = self.shown_session(cx);
        let heading = self.heading(cx);
        let title = heading
            .clone()
            .map(|(name, project)| title(name, self.sessions.label(&project), cx));
        let has_project = heading.is_some();
        let is_hidden = self.layout.sessions_are_hidden;
        let needs_user = is_hidden && self.sessions.needs_user_besides(shown_session);
        let content = match &self.showing {
            Showing::NoProject => project_screen(self.provider.name(), cx).into_any_element(),
            Showing::NewSession(session) => session.clone().into_any_element(),
            Showing::Conversation(conversation) => conversation.clone().into_any_element(),
            Showing::Unreadable { reason, .. } => message_screen(reason.clone()).into_any_element(),
        };
        div()
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .flex_col()
            .bg(palette.surface)
            .text_color(palette.on_surface_secondary)
            .on_action(cx.listener(|workspace, _: &OpenProject, window, cx| {
                workspace.choose_project(window, cx);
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
            .when_some(heading, |workspace, (_, project)| {
                workspace.on_action(cx.listener(
                    move |workspace, _: &menu::NewSession, window, cx| {
                        workspace.show_new_session(project.clone(), window, cx);
                    },
                ))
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
                title_bar(cx)
                    .child(sessions_button(!is_hidden, needs_user, cx))
                    .children(title),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .when(!is_hidden, |columns| {
                        columns.child(self.sessions_column(shown_session, has_project, cx))
                    })
                    .child(div().flex().flex_col().flex_1().min_w_0().child(content)),
            )
    }
}
