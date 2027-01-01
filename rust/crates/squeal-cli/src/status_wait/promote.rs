//! Row 024-01 and 011-446, as TS `promotedWaitFiles`: the readers a named
//! source path selects. Under the cap the wait moves them up with its own
//! files. Past it, it moves up at most as many direct importers and ends
//! catch-up's quiet wait for the rest. Both go through one daemon-side
//! queue-only `Explicit::MoveUp` at the wait's revision and keys: a source
//! wait only reorders fast work already queued (spec 032 D15, 011 C15). It
//! never enqueues, asks a run or opens a group's moment.
use super::*;
use selection::File;
use squeal_daemon::socket::Explicit;
use squeal_store::{
    StoreError, StoreKind,
    repos::{PendingPhase, TestFileRef},
};

/// TS `SOURCE_PROMOTE_CAP` and `DIRECT_PROMOTE_CAP`.
pub(super) const CAP: usize = 50;

#[derive(Default, Debug, PartialEq, Eq)]
pub(super) struct Readers {
    /// Queued readers to move up, each at the key the wait read.
    pub promote: Vec<(TestFileRef, String)>,
    /// Past the cap: end catch-up's quiet wait for the readers left queued.
    pub release: bool,
    /// The revision the readers were read at. A wait decides only on a
    /// synced cut, where every selected row carries the observed revision.
    pub revision: i64,
}

impl Readers {
    pub fn is_empty(&self) -> bool {
        self.promote.is_empty() && !self.release
    }

    /// One queue-only request, at the revision and keys the wait read.
    pub fn move_up(&self, live: &Live, end: Instant) -> std::io::Result<()> {
        let action = Explicit::MoveUp {
            revision: self.revision,
            files: self.promote.clone(),
            release: self.release,
        };
        live.explicit(action, end)
    }

    /// Whether moving these up already did all that `later` asks. Past the
    /// cap, one share of the direct importers is enough for a revision.
    pub fn covers(&self, later: &Readers) -> bool {
        self.revision == later.revision
            && self.release == later.release
            && (self.release || later.promote.iter().all(|f| self.promote.contains(f)))
    }
}

/// Selected files a source path reads, not named by their own path or a folder.
fn from_sources(selected: &Selection) -> Vec<&File> {
    selected
        .files
        .iter()
        .filter(|f| f.source && !f.named && !f.folder)
        .collect()
}

/// Readers the clone already queued on the fast lanes (live or stored), not
/// current. A merely stale reader or one awaiting its group's moment is never
/// moved up here; the daemon checks the same again when it moves them.
fn queued<'a>(from: &[&'a File]) -> Vec<&'a squeal_states::model::KeyRow> {
    from.iter()
        .filter(|f| {
            f.state != Validity::Current
                && f.row.key.is_some()
                && (f.live == Some(phases::Phase::Queued)
                    || (f.live.is_none() && f.row.pending == Some(PendingPhase::Queued)))
        })
        .map(|f| &f.row)
        .collect()
}

fn keyed<'a>(
    rows: impl Iterator<Item = &'a squeal_states::model::KeyRow>,
) -> Vec<(TestFileRef, String)> {
    rows.filter_map(|r| Some((r.test_file.clone(), r.key.clone()?)))
        .collect()
}

pub(super) fn readers(store: &Store, selected: &Selection) -> Result<Readers, StoreError> {
    let from = from_sources(selected);
    let own = selected.files.iter().filter(|f| f.named).count();
    let waiting = queued(&from);
    let Some(revision) = waiting.first().map(|r| r.revision) else {
        return Ok(Readers::default());
    };
    // TS measures the whole selection, current files included.
    if own + from.len() <= CAP {
        return Ok(Readers {
            promote: keyed(waiting.iter().copied()),
            release: false,
            revision,
        });
    }
    let sources = selected
        .paths
        .iter()
        .filter(|p| p["kind"] == "source")
        .filter_map(|p| p["path"].as_str())
        .collect::<Vec<_>>();
    let imports = squeal_store::read(&store.paths.store, StoreKind::Main, |db| {
        waiting
            .iter()
            .map(|row| walks::direct(db, row, &sources))
            .collect::<Result<Vec<_>, _>>()
    })?;
    let taken = split(&sources, waiting.len(), &imports);
    Ok(Readers {
        promote: keyed(taken.iter().map(|&i| waiting[i])),
        release: true,
        revision,
    })
}

