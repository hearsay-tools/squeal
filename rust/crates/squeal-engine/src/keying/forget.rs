//! 032-784. A test that asks for other missing names at each run, with the time
//! or its pid in them, must not fill the store. When its file holds too many
//! names that its last run did not ask for, they are forgotten. Results of
//! before may depend on one of them, so the file's key gets a mark that no key
//! had before: none of those results is taken again.
use super::{
    Keying,
    observed::{Reads, strings},
};
use crate::{
    paths::PathId,
    revision::{Content, Ledger},
};
use squeal_json::{Value, object};
use squeal_store::repos::TestFileRef;
use std::{collections::BTreeSet, io};

/// Missing names that one test file may hold beside those of its last run.
const HELD: usize = 256;

impl Reads {
    fn missing<'a>(
        &'a self,
        ledger: &'a Ledger,
        asked: &'a BTreeSet<PathId>,
    ) -> impl Iterator<Item = PathId> + 'a {
        self.paths.iter().copied().filter(|p| {
            !asked.contains(p) && !self.modules.contains(p) && ledger.hash(*p) == Content::Absent
        })
    }

    /// `incoming` has all that is known since its mark: forget the rest too.
    pub fn follow(&mut self, ledger: &Ledger, test: PathId, incoming: &Reads) {
        let below = |dir: &Option<PathId>| {
            let name = dir.and_then(|d| ledger.paths().resolve(d));
            let test = ledger.paths().resolve(test);
            name.zip(test).is_some_and(|(name, test)| {
                name.strip_prefix(test)
                    .is_some_and(|rest| rest.starts_with(b"/"))
            })
        };
        if incoming.directories.beyond(&self.directories).any(below) {
            for path in self.missing(ledger, &incoming.paths).collect::<Vec<_>>() {
                self.paths.remove(&path);
            }
        }
    }
}

impl Keying {
    /// `row` is what a run of a test file read. With too many other names held
    /// for this file, the row also says which ones to forget, and has the mark:
    /// a folder below the test file itself, which can never be there, so its
    /// listing is always that of a missing folder.
    pub(crate) fn bound(&self, ledger: &Ledger, row: &mut Value, run: &str) -> io::Result<()> {
        let paths = ledger.paths();
        let Some(file) = TestFileRef::from_json(&row["testFile"]) else {
            return Ok(());
        };
        let held = paths
            .lookup(file.path.as_bytes())
            .and_then(|test| self.observed.files.get(&(file.project.clone(), test)));
        let Some(held) = held else { return Ok(()) };
        let mut asked = BTreeSet::new();
        for field in ["paths", "modules", "direct", "rewritten"] {
            let names = strings(row, field)?;
            asked.extend(names.iter().filter_map(|p| paths.lookup(p.as_bytes())));
        }
        let forgotten: Vec<_> = held.missing(ledger, &asked).collect();
        if forgotten.len() <= HELD {
            return Ok(());
        }
        let names = forgotten.into_iter().map(|p| super::path(ledger, p));
        let names = names.collect::<io::Result<Vec<_>>>()?;
        let id = squeal_keys::digest::sha1_hex(&[run.as_bytes()]);
        let mark = format!("{}/{}", file.path, &id[..16]);
        let mut directories = strings(row, "directories")?;
        directories.push(mark.clone());
        let mut fields = row.as_object().cloned().unwrap_or_default();
        fields.insert("directories", directories);
        fields.insert("forgotten", object! {"mark" => mark, "paths" => names});
        *row = Value::Object(fields);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::revision::{Batch, Candidate, FileStat, HeadState, Source, Trigger};
    use squeal_json::array;

    struct Empty;
    impl Source for Empty {
        fn stat(&mut self, _: &[u8]) -> io::Result<Option<FileStat>> {
            Ok(None)
        }
        fn hash(&mut self, _: &[u8]) -> io::Result<Option<String>> {
            Ok(None)
        }
        fn now(&mut self) -> i64 {
            0
        }
    }

    fn row(paths: Vec<String>, directories: Value) -> Value {
        object! {
            "testFile" => object! {"project" => "app", "path" => "a.js"},
            "paths" => paths, "directories" => directories
        }
    }

    fn names(run: &str) -> Vec<String> {
        (0..HELD).map(|n| format!("tmp/{run}{n}")).collect()
    }

    /// The rows of the store after another worktree has forgotten names there.
    #[test]
    fn a_new_mark_from_the_store_takes_the_names_that_are_gone_there() {
        let mut ledger = Ledger::default();
        let missing = ["x", "y"].iter().flat_map(|run| names(run));
        let missing = missing.map(|p| ledger.intern(p.as_bytes()).map(Candidate::absent));
        let candidates = missing.collect::<io::Result<_>>().unwrap();
        let head = HeadState {
            head: None,
            dirty: false,
            unmerged: None,
        };
        let batch = Batch {
            trigger: Trigger::Watch,
            created_at: 0,
            head,
            candidates,
        };
        let staged = ledger.stage(&mut Empty, batch).unwrap();
        ledger.accept(staged).unwrap();
        let mut keying = Keying::default();
        let mut merge = |ledger: &mut Ledger, row: Value| {
            let rows = object! {"observed" => array![row]};
            let grown = keying.merge_shared(ledger, |_| true, Some(&rows), &[]);
            let grown = grown.unwrap().any();
            let id = ledger.paths().lookup(b"a.js").unwrap();
            (
                grown,
                keying.observed.files[&("app".into(), id)].paths.len(),
            )
        };
        assert_eq!(merge(&mut ledger, row(names("x"), array![])), (true, HELD));
        let both = names("x").into_iter().chain(names("y")).collect();
        assert_eq!(merge(&mut ledger, row(both, array![])), (true, 2 * HELD));
        // A folder of the test's own is no mark.
        let own = row(names("y"), array!["a.jsx/1"]);
        assert_eq!(merge(&mut ledger, own), (true, 2 * HELD));
        let marked = row(names("y"), array!["a.js/1"]);
        assert_eq!(merge(&mut ledger, marked), (true, HELD));
        // The same mark again takes nothing.
        let marked = row(names("z"), array!["a.js/1"]);
        assert_eq!(merge(&mut ledger, marked), (true, 2 * HELD));
    }
}
