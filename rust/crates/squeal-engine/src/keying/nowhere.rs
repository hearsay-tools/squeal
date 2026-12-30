//! 032-1220. Another worktree tells which names a run asked for, and most of
//! them are nowhere here: a temporary folder, a snapshot that is not written.
//! A plain file name adds nothing to a key while no file has it
//! (`check_key::encode_segment`), so the published keys stay the right ones.
//! What they rest on grows by the names: each becomes an input, held as absent,
//! as the next plan would make it. A name of which any of this is in doubt
//! sends all of the news the long way, over a listing and a plan.
use super::{Id, Keying, index::Index};
use crate::{
    install::lockfile,
    listing::Listing,
    paths::PathId,
    revision::{Content, Disk, Ledger},
};
use squeal_store::repos::TestFileRef;
use squeal_watch::Watch;
use std::{collections::HashMap, io, path::Path};

/// New names by the test files that ask for them.
pub(crate) type News = Vec<(Id, Vec<PathId>)>;

impl Keying {
    /// The names that are new inputs of the published keys, by their files, if
    /// no key moves by any of `news`. Else None.
    pub(crate) fn nowhere(
        &mut self,
        ledger: &Ledger,
        listing: &Listing,
        watch: &Watch,
        index: &Index,
        news: &News,
    ) -> io::Result<Option<News>> {
        let disk = Disk::new(listing.root(), listing.format(), || 0)?;
        let linked = std::cell::OnceCell::new();
        // Whether a name is an input, or None if this look cannot tell.
        let mut known = HashMap::new();
        let mut look = |id: PathId| -> io::Result<Option<bool>> {
            let (name, held) = self.names.of(ledger, id)?;
            let text = self.names.text(name);
            // A file in the ledger is there, or was: its edit is not read yet.
            // Of the folders that git ignores the watch knows only the names
            // it was told, so a new one there needs a new watch. It covers no
            // name in `.git`, so what is said there goes the long way (032-1021).
            let gone = held
                && ledger.record(id).is_none()
                && !lockfile(text)
                && watch.covers(Path::new(text))
                && disk.missing(text);
            // As the plan leaves them out.
            let input = !self.names.package(name) || listing.ignores(text);
            Ok(gone.then_some(input))
        };
        let mut found = vec![];
        for (file, names) in news {
            let Some(key) = index.of(file) else {
                continue; // This worktree does not list it.
            };
            // A loaded file can bring other names (`instead.rs`).
            let links = || !listing.leads(ledger).inside().is_empty() || listing.has_nested();
            if index.projects[&file.0].observed_loads && *linked.get_or_init(links) {
                return Ok(None);
            }
            let test = TestFileRef::new(&file.0, super::path(ledger, file.1)?);
            let conflicts = index.conflicts.get(&test).into_iter().flatten();
            let conflicts: Vec<_> = conflicts.map(|(name, _)| name.as_str()).collect();
            let mut inputs = vec![];
            for &id in names {
                let seen = match known.get(&id) {
                    Some(&seen) => seen,
                    None => *known.entry(id).or_insert(look(id)?),
                };
                // The key says of a file of `runtimeFiles` if it is there.
                if key.excluded.contains(&id) || conflicts.contains(&super::path(ledger, id)?) {
                    return Ok(None);
                }
                match seen {
                    None => return Ok(None),
                    Some(true) => inputs.push(id),
                    Some(false) => (),
                }
            }
            found.push((file.clone(), inputs));
        }
        Ok(Some(found))
    }

    /// Make them inputs, as `nowhere` found them. The caller then has the store
    /// name them too, or a restart would not look for them.
    pub(crate) fn hold(
        &mut self,
        ledger: &mut Ledger,
        listing: &mut Listing,
        watch: &mut Watch,
        index: &mut Index,
        found: &News,
    ) -> io::Result<()> {
        let mut new: Vec<_> = found.iter().flat_map(|(_, names)| names).copied().collect();
        new.sort_unstable();
        new.dedup();
        let names = new.iter().map(|&id| super::path(ledger, id));
        let names: Vec<_> = names.collect::<io::Result<_>>()?;
        watch.expect(names.into_iter().map(Path::new))?;
        listing.expect(&new);
        self.extras.extend(&new);
        ledger.note_absent(&new)?;
        debug_assert!(new.iter().all(|&id| ledger.hash(id) == Content::Absent));
        index.hold(ledger, found);
        Ok(())
    }
}