/// One source at a time in turn, each file once, at most `CAP` in all.
fn split(sources: &[&str], waiting: usize, imports: &[Vec<String>]) -> Vec<usize> {
    let lists = sources
        .iter()
        .map(|s| {
            (0..waiting)
                .filter(|&i| imports[i].iter().any(|p| p == s))
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let longest = lists.iter().map(Vec::len).max().unwrap_or_default();
    let mut taken = Vec::<usize>::new();
    'fill: for i in 0..longest {
        for list in &lists {
            let Some(&at) = list.get(i) else { continue };
            if taken.contains(&at) {
                continue;
            }
            if taken.len() >= CAP {
                break 'fill;
            }
            taken.push(at);
        }
    }
    taken
}

/// Chunks the socket admits: at most 1024 files and bounded name bytes.
pub(super) fn chunks(files: &[TestFileRef]) -> Vec<&[TestFileRef]> {
    let mut out = vec![];
    let mut rest = files;
    while !rest.is_empty() {
        let mut left = 200 * 1024usize;
        let count = rest
            .iter()
            .take(1024)
            .take_while(|f| {
                let n = f.project.len() + f.path.len();
                left.checked_sub(n).map(|l| left = l).is_some()
            })
            .count()
            .max(1);
        let (chunk, tail) = rest.split_at(count);
        out.push(chunk);
        rest = tail;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use squeal_states::model::KeyRow;

    fn row(i: usize) -> KeyRow {
        KeyRow {
            test_file: TestFileRef::new("", format!("t{i}.test.mjs")),
            key: Some(format!("k{i}")),
            revision: 3,
            pending: None,
        }
    }

    #[test]
    fn past_the_cap_takes_direct_importers_in_turn_and_leaves_the_rest() {
        // Files 0..80 import a.mjs directly, 60..70 also b.mjs; the rest only reach them.
        let imports = (0..120)
            .map(|i| {
                let mut v = vec![];
                if i < 80 {
                    v.push("a.mjs".to_owned());
                }
                if (60..70).contains(&i) {
                    v.push("b.mjs".to_owned());
                }
                v
            })
            .collect::<Vec<_>>();
        let taken = split(&["a.mjs", "b.mjs"], 120, &imports);
        assert_eq!(taken.len(), CAP);
        // b.mjs keeps some of its importers beside a.mjs's many.
        assert_eq!(taken[..2], [0, 60]);
        assert!(!taken.contains(&100));
        let rows = (0..3).map(row).collect::<Vec<_>>();
        let keyed = keyed([&rows[2], &rows[0]].into_iter());
        assert_eq!(
            keyed[0],
            (TestFileRef::new("", "t2.test.mjs"), "k2".to_owned())
        );
    }

    fn file(
        i: usize,
        state: Validity,
        live: Option<phases::Phase>,
        stored: Option<PendingPhase>,
    ) -> File {
        File {
            row: KeyRow {
                pending: stored,
                ..row(i)
            },
            state,
            verdict: None,
            seen: None,
            told: false,
            away: None,
            why: None,
            named: false,
            source: true,
            folder: false,
            live,
        }
    }

    // Only work the clone already queued moves up: a stale, unknown or
    // running reader, a named file or one under a folder is never scheduled here.
    #[test]
    fn only_queued_source_readers_are_moved_up() {
        use Validity::{Current, Pending, Stale, Unknown};
        use phases::Phase::{Awaits, Queued, Running};
        let mut files = vec![
            file(0, Pending, Some(Queued), None),
            file(1, Pending, None, Some(PendingPhase::Queued)),
            file(2, Stale, None, None),
            file(3, Unknown, None, None),
            file(4, Pending, Some(Running), None),
            file(5, Current, None, None),
            file(6, Pending, Some(Queued), None),
            file(7, Pending, Some(Queued), None),
            // A row withdrawn from the live queue is not taken from its stored phase.
            file(8, Pending, Some(Running), Some(PendingPhase::Queued)),
            // A reader awaiting its group's moment is never moved up.
            file(10, Stale, Some(Awaits), None),
        ];
        files[6].named = true;
        files[7].folder = true;
        let mut unkeyed = file(9, Pending, Some(Queued), None);
        unkeyed.row.key = None;
        files.push(unkeyed);
        let selection = Selection::of(files);
        let from = from_sources(&selection);
        let paths = queued(&from)
            .iter()
            .map(|r| r.test_file.path.as_str())
            .collect::<Vec<_>>();
        assert_eq!(paths, ["t0.test.mjs", "t1.test.mjs"]);
    }

    // A second request is saved only when the first did all of it: the same
    // revision, and every file at the key it was moved up with.
    #[test]
    fn an_earlier_move_covers_only_the_same_revision_files_and_keys() {
        let of = |revision, rows: &[usize], release| Readers {
            promote: keyed(rows.iter().map(|&i| row(i)).collect::<Vec<_>>().iter()),
            release,
            revision,
        };
        let first = of(3, &[0, 1], false);
        assert!(first.covers(&of(3, &[1], false)));
        assert!(!first.covers(&of(4, &[1], false)));
        assert!(!first.covers(&of(3, &[1, 2], false)));
        assert!(!first.covers(&of(3, &[1], true)));
        let mut rekeyed = of(3, &[1], false);
        rekeyed.promote[0].1 = "other".to_owned();
        assert!(!first.covers(&rekeyed));
        assert!(of(3, &[0], true).covers(&of(3, &[2], true)));
    }

    #[test]
    fn chunks_respect_the_socket_bounds() {
        let many = (0..2500)
            .map(|i| TestFileRef::new("", format!("t{i}.test.mjs")))
            .collect::<Vec<_>>();
        let sizes = chunks(&many).iter().map(|c| c.len()).collect::<Vec<_>>();
        assert_eq!(sizes, [1024, 1024, 452]);
        let long = (0..3)
            .map(|i| TestFileRef::new("", format!("{i}{}", "x".repeat(150 * 1024))))
            .collect::<Vec<_>>();
        assert_eq!(chunks(&long).len(), 3);
    }
}
