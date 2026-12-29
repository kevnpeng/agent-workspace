use agent_core::{Notice, Storage, StorageError};
use gpui_kit::{AppContext, Context, EventEmitter, Task};

pub struct StorageWriter {
    storage: Storage,
    writing: Option<Task<()>>,
    problem: Option<Notice>,
}

pub struct Written;

impl EventEmitter<Written> for StorageWriter {}

impl StorageWriter {
    pub fn new(storage: Storage) -> Self {
        Self {
            storage,
            writing: None,
            problem: None,
        }
    }

    pub fn storage(&self) -> &Storage {
        &self.storage
    }

    pub fn problem(&self) -> Option<&Notice> {
        self.problem.as_ref()
    }

    pub fn write_changes(&mut self, cx: &mut Context<Self>) {
        if self.writing.is_some() || self.storage.has_written_everything() {
            return;
        }
        let storage = self.storage.clone();
        let written = cx.background_spawn(async move { storage.write() });
        self.writing = Some(cx.spawn(async move |writer, cx| {
            let written = written.await;
            writer
                .update(cx, |writer, cx| writer.finish(written, cx))
                .ok();
        }));
    }

    fn finish(&mut self, written: Result<(), StorageError>, cx: &mut Context<Self>) {
        self.writing = None;
        if written.is_ok() {
            self.write_changes(cx);
        }
        let problem = written.err().map(|error| {
            let reason = format!(
                "Marimba couldn't save them: {error}. It will try again with the next change."
            );
            Notice {
                headline: "Your latest messages aren't saved".into(),
                details: vec![reason.into()],
            }
        });
        if self.problem != problem {
            self.problem = problem;
            cx.notify();
        }
        cx.emit(Written);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_core::Layout;
    use gpui_kit::TestAppContext;
    use std::{env, fs, process};

    #[gpui_kit::test]
    fn changes_made_during_a_write_are_written_too(cx: &mut TestAppContext) {
        let folder = env::temp_dir().join(format!("marimba-writer-{}", process::id()));
        let opening = Storage::open(&folder.join("sessions.sqlite")).expect("the file opens");
        let storage = opening.end_leftover_agents().expect("no agent is left");
        let writer = cx.new(|_| StorageWriter::new(storage.clone()));
        let hide = |sessions_are_hidden| {
            storage.change_layout(Layout {
                open_session: None,
                sessions_are_hidden,
            });
        };
        hide(true);
        writer.update(cx, StorageWriter::write_changes);
        while !storage.has_written_everything() {
            assert!(cx.executor().tick(), "nothing was written");
        }
        hide(false);
        writer.update(cx, StorageWriter::write_changes);
        assert!(!storage.has_written_everything());
        cx.run_until_parked();
        assert!(storage.has_written_everything());
        fs::remove_dir_all(folder).expect("the folder is removed");
    }
}
