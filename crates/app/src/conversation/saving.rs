use super::Conversation;
use crate::storage_writer::StorageWriter;
use agent_core::StorageError;
use gpui_kit::{App, AppContext, Context};
use session_model::Entry;
use std::{future::Future, sync::Arc};

const KEPT_IN_MEMORY: usize = 200;
const MOST_IN_MEMORY: usize = 400;

pub enum OlderEntries {
    NotLoading,
    Loading,
    Unreadable(Arc<str>),
}

impl Conversation {
    pub(super) fn save(&mut self, cx: &mut Context<Self>) {
        self.hand_over_changes();
        self.writer.update(cx, StorageWriter::write_changes);
    }

    pub(super) fn close(&mut self, cx: &mut Context<Self>) -> impl Future<Output = ()> + use<> {
        self.session.close();
        let stopping = self.agent.take().map(|running| running.agent.stop());
        self.hand_over_changes();
        let storage = self.storage.clone();
        let written = cx.background_spawn(async move { storage.write() });
        async move {
            if let Err(error) = written.await {
                eprintln!("Couldn't save the session: {error}");
            }
            if let Some(stopping) = stopping {
                stopping.await;
            }
        }
    }

    pub(super) fn problems<'a>(&'a self, cx: &'a App) -> impl Iterator<Item = &'a Arc<str>> {
        let unreadable = match &self.older {
            OlderEntries::Unreadable(problem) => Some(problem),
            OlderEntries::NotLoading | OlderEntries::Loading => None,
        };
        unreadable.into_iter().chain(self.writer.read(cx).problem())
    }

    pub(super) fn load_older(&mut self, cx: &mut Context<Self>) {
        let (id, first_loaded) = (self.id, self.session.first_loaded());
        if first_loaded == 0 || !matches!(self.older, OlderEntries::NotLoading) {
            return;
        }
        self.older = OlderEntries::Loading;
        let storage = self.storage.clone();
        let loaded = cx.background_spawn(async move { storage.load_older(id, first_loaded) });
        cx.spawn(async move |conversation, cx| {
            let loaded = loaded.await;
            conversation
                .update(cx, |conversation, cx| conversation.show_older(loaded, cx))
                .ok();
        })
        .detach();
    }

    fn show_older(&mut self, loaded: Result<Vec<Entry>, StorageError>, cx: &mut Context<Self>) {
        match loaded {
            Ok(entries) => {
                self.older = OlderEntries::NotLoading;
                let added = entries.len();
                self.session.add_older(entries);
                self.rows.splice(0..0, added);
                self.rows.remeasure_items(added..added + 1);
            }
            Err(error) => {
                let problem = format!("Marimba couldn't load earlier messages: {error}.");
                self.older = OlderEntries::Unreadable(problem.into());
            }
        }
        cx.notify();
    }

    fn hand_over_changes(&mut self) {
        let Some(started) = &self.started else {
            return;
        };
        if let Some(unsaved) = self.session.take_unsaved() {
            self.storage.change_session(
                self.id,
                self.folder.clone(),
                started.last_message,
                unsaved,
            );
        }
    }

    pub(super) fn forget_old_entries(&mut self, cx: &mut Context<Self>) {
        let is_being_read = self.is_on_screen && !self.rows.is_following_tail();
        if !is_being_read
            && matches!(self.older, OlderEntries::NotLoading)
            && self.session.entries().len() > MOST_IN_MEMORY
            && self.storage.has_written(self.id)
        {
            let forgotten = self.session.forget_all_but(KEPT_IN_MEMORY);
            self.rows.splice(0..forgotten, 0);
            cx.notify();
        }
    }
}
