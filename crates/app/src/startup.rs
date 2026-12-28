use crate::{
    Places,
    message_screen::message_screen,
    theme,
    title_bar::{self, title_bar},
    workspace::{LastTime, Workspace},
};
use agent_core::{Opening, Project, Storage};
use gpui_kit::{
    App, AppContext, Context, Entity, IntoElement, ParentElement, Render, SharedString, Styled,
    Window, div,
};
use providers::Provider;
use std::process;

enum Startup {
    Opening,
    StoppingLeftoverAgents { agent_name: &'static str },
    CannotOpen { reason: SharedString },
    Open(Entity<Workspace>),
}

impl Startup {
    fn new(
        provider: Provider,
        Places {
            sessions,
            worktrees,
        }: Places,
        project: Option<Project>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let file = sessions.clone();
        let opening = cx.background_spawn(async move { Storage::open(&file) });
        cx.spawn_in(window, async move |startup, cx| {
            let opening = opening.await;
            if opening.as_ref().is_ok_and(Opening::has_leftover_agents) {
                let agent_name = provider.name();
                startup
                    .update(cx, |startup, cx| {
                        *startup = Self::StoppingLeftoverAgents { agent_name };
                        cx.notify();
                    })
                    .ok();
            }
            let last_time = cx
                .background_spawn(async move { LastTime::load(opening?) })
                .await;
            startup
                .update_in(cx, |startup, window, cx| {
                    *startup = match last_time {
                        Ok(last_time) => Self::Open(cx.new(|cx| {
                            Workspace::new(provider, last_time, worktrees, project, window, cx)
                        })),
                        Err(error) => {
                            let file = sessions.display();
                            let reason =
                                format!("Marimba couldn't open your sessions in {file}: {error}.");
                            Self::CannotOpen {
                                reason: reason.into(),
                            }
                        }
                    };
                    cx.notify();
                })
                .ok();
        })
        .detach();
        Self::Opening
    }
}

impl Render for Startup {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let message = match self {
            Self::Open(workspace) => return workspace.clone().into_any_element(),
            Self::Opening => None,
            Self::StoppingLeftoverAgents { agent_name } => {
                Some(format!("Stopping {agent_name} from last time\u{2026}").into())
            }
            Self::CannotOpen { reason } => Some(reason.clone()),
        };
        let palette = theme::palette(cx);
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(palette.surface)
            .text_color(palette.on_surface_secondary)
            .child(title_bar(cx))
            .children(message.map(message_screen))
            .into_any_element()
    }
}

pub fn open(cx: &mut App, provider: Provider, places: Places, project: Option<Project>) {
    let window = gpui_kit::open_window(title_bar::window_options(), cx, |window, cx| {
        theme::follow_macos(window);
        window.on_window_should_close(cx, |_, cx| {
            cx.quit();
            false
        });
        cx.new(|cx| Startup::new(provider, places, project, window, cx))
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
