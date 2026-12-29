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
                        return Ok(Err(e));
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
