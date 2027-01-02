//! What the captures of one engine made, for the next ones (032-554). It says
//! how a list or a graph of this ledger reads, never what the store holds.
//! Ids are never recycled within a ledger, so equal ids are equal names.
use super::{Packed, TestFileRef, capture::pack};
use squeal_engine::{
    keying::{ClosureList, Imports},
    paths::PathId,
    revision::Ledger,
};
use squeal_json::quote;
use squeal_keys::digest::sha256;
use std::{collections::HashMap, io, sync::Arc};

#[cfg(test)]
thread_local! {
    /// List texts that this thread built.
    pub(super) static TEXTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[derive(Default)]
pub(crate) struct Made {
    names: Arc<Names>,
    lists: HashMap<TestFileRef, (ClosureList, Text)>,
    graphs: HashMap<String, (Vec<Arc<Imports>>, Arc<Packed>)>,
    /// Names resolved and graphs written as text, so far.
    pub counts: (usize, usize),
}

/// Names as JSON strings, by `ClosureList::slots`.
#[derive(Clone, Default)]
pub(crate) struct Names(Vec<Option<Arc<str>>>);

/// The JSON text of a list. 2,500 lists of 570 names each are 50 MB, so the
/// store writer makes one text at a time.
pub(super) enum Paths {
    List(ClosureList, Arc<Names>, Text),
    #[cfg(test)]
    Text(String),
}

/// What is known of a text that is not kept.
#[derive(Clone, Copy)]
pub(super) struct Text {
    sum: [u8; 32],
    bytes: usize,
}

impl Made {
    /// Name every entry of this list, and take the digest of its text.
    pub(super) fn learn(
        &mut self,
        ledger: &Ledger,
        file: &TestFileRef,
        list: ClosureList,
    ) -> io::Result<()> {
        if let Some(known) = self.lists.get_mut(file)
            && known.0 == list
        {
            // The engine keeps this copy, not the last one.
            known.0 = list;
            return Ok(());
        }
        for (at, slot) in list.slots().enumerate() {
            if self.names.0.get(slot).is_some_and(Option::is_some) {
                continue;
            }
            let name = quote(&list.name(ledger, at)?).into();
            // It copies only while a writer still holds the last inventory.
            let names = &mut Arc::make_mut(&mut self.names).0;
            if names.len() <= slot {
                names.resize(slot + 1, None);
            }
            names[slot] = Some(name);
            self.counts.0 += 1;
        }
        let text = self.names.text(&list);
        let text = Text {
            sum: sha256(&[text.as_bytes()]),
            bytes: text.len(),
        };
        self.lists.insert(file.clone(), (list, text));
        Ok(())
    }

    /// Its list has these files too now, and its key is the same.
    pub(super) fn grow(
        &mut self,
        ledger: &Ledger,
        file: &TestFileRef,
        names: &[PathId],
    ) -> io::Result<()> {
        let old = self.lists.get(file);
        let (old, _) = old.ok_or_else(|| io::Error::other(format!("missing list for {file:?}")))?;
        if names.is_empty() {
            return Ok(());
        }
        let list = old.with(ledger, names)?;
        self.learn(ledger, file, list)
    }

    /// Of a file that this capture did `learn` or `grow`, once all are.
    pub(super) fn paths(&self, file: &TestFileRef) -> Paths {
        let (list, text) = &self.lists[file];
        Paths::List(list.clone(), self.names.clone(), *text)
    }

    pub(super) fn keep(&mut self, files: &HashMap<TestFileRef, super::File>) {
        self.lists.retain(|file, _| files.contains_key(file));
    }

    /// For a graph that keeps its own pack.
    pub(super) fn pack(
        &mut self,
        ledger: &Ledger,
        imports: &[Arc<Imports>],
    ) -> io::Result<Arc<Packed>> {
        self.counts.1 += 1;
        pack(ledger, imports)
    }

    pub(super) fn graph(
        &mut self,
        ledger: &Ledger,
        project: &str,
        imports: &[Arc<Imports>],
    ) -> io::Result<Arc<Packed>> {
        if let Some((same, packed)) = self.graphs.get(project)
            && same == imports
        {
            return Ok(packed.clone());
        }
        let packed = self.pack(ledger, imports)?;
        self.graphs
            .insert(project.into(), (imports.to_vec(), packed.clone()));
        Ok(packed)
    }
}

impl Names {
    /// `learn` named every entry before.
    fn text(&self, list: &ClosureList) -> String {
        let mut text = String::from("[");
        for slot in list.slots() {
            if text.len() > 1 {
                text.push(',');
            }
            text.push_str(self.0[slot].as_deref().expect("a named entry"));
        }
        text.push(']');
        text
    }
}

impl Paths {
    /// SHA-256 of the text.
    pub fn sum(&self) -> [u8; 32] {
        match self {
            Self::List(.., text) => text.sum,
            #[cfg(test)]
            Self::Text(text) => sha256(&[text.as_bytes()]),
        }
    }
    /// Of the text, and the names in it.
    pub fn size(&self) -> (usize, usize) {
        match self {
            Self::List(list, _, text) => (text.bytes, list.slots().count()),
            #[cfg(test)]
            Self::Text(text) => (text.len(), text.matches("\",\"").count() + 1),
        }
    }
    pub fn text(&self) -> String {
        #[cfg(test)]
        TEXTS.set(TEXTS.get() + 1);
        match self {
            Self::List(list, names, text) => {
                let made = names.text(list);
                debug_assert_eq!(made.len(), text.bytes);
                made
            }
            #[cfg(test)]
            Self::Text(text) => text.clone(),
        }
    }
}

#[cfg(test)]
impl<T: Into<String>> From<T> for Paths {
    fn from(text: T) -> Self {
        Self::Text(text.into())
    }
}
