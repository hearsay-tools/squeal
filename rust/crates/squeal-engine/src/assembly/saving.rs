//! Whether a result of a file can be saved at its key (032-767). Each reader
//! asks here and matches every answer: "not yet" and "never" both leave a file
//! without a result, but only the first one is worth waiting for.
use super::{host::Gap, plan::Inventory, *};
use crate::{keying::FileKey, outcomes::Known};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Saving<'a> {
    Yes,
    /// Only one of another machine: an input that a run makes is not here.
    Elsewhere,
    /// A sleeping daemon has not proven this file. The list of a runner will
    /// answer, so this is never a fact of a whole inventory.
    NotYet(&'a str),
    /// A whole inventory says so: an input is one that git does not describe.
    /// It stands until the inventory changes, so nobody may wait for it.
    Never(&'a str),
}

impl<'a> Saving<'a> {
    /// Without a look at the result that the file has: `Inventory::keyed`.
    pub fn keeps_key(self) -> bool {
        match self {
            Self::Yes => true,
            Self::Elsewhere | Self::NotYet(_) | Self::Never(_) => false,
        }
    }
    /// Why a run of it, on any machine, leaves no result.
    pub fn refusal(self) -> Option<String> {
        match self {
            Self::Yes | Self::Elsewhere => None,
            Self::NotYet(why) => Some(format!(
                "no result of it is saved, as not all of its imports are known: {why}"
            )),
            Self::Never(why) => Some(format!("no result of it is saved: {why}")),
        }
    }
}

impl Inventory {
    pub fn saving<'a>(&'a self, id: FileId, key: &'a FileKey, tentative: bool) -> Saving<'a> {
        if let Some(why) = &key.outside {
            return Saving::Never(why);
        }
        match self.gap(id) {
            Some(Gap::Unverified(why)) => Saving::NotYet(why),
            // Its own runs close this one.
            Some(Gap::Learned(_)) | None if tentative || key.unmade.is_empty() => Saving::Yes,
            Some(Gap::Learned(_)) | None => Saving::Elsewhere,
        }
    }

    /// Whether the store has a key for this file. A hook takes nothing from a
    /// store that disagrees with the engine, so both take this answer.
    pub fn keyed(&self, id: FileId, key: &FileKey, tentative: bool, known: Option<&Known>) -> bool {
        match self.saving(id, key, tentative) {
            Saving::Yes => true,
            Saving::Elsewhere => {
                known.is_some_and(|k| k.remote.is_some() && self.trusted(id, k, &key.key))
            }
            Saving::NotYet(_) | Saving::Never(_) => false,
        }
    }
    /// By its own key. None for a file that left the list during its run.
    pub fn saves(&self, ledger: &Ledger, id: FileId, tentative: bool) -> Option<Saving<'_>> {
        let file = self.contains(id).then(|| self.file(ledger, id))?;
        let key = self.index.as_ref()?.get(ledger, &file)?;
        Some(self.saving(id, key, tentative))
    }
}

impl WorktreeEngine {
    /// By the inventory that is about to be saved, else by the published one.
    pub fn saving<'a>(&'a self, file: &TestFileRef, key: &'a FileKey) -> Saving<'a> {
        let next = self.publishing.as_ref().unwrap_or(&self.inventory);
        match next.id(&self.ledger, file) {
            Some(id) => next.saving(id, key, self.tentative_inventory()),
            None => Saving::NotYet("it is not listed"),
        }
    }
    /// By the same inventory.
    pub fn keyed(&self, file: &TestFileRef, key: &FileKey) -> bool {
        let next = self.publishing.as_ref().unwrap_or(&self.inventory);
        let known = self.outcomes.known(&self.ledger, file);
        next.id(&self.ledger, file)
            .is_some_and(|id| next.keyed(id, key, self.tentative_inventory(), known))
    }
}
