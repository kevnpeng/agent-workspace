use super::Conversation;
use crate::storage_writer::StorageWriter;
use agent_core::StorageError;
use gpui_kit::{App, AppContext, Context};
use session_model::Entry;
use std::{future::Future, sync::Arc};

impl Conversation {
    pub(super) fn save(&mut self, cx: &mut Context<Self>) {
        self.session.save();
        self.writer.update(cx, StorageWriter::write_changes);
    }

    pub(super) fn close(&mut self, cx: &mut Context<Self>) -> impl Future<Output = ()> + use<> {
        let stopping = self.session.close();
        self.following = None;
        let storage = self.writer.read(cx).storage().clone();
        let written = cx.background_spawn(async move { storage.write() });
        async move {
            if let Err(error) = written.await {
                eprintln!("Couldn't save the session: {error}");
            }
            stopping.await;
        }
    }

    pub(super) fn problems<'a>(&'a self, cx: &'a App) -> impl Iterator<Item = &'a Arc<str>> {
        let older = self.session.why_older_is_missing();
        older.into_iter().chain(self.writer.read(cx).problem())
    }

    pub(super) fn load_older(&mut self, cx: &mut Context<Self>) {
        let Some(load) = self.session.load_older() else {
            return;
        };
        let loaded = cx.background_spawn(async move { load() });
        cx.spawn(async move |conversation, cx| {
            let loaded = loaded.await;
            conversation
                .update(cx, |conversation, cx| conversation.show_older(loaded, cx))
                .ok();
        })
        .detach();
    }

    fn show_older(&mut self, loaded: Result<Vec<Entry>, StorageError>, cx: &mut Context<Self>) {
        let added = self.session.add_older(loaded);
        if added > 0 {
            self.rows.splice(0..0, added);
            self.rows.remeasure_items(added..added + 1);
        }
        cx.notify();
    }

    pub(super) fn forget_old_entries(&mut self, cx: &mut Context<Self>) {
        let is_being_read = self.is_on_screen && !self.rows.is_following_tail();
        if is_being_read {
            return;
        }
        let forgotten = self.session.forget_old_entries();
        if forgotten > 0 {
            self.rows.splice(0..forgotten, 0);
            cx.notify();
        }
    }
}
