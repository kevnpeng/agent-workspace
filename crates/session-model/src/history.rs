use crate::entry::Entry;
use alloc::{
    borrow::ToOwned,
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
    vec::Vec,
};
use core::mem;

#[derive(Debug)]
pub struct History {
    first_loaded: usize,
    loaded: Vec<Entry>,
    unsaved: BTreeSet<usize>,
}

impl History {
    pub fn restore(first_loaded: usize, loaded: Vec<Entry>) -> Self {
        Self {
            first_loaded,
            loaded,
            unsaved: BTreeSet::new(),
        }
    }

    pub fn first_loaded(&self) -> usize {
        self.first_loaded
    }

    pub fn loaded(&self) -> &[Entry] {
        &self.loaded
    }

    pub fn end(&self) -> usize {
        self.first_loaded + self.loaded.len()
    }

    pub fn push(&mut self, entry: Entry) -> usize {
        let position = self.end();
        self.loaded.push(entry);
        self.unsaved.insert(position);
        position
    }

    pub fn change(&mut self, position: usize) -> &mut Entry {
        self.unsaved.insert(position);
        &mut self.loaded[position - self.first_loaded]
    }

    pub fn write(&mut self, text: &str) -> usize {
        if let Some(Entry::Writing(written)) = self.loaded.last_mut() {
            written.push_str(text);
            self.end() - 1
        } else if text.trim().is_empty() {
            self.end()
        } else {
            let written = text.trim_start().to_owned();
            self.loaded.push(Entry::Writing(written));
            self.end() - 1
        }
    }

    pub fn reply(&mut self, text: Arc<str>) -> usize {
        if let Some(Entry::Writing(_)) = self.loaded.last() {
            let last = self.end() - 1;
            *self.change(last) = Entry::Reply(text);
            last
        } else {
            self.push(Entry::Reply(text))
        }
    }

    pub fn settle(&mut self) -> usize {
        if let Some(Entry::Writing(written)) = self.loaded.last_mut() {
            let written = mem::take(written);
            self.reply(written.into())
        } else {
            self.end()
        }
    }

    pub fn settle_and_push(&mut self, entry: Entry) -> usize {
        let settled = self.settle();
        self.push(entry);
        settled
    }

    pub fn take_unsaved(&mut self) -> BTreeMap<usize, Entry> {
        mem::take(&mut self.unsaved)
            .into_iter()
            .map(|position| (position, self.loaded[position - self.first_loaded].clone()))
            .collect()
    }

    pub fn add_older(&mut self, older: Vec<Entry>) {
        self.first_loaded -= older.len();
        self.loaded.splice(0..0, older);
    }

    pub fn forget_before(&mut self, position: usize) -> usize {
        let first_unsaved = self.unsaved.first().copied().unwrap_or(self.end());
        let first_kept = position.min(first_unsaved).max(self.first_loaded);
        let forgotten = first_kept - self.first_loaded;
        self.loaded.drain(..forgotten);
        self.first_loaded = first_kept;
        forgotten
    }
}
