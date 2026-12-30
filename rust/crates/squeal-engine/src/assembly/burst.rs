//! Withdrawal only. Never make an old index fresh for admission or status.
//! Each acknowledged subset leaves the other keys on the original reader
//! graph. The next revision must withdraw the union, with all the same
//! producer, checkout, install, shared input and writer checks as the first.
use super::*;
use crate::revision::Disk;
use squeal_graph::js::{ParsedSpecifier, SpecifierKind, parse_module};
use squeal_keys::files::blob_hash;

#[derive(Default)]
pub(super) struct Burst {
    certificate: Option<(u64, Vec<TestFileRef>)>,
    // A parse memo, not a certificate. A hit requires the exact old digest.
    imports: HashMap<PathId, (String, Vec<ParsedSpecifier>)>,
}

impl Burst {
    pub(super) fn withdrawn(&self) -> impl Iterator<Item = &TestFileRef> {
        self.certificate.iter().flat_map(|(_, files)| files)
    }
    pub(super) fn end(&mut self) {
        self.certificate = None;
    }
    pub(super) fn accept(&mut self, epoch: u64, files: Option<Vec<TestFileRef>>) {
        self.certificate = files.map(|files| (epoch, files));
    }
}

impl WorktreeEngine {
    /// The journal observed a change of shared inputs or writer lineage.
    pub fn end_burst(&mut self) {
        self.burst.end();
    }

    pub(super) fn can_withdraw(&self, index: &Index, pass: &Pass) -> bool {
        (index.fresh(&self.ledger) && self.can_confirm_refresh())
            || (index.live()
                && self
                    .burst
                    .certificate
                    .as_ref()
                    .is_some_and(|(epoch, _)| *epoch == self.ledger.epoch())
                && self.refresh_hosts()
                && self.original_parts(index.generation())
                && self.listing.continues(pass) == Some(true))
    }

    pub(super) fn imports_stand(&mut self, stage: &Staged) -> bool {
        if stage.changes().len() > 5 || stage.changes().is_empty() {
            return false;
        }
        let format = self.listing.format();
        let Ok(disk) = Disk::new(self.listing.root(), format, || 0) else {
            return false;
        };
        stage.changes().iter().all(|c| {
            let Some(name) = self
                .ledger
                .paths()
                .resolve(c.path)
                .and_then(|b| str::from_utf8(b).ok())
            else {
                return false;
            };
            let (Some(old), Some(new)) = (&c.old_hash, &c.new_hash) else {
                return false;
            };
            let parse = |bytes: Vec<u8>, hash: &str| {
                if blob_hash(&bytes, format) != hash {
                    return None;
                }
                let m = parse_module(str::from_utf8(&bytes).ok()?, name);
                (m.incomplete.is_empty()
                    && !m.unnamed
                    && !m.specifiers.iter().any(|s| s.kind == SpecifierKind::Glob))
                .then_some(m.specifiers)
            };
            let Some(now) = disk
                .small_source(name.as_bytes())
                .ok()
                .flatten()
                .and_then(|b| parse(b, new))
            else {
                return false;
            };
            let then = self
                .burst
                .imports
                .remove(&c.path)
                .filter(|(hash, _)| hash == &**old)
                .map(|(_, list)| list)
                .or_else(|| parse(self.listing.old_source(old)?, old));
            let same = then.as_ref() == Some(&now);
            if self.burst.imports.len() >= 16 {
                self.burst.imports.clear();
            }
            self.burst.imports.insert(c.path, (new.to_string(), now));
            same
        })
    }
}
