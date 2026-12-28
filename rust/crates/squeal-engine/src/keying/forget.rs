//! 032-784. A test that asks for other missing names at each run, with the time
//! or its pid in them, must not fill the store. When its file holds too many
//! names that its last run did not ask for, they are forgotten. Results of
//! before may depend on one of them, so the file's key gets a mark that no key
//! had before: none of those results is taken again.
//!
//! All worktrees of a clone share the names and the marks, so a mark also ends
//! the results of the others. Two rules keep them from answering each other:
//! - A worktree forgets only what its own runs asked for. Another one may still
//!   need the rest. One that is alone when it starts takes all as its own.
//! - It does so only after an edit: a file that the test reads has other content
//!   than at the last run here. The run that a mark starts makes no new mark.
use super::{
    Keying,
    led::names_link,
    observed::{Reads, strings},
};
use crate::{
    paths::{PathId, validate},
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

    /// `incoming` says what it forgets if a run here has read it. In the store's
    /// rows is all that is known since their mark: forget the rest too.
    pub fn follow(&mut self, ledger: &Ledger, test: PathId, incoming: &Reads) {
        if !incoming.forgotten.is_empty() {
            self.paths.retain(|p| !incoming.forgotten.contains(p));
            return;
        }
        let below = |dir: &Option<PathId>| {
            let name = dir.and_then(|d| ledger.paths().resolve(d));
            let test = ledger.paths().resolve(test);
            name.zip(test).is_some_and(|(name, test)| {
                name.strip_prefix(test)
                    .is_some_and(|rest| rest.starts_with(b"/") && !names_link(rest))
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
    /// No other worktree can need any of the names that the store has. Which of
    /// them are missing is not known yet.
    pub(crate) fn alone(&mut self, ledger: &Ledger) {
        for held in self.observed.files.values_mut() {
            let there = |p: &PathId| matches!(ledger.hash(*p), Content::Present(_));
            let names = held.paths.iter().filter(|p| !there(p));
            let all: BTreeSet<_> = names.copied().collect();
            if all.len() > HELD {
                held.own = all;
            }
        }
    }

    /// `row` is what a run of a test file read, and `inputs` are those of its
    /// key. With too many other names of runs here held for this file, the row
    /// also says which ones to forget, and has the mark: a folder below the test
    /// file itself, which can never be there, so its listing is always that of a
    /// missing folder.
    pub(crate) fn bound(
        &mut self,
        ledger: &mut Ledger,
        row: &mut Value,
        run: &str,
        inputs: &[PathId],
    ) -> io::Result<()> {
        let file = TestFileRef::from_json(&row["testFile"]);
        let Some(file) = file.filter(|f| validate(f.path.as_bytes()).is_ok()) else {
            return Ok(());
        };
        let mut asked = BTreeSet::new();
        for field in ["paths", "modules", "direct", "rewritten"] {
            for name in strings(row, field)? {
                if validate(name.as_bytes()).is_ok() {
                    asked.insert(ledger.intern(name.as_bytes())?);
                }
            }
        }
        let id = (file.project, ledger.intern(file.path.as_bytes())?);
        let held = self.observed.files.entry(id).or_default();
        let missing = held.missing(ledger, &asked);
        let forgotten: Vec<_> = missing.filter(|p| held.own.contains(p)).collect();
        let there = |p: &PathId| matches!(ledger.hash(*p), Content::Present(_));
        held.own.retain(|p| held.paths.contains(p));
        held.own.extend(asked.into_iter().filter(|p| !there(p)));
        // An input that is new to the key is no edit: only a run found it.
        let mut before = held.read.iter();
        let edited = held.read.is_empty()
            || before.any(|(p, was)| match ledger.hash(*p) {
                Content::Present(now) => *now != **was,
                Content::Absent => true,
                Content::Unknown => false,
            });
        held.read.clear();
        if held.own.len() > HELD {
            let there = inputs.iter().filter_map(|&p| match ledger.hash(p) {
                Content::Present(now) => Some((p, now.into())),
                _ => None,
            });
            held.read.extend(there);
        }
        if forgotten.len() <= HELD || !edited {
            return Ok(());
        }
        held.own.retain(|p| forgotten.binary_search(p).is_err());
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
            let grown = keying.merge_shared(ledger, |_| true, |_, _| true, Some(&rows), &[]);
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
