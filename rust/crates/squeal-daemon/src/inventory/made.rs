//! What the captures of one engine made, for the next ones (032-554). It says
//! how a list or a graph of this ledger reads, never what the store holds.
//! Ids are never recycled within a ledger, so equal ids are equal names.
use super::{Packed, capture::pack};
use squeal_engine::{
    keying::{ClosureList, Imports},
    revision::Ledger,
};
use squeal_json::quote;
use std::{collections::HashMap, io, sync::Arc};

#[derive(Default)]
pub(crate) struct Made {
    names: Arc<Names>,
    graphs: HashMap<String, (Vec<Imports>, Arc<Packed>)>,
    /// Names resolved and graphs packed, so far.
    pub counts: (usize, usize),
}

/// Names as JSON strings, by `ClosureList::slots`.
#[derive(Clone, Default)]
pub(crate) struct Names(Vec<Option<Arc<str>>>);

/// The JSON text of a list. 2,500 lists of 570 names each are 50 MB, so the
/// store writer makes one text at a time.
pub(super) enum Paths {
    List(ClosureList, Arc<Names>),
    #[cfg(test)]
    Text(String),
}

impl Made {
    /// Name every entry of this list.
    pub(super) fn learn(&mut self, ledger: &Ledger, list: &ClosureList) -> io::Result<()> {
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
        Ok(())
    }

    pub(super) fn names(&self) -> Arc<Names> {
        self.names.clone()
    }

    /// For a graph that keeps its own pack.
    pub(super) fn pack(&mut self, ledger: &Ledger, imports: &[Imports]) -> io::Result<Packed> {
        self.counts.1 += 1;
        pack(ledger, imports)
    }

    pub(super) fn graph(
        &mut self,
        ledger: &Ledger,
        project: &str,
        imports: &[Imports],
    ) -> io::Result<Arc<Packed>> {
        if let Some((same, packed)) = self.graphs.get(project)
            && same == imports
        {
            return Ok(packed.clone());
        }
        let packed = Arc::new(self.pack(ledger, imports)?);
        self.graphs
            .insert(project.into(), (imports.to_vec(), packed.clone()));
        Ok(packed)
    }
}

impl Paths {
    pub fn text(&self) -> String {
        match self {
            Self::List(list, names) => {
                let mut text = String::from("[");
                for slot in list.slots() {
                    if text.len() > 1 {
                        text.push(',');
                    }
                    // `learn` named every entry before.
                    text.push_str(names.0[slot].as_deref().expect("a named entry"));
                }
                text.push(']');
                text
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
