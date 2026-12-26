use crate::{
    conversation::Conversation,
    folder_screen::{folder_screen, message_screen},
    menu::{NewSession, OpenFolder, StopTurn},
    theme,
    title_bar::{self, title_bar},
};
use agent_core::{LastSession, SessionId, Storage, StorageError};
use gpui_kit::{
    App, AppContext, Context, Entity, FocusHandle, InteractiveElement, IntoElement, ParentElement,
    PathPromptOptions, Render, SharedString, Styled, Window, base::TextSelectionLayer, div,
    prelude::FluentBuilder,
};
use providers::Provider;
use session_model::{SavedSession, Session};
use std::{
    path::{Path, PathBuf},
    process,
    rc::Rc,
};

struct Workspace {
    provider: Rc<Provider>,
    focus: FocusHandle,
    screen: Screen,
}

enum Screen {
    Opening,
    CannotOpen {
        reason: SharedString,
    },
    Open {
        storage: Storage,
        conversation: Option<Entity<Conversation>>,
    },
}

struct LastTime {
    storage: Storage,
    session: Option<(LastSession, Result<SavedSession, StorageError>)>,
}

impl LastTime {
    fn load(sessions: &Path) -> Result<Self, StorageError> {
        let storage = Storage::open(sessions)?;
        let session = storage.last_session()?.map(|last| {
            let saved = storage.load(last.id);
            (last, saved)
        });
        Ok(Self { storage, session })
    }
}

impl Workspace {
    fn new(
        provider: Provider,
        sessions: PathBuf,
        folder: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let file = sessions.clone();
        let last_time = cx.background_spawn(async move { LastTime::load(&file) });
        cx.spawn_in(window, async move |workspace, cx| {
            let last_time = last_time.await.map_err(|error| {
                let file = sessions.display();
                format!("Marimba couldn't open your sessions in {file}: {error}.")
            });
            workspace
                .update_in(cx, |workspace, window, cx| {
                    workspace.finish_opening(last_time, folder, window, cx);
                })
                .ok();
        })
        .detach();
        Self {
            provider: Rc::new(provider),
            focus,
            screen: Screen::Opening,
        }
    }

    fn finish_opening(
        &mut self,
        last_time: Result<LastTime, String>,
        folder: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.notify();
        let LastTime { storage, session } = match last_time {
            Ok(last_time) => last_time,
            Err(reason) => {
                let reason = reason.into();
                self.screen = Screen::CannotOpen { reason };
                return;
            }
        };
        if let Some(folder) = folder {
            self.start_session(storage, folder, window, cx);
            return;
        }
        match session {
            Some((LastSession { id, folder }, Ok(saved))) => {
                let session = (id, Session::restore(saved));
                self.show_conversation(storage, folder, session, window, cx);
            }
            Some((LastSession { folder, .. }, Err(error))) => {
                let conversation = self.start_session(storage, folder, window, cx);
                conversation.update(cx, |conversation, cx| {
                    conversation.could_not_restore(&error, cx);
                });
            }
            None => {
                self.screen = Screen::Open {
                    storage,
                    conversation: None,
                };
            }
        }
    }

    fn conversation(&self) -> Option<&Entity<Conversation>> {
        match &self.screen {
            Screen::Open { conversation, .. } => conversation.as_ref(),
            Screen::Opening | Screen::CannotOpen { .. } => None,
        }
    }

    fn storage_if_free(&self, cx: &App) -> Option<&Storage> {
        match &self.screen {
            Screen::Open {
                storage,
                conversation,
            } => conversation
                .as_ref()
                .is_none_or(|conversation| conversation.read(cx).is_idle())
                .then_some(storage),
            Screen::Opening | Screen::CannotOpen { .. } => None,
        }
    }

    fn conversation_in_a_turn(&self, cx: &App) -> Option<Entity<Conversation>> {
        let conversation = self.conversation()?;
        conversation
            .read(cx)
            .is_in_a_turn()
            .then(|| conversation.clone())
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
                    workspace.show_folder(folder, window, cx);
                })
                .ok();
        })
        .detach();
    }

    fn show_folder(&mut self, folder: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(storage) = self.storage_if_free(cx).cloned() {
            self.start_session(storage, folder, window, cx);
        }
    }

    fn start_session(
        &mut self,
        storage: Storage,
        folder: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<Conversation> {
        let draft = self
            .conversation()
            .map(|conversation| conversation.read(cx).draft(cx))
            .unwrap_or_default();
        let session = (storage.new_session(), Session::default());
        let conversation = self.show_conversation(storage, folder, session, window, cx);
        conversation.update(cx, |conversation, cx| {
            conversation.write_draft(&draft, window, cx);
        });
        conversation
    }

    fn show_conversation(
        &mut self,
        storage: Storage,
        folder: PathBuf,
        session: (SessionId, Session),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<Conversation> {
        let provider = self.provider.clone();
        let conversation =
            cx.new(|cx| Conversation::new(provider, storage.clone(), folder, session, window, cx));
        self.screen = Screen::Open {
            storage,
            conversation: Some(conversation.clone()),
        };
        cx.notify();
        conversation
    }
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = self
            .conversation()
            .map(|conversation| conversation.read(cx).folder_name());
        let is_free = self.storage_if_free(cx).is_some();
        let free_folder = self
            .conversation()
            .filter(|_| is_free)
            .map(|conversation| conversation.read(cx).folder().to_owned());
        div()
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::SURFACE)
            .text_color(theme::ON_SURFACE_SECONDARY)
            .when(is_free, |workspace| {
                workspace.on_action(cx.listener(|workspace, _: &OpenFolder, window, cx| {
                    workspace.choose_folder(window, cx);
                }))
            })
            .when_some(free_folder, |workspace, folder| {
                workspace.on_action(cx.listener(move |workspace, _: &NewSession, window, cx| {
                    workspace.show_folder(folder.clone(), window, cx);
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
            .child(title_bar(title))
            .map(|workspace| match &self.screen {
                Screen::Opening => workspace,
                Screen::CannotOpen { reason } => workspace.child(message_screen(reason.clone())),
                Screen::Open { conversation, .. } => match conversation {
                    Some(conversation) => workspace.child(conversation.clone()),
                    None => workspace.child(folder_screen(self.provider.name())),
                },
            })
    }
}

pub fn open(cx: &mut App, provider: Provider, sessions: PathBuf, folder: Option<PathBuf>) {
    let window = gpui_kit::open_window(title_bar::window_options(), cx, |window, cx| {
        window.on_window_should_close(cx, |_, cx| {
            cx.quit();
            false
        });
        cx.new(|cx| Workspace::new(provider, sessions, folder, window, cx))
    });
    cx.spawn(async move |_| {
        if let Err(error) = window.await {
            eprintln!("Couldn't open the window: {error:#}");
            process::exit(1);
        }
    })
    .detach();
    cx.activate(true);
}
