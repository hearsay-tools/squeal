//! Row 024-01 and 011-446, as TS `promotedWaitFiles`: the readers a named
//! source path selects. Under the cap the wait promotes them with its own
//! files. Past it, it promotes at most as many direct importers and asks the
//! clone to take the rest off catch-up's quiet wait in queue order.
use super::*;
use selection::File;
use squeal_store::{
    StoreError, StoreKind,
    repos::{PendingPhase, TestFileRef},
};

/// TS `SOURCE_PROMOTE_CAP` and `DIRECT_PROMOTE_CAP`.
pub(super) const CAP: usize = 50;

#[derive(Default, Debug, PartialEq, Eq)]
pub(super) struct Readers {
    pub promote: Vec<TestFileRef>,
    pub backlog: Vec<TestFileRef>,
}

/// Selected files a source path reads, not named by their own path or a folder.
fn from_sources(selected: &Selection) -> Vec<&File> {
    selected
        .files
        .iter()
        .filter(|f| f.source && !f.named && !f.folder)
        .collect()
}

/// Readers the clone already queued (live or stored), not current. Rust's
/// `request` enqueues new work even for an unknown, lookup-only or non-edit
/// miss, so a merely stale reader is never moved up or released here.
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

pub(super) fn readers(store: &Store, selected: &Selection) -> Result<Readers, StoreError> {
    let from = from_sources(selected);
    let own = selected.files.iter().filter(|f| f.named).count();
    let waiting = queued(&from);
    if waiting.is_empty() {
        return Ok(Readers::default());
    }
    // TS measures the whole selection, current files included.
    if own + from.len() <= CAP {
        return Ok(Readers {
            promote: waiting.iter().map(|r| r.test_file.clone()).collect(),
            backlog: vec![],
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
    Ok(split(&sources, &waiting, &imports))
}

/// One source at a time in turn, each file once, at most `CAP` in all.
fn split(
    sources: &[&str],
    waiting: &[&squeal_states::model::KeyRow],
    imports: &[Vec<String>],
) -> Readers {
    let lists = sources
        .iter()
        .map(|s| {
            (0..waiting.len())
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
    Readers {
        promote: taken
            .iter()
            .map(|&i| waiting[i].test_file.clone())
            .collect(),
        backlog: (0..waiting.len())
            .filter(|i| !taken.contains(i))
            .map(|i| waiting[i].test_file.clone())
            .collect(),
    }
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
    fn past_the_cap_takes_direct_importers_in_turn_and_backlogs_the_rest() {
        let rows = (0..120).map(row).collect::<Vec<_>>();
        let waiting = rows.iter().collect::<Vec<_>>();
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
        let r = split(&["a.mjs", "b.mjs"], &waiting, &imports);
        assert_eq!(r.promote.len(), CAP);
        assert_eq!(r.backlog.len(), 120 - CAP);
        // b.mjs keeps some of its importers beside a.mjs's many.
        assert_eq!(r.promote[0].path, "t0.test.mjs");
        assert_eq!(r.promote[1].path, "t60.test.mjs");
        assert!(r.backlog.iter().all(|f| !r.promote.contains(f)));
        assert!(r.backlog.iter().any(|f| f.path == "t100.test.mjs"));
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
        use phases::Phase::{Queued, Running};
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
