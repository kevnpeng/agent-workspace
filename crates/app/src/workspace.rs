use crate::{
    conversation::Conversation,
    folder_screen::folder_screen,
    menu::{OpenFolder, StopTurn},
    theme,
    title_bar::{self, title_bar},
};
use gpui_kit::{
    App, AppContext, Context, Entity, FocusHandle, InteractiveElement, IntoElement, ParentElement,
    PathPromptOptions, Render, Styled, Window, base::TextSelectionLayer, div,
    prelude::FluentBuilder,
};
use providers::Provider;
use std::{path::PathBuf, process, rc::Rc};

struct Workspace {
    provider: Rc<Provider>,
    focus: FocusHandle,
    conversation: Option<Entity<Conversation>>,
}

impl Workspace {
    fn new(provider: Provider, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            provider: Rc::new(provider),
            focus,
            conversation: None,
        }
    }

    fn can_change_folder(&self, cx: &App) -> bool {
        self.conversation
            .as_ref()
            .is_none_or(|conversation| conversation.read(cx).is_unstarted())
    }

    fn conversation_in_a_turn(&self, cx: &App) -> Option<Entity<Conversation>> {
        self.conversation
            .clone()
            .filter(|conversation| conversation.read(cx).is_in_a_turn())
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
        if !self.can_change_folder(cx) {
            return;
        }
        let provider = self.provider.clone();
        self.conversation = Some(cx.new(|cx| Conversation::new(provider, folder, window, cx)));
        cx.notify();
    }
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = self
            .conversation
            .as_ref()
            .map(|conversation| conversation.read(cx).folder_name());
        div()
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::SURFACE)
            .text_color(theme::ON_SURFACE_SECONDARY)
            .when(self.can_change_folder(cx), |workspace| {
                workspace.on_action(cx.listener(|workspace, _: &OpenFolder, window, cx| {
                    workspace.choose_folder(window, cx);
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
            .map(|workspace| match &self.conversation {
                Some(conversation) => workspace.child(conversation.clone()),
                None => workspace.child(folder_screen(self.provider.name())),
            })
    }
}

pub fn open(cx: &mut App, provider: Provider, folder: Option<PathBuf>) {
    let window = gpui_kit::open_window(title_bar::window_options(), cx, |window, cx| {
        window.on_window_should_close(cx, |_, cx| {
            cx.quit();
            false
        });
        cx.new(|cx| {
            let mut workspace = Workspace::new(provider, window, cx);
            if let Some(folder) = folder {
                workspace.show_folder(folder, window, cx);
            }
            workspace
        })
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
