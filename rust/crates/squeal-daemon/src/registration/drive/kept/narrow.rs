//! The selection made by a client that did not stay for the listing. Never
//! widen a path request to the entire group, even when the path is unknown.
use super::*;
use crate::{narrow, writer};
use squeal_store::StoreKind;
use std::collections::{HashMap, HashSet};

/// One large-source cut per registration. The import graphs and durations
/// are read off the engine's thread. A new listing invalidates that cut.
pub(super) struct Reading {
    run: Kept,
    stamp: (i64, u64),
    job: thread::JoinHandle<io::Result<HashSet<TestFileRef>>>,
}

pub(super) fn request(
    owner: &Owner,
    e: &mut WorktreeEngine,
    analysis: &analysis::Analysis,
    run: &Kept,
    reading: &mut Option<Reading>,
) -> io::Result<bool> {
    let view = e.status_view();
    let stamp = (view.control().revision, view.withdrawals());
    if let Some(previous) = reading {
        if !previous.job.is_finished() {
            return Ok(false);
        }
        let previous = reading.take().unwrap();
        let found = previous
            .job
            .join()
            .map_err(|_| io::Error::other("kept selection reader panicked"))??;
        if previous.stamp != stamp || &previous.run != run {
            return Ok(false);
        }
        return queue(owner, e, found);
    }
    let Kept::Paths { group, paths } = run else {
        unreachable!()
    };
    let tier = view
        .policy()
        .policy
        .get("runner")
        .and_then(|r| r["tierSize"].as_i64())
        .unwrap_or(4) as usize;
    let own: HashSet<_> = view.files().map(|r| r.path).collect();
    let mut sources: HashMap<_, Vec<usize>> = paths
        .iter()
        .filter(|p| !own.contains(p.as_str()))
        .map(|p| (p.clone(), vec![]))
        .collect();
    let mut selected = HashSet::new();
    let mut files = vec![];
    for row in view
        .file_details()
        .filter(|row| row.owner.is_some_and(|g| g.name == group.as_str()))
    {
        let f = row.file;
        let file = TestFileRef::new(f.project, f.path);
        if paths.iter().any(|p| p == f.path) {
            selected.insert(file.clone());
        }
        if sources.is_empty() {
            continue;
        }
        let Some(walk) = analysis.walks(&file, f.key) else {
            return Ok(false);
        };
        let reaches = walk
            .filter(|p| sources.contains_key(*p))
            .collect::<HashSet<_>>();
        for (path, hits) in &mut sources {
            if reaches.contains(path.as_str()) || view.starts_with(f.project, path) {
                hits.push(files.len());
            }
        }
        files.push((file, f.key.to_owned()));
    }
    sources.retain(|_, hits| {
        if hits.len() > tier {
            return true;
        }
        selected.extend(hits.iter().map(|&i| files[i].0.clone()));
        false
    });
    if sources.is_empty() {
        return queue(owner, e, selected);
    }
    let tests = own.into_iter().map(str::to_owned).collect::<Vec<_>>();
    let scratch = owner.pool.scratch.clone();
    let bell = owner.mail.bell().clone();
    let job = thread::Builder::new()
        .name("kept-selection".into())
        .spawn(move || {
            let end = Instant::now() + Duration::from_secs(30);
            let names = narrow::namesakes(tests.iter().map(String::as_str));
            let result = writer::snapshot(&scratch, StoreKind::Main, |db| {
                for (path, mut hits) in sources {
                    if let Err(e) =
                        narrow::reduce(db, end, tier, &path, &names(&path), &mut hits, |i| {
                            Ok((&files[i].0, &files[i].1))
                        })
                    {
                        return selection_error(e);
                    }
                    selected.extend(hits.into_iter().map(|i| files[i].0.clone()));
                }
                Ok(Ok(selected))
            });
            bell.knock();
            result?
        })?;
    *reading = Some(Reading {
        run: run.clone(),
        stamp,
        job,
    });
    Ok(false)
}
fn queue(
    owner: &Owner,
    e: &mut WorktreeEngine,
    selected: HashSet<TestFileRef>,
) -> io::Result<bool> {
    let owed = e
        .status_view()
        .files()
        .filter(|f| !f.current)
        .map(|f| TestFileRef::new(f.project, f.path))
        .filter(|file| selected.contains(file))
        .collect::<Vec<_>>();
    if !owed.is_empty() {
        e.request(&owed, owner.pool.now().saturating_add(PROMOTE_MS))?;
    }
    Ok(true)
}

fn selection_error<T>(error: io::Error) -> rusqlite::Result<io::Result<T>> {
    // Let the snapshot observe SQLite failures, not timeouts or invalid imports.
    match error.downcast::<rusqlite::Error>() {
        Ok(sql) => Err(sql),
        Err(other) => Ok(Err(other)),
    }
}

#[test]
fn a_kept_selection_marks_damage_first_seen_reading_imports() {
    use std::{fs, os::unix::fs::FileExt, sync::atomic::Ordering};
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    crate::common::git(&root, &["init", "-q"]);
    let mut scratch = Scratch::ensure_live(&root).unwrap();
    writer::Writers::open(&scratch).unwrap().close().unwrap();
    scratch.damaged = Some(Arc::default());
    let path = scratch.database(StoreKind::Main).unwrap();
    let page: u32 = rusqlite::Connection::open(&path)
        .unwrap()
        .query_row(
            "SELECT rootpage FROM sqlite_schema WHERE name='test_file_imports'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .unwrap()
        .write_all_at(&[0; 4096], 4096 * u64::from(page - 1))
        .unwrap();
    let file = TestFileRef::new("app", "x.test.mjs");
    let end = Instant::now() + Duration::from_secs(30);
    let mut read_failed = false;
    let error = writer::snapshot(&scratch, StoreKind::Main, |db| {
        let error = narrow::reduce(db, end, 1, "x.mjs", &[], &mut vec![0], |_| Ok((&file, "k")))
            .unwrap_err();
        let result = selection_error::<()>(error);
        // COMMIT can independently return CORRUPT. The read itself must fail.
        read_failed = result.is_err();
        result
    })
    .unwrap_err();
    assert!(read_failed);
    assert_eq!(
        error
            .downcast::<rusqlite::Error>()
            .unwrap()
            .sqlite_error_code(),
        Some(rusqlite::ErrorCode::DatabaseCorrupt)
    );
    assert!(scratch.damaged.unwrap().load(Ordering::Relaxed));
    assert!(path.with_extension("sqlite.check-failed").exists());
}
