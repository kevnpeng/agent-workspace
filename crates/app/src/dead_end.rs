use crate::{
    button,
    message_screen::{TEXT_WIDTH, centred},
    theme::{self, TypographyExt},
};
use agent_core::StorageError;
use gpui_kit::{
    App, AppContext, IntoElement, ParentElement, SharedString, Styled, base::TestTextExt, div,
};
use std::{path::Path, sync::Arc};

pub struct DeadEnd {
    title: &'static str,
    advice: SharedString,
    detail: Option<SharedString>,
    in_finder: Option<InFinder>,
}

struct InFinder {
    label: &'static str,
    path: Arc<Path>,
}

impl DeadEnd {
    pub fn no_sessions(error: &StorageError, file: &Path, agent_name: &str) -> Self {
        let with_the_file = |title, advice: &'static str, detail: String| Self {
            title,
            advice: advice.into(),
            detail: Some(detail.into()),
            in_finder: Some(InFinder {
                label: "Show file in Finder",
                path: file.into(),
            }),
        };
        let shown_file = file.display();
        match error {
            StorageError::InUse => Self {
                title: "Marimba is already open",
                advice: "Another copy is using your sessions. Use that one, or quit both and open Marimba again."
                    .into(),
                detail: None,
                in_finder: None,
            },
            StorageError::InUseByAgent { process_id } => Self {
                title: "An agent is still running from last time",
                advice: format!(
                    "Marimba couldn't stop {agent_name}. End process {process_id} in Activity Monitor, then quit Marimba and open it again."
                )
                .into(),
                detail: None,
                in_finder: None,
            },
            StorageError::FromAnotherVersion => with_the_file(
                "A different version of Marimba saved your sessions",
                "Open them with that version, or move the file elsewhere to start fresh.",
                shown_file.to_string(),
            ),
            StorageError::Folder(_) => with_the_file(
                "Your sessions can't be opened",
                "Marimba couldn't create the folder it saves them in.",
                format!("{shown_file}: {error}"),
            ),
            StorageError::Damaged(_) | StorageError::Database(_) => with_the_file(
                "Your sessions can't be opened",
                "Marimba couldn't read the file they're saved in. Restore it from a backup, or move it elsewhere to start fresh.",
                format!("{shown_file}: {error}"),
            ),
        }
    }

    pub fn unreadable_session(error: &StorageError, worktree: &Arc<Path>) -> Self {
        let (advice, detail) = match error {
            StorageError::Damaged(problem) => (
                "Its saved messages are damaged. The files it changed are in its worktree, and your other sessions still work.",
                format!("Details: {problem}"),
            ),
            StorageError::InUse
            | StorageError::InUseByAgent { .. }
            | StorageError::FromAnotherVersion
            | StorageError::Folder(_)
            | StorageError::Database(_) => (
                "Marimba couldn't read its saved messages.",
                format!("Details: {error}"),
            ),
        };
        Self {
            title: "This session can't be opened",
            advice: advice.into(),
            detail: Some(detail.into()),
            in_finder: Some(InFinder {
                label: "Show worktree in Finder",
                path: worktree.clone(),
            }),
        }
    }

    pub fn screen(&self, cx: &App) -> impl IntoElement {
        let palette = theme::palette(cx);
        let in_finder = self.in_finder.as_ref().map(|InFinder { label, path }| {
            let path = path.clone();
            button::secondary("show-in-finder", *label, cx).on_click(button::first_click(
                move |_, _, cx| show_the_nearest_that_exists(path.clone(), cx),
            ))
        });
        let detail = self.detail.clone().map(|detail| {
            div()
                .typography(theme::LABEL)
                .text_color(palette.on_surface_muted)
                .child(detail.clone())
                .test_text(detail)
        });
        centred()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme::SPACING_SM)
                    .max_w(TEXT_WIDTH)
                    .text_center()
                    .child(
                        div()
                            .typography(theme::BODY_STRONG)
                            .text_color(palette.on_surface)
                            .child(self.title)
                            .test_text(self.title),
                    )
                    .child(
                        div()
                            .child(self.advice.clone())
                            .test_text(self.advice.clone()),
                    )
                    .children(detail),
            )
            .children(in_finder)
    }
}

fn show_the_nearest_that_exists(path: Arc<Path>, cx: &mut App) {
    let nearest = cx.background_spawn(async move {
        path.ancestors()
            .find(|ancestor| ancestor.exists())
            .map(Path::to_path_buf)
    });
    cx.spawn(async move |cx| {
        if let Some(nearest) = nearest.await {
            cx.update(|cx| cx.reveal_path(&nearest));
        }
    })
    .detach();
}
