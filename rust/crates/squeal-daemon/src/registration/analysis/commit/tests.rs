//! Count only evidence at a committed key. Never run on a temporary checkout.
use super::*;
const NOT_DETERMINED_KEPT: usize = 10;
const THROUGH_KEPT: usize = 5;

pub(super) fn ended(e: &WorktreeEngine, waiting: &Value) -> bool {
    let Some(rows) = waiting.as_array().filter(|r| !r.is_empty()) else {
        return true;
    };
    let pending: HashSet<_> = rows
        .iter()
        .filter_map(|r| {
            Some((
                r["project"].as_str()?,
                r["path"].as_str()?,
                r["key"].as_str()?,
            ))
        })
        .collect();
    !e.status_view().files().any(|f| {
        pending.contains(&(f.project, f.path, f.key))
            && (matches!(f.phase, Some(Phase::Running(_)))
                || e.commit_asked(&TestFileRef::new(f.project, f.path), f.key))
    })
}

#[derive(Default)]
struct Counts {
    files: i64,
    failures: i64,
    unknown: i64,
    apart: i64,
    untracked: i64,
    unanswered: i64,
    named: Vec<Value>,
    waiting: Vec<Value>,
    asks: Vec<TestFileRef>,
}
impl Counts {
    fn name(&mut self, file: &TestFileRef, paths: &[&str], side: &Side) {
        self.apart += 1;
        if !paths.is_empty() {
            let mut tracked = paths
                .iter()
                .filter(|p| side.committed.contains_key(**p))
                .peekable();
            if tracked.peek().is_none() {
                self.untracked += 1;
            } else if tracked.all(|p| side.unanswered.contains(*p)) {
                self.unanswered += 1;
            }
        }
        if self.named.len() >= NOT_DETERMINED_KEPT {
            return;
        }
        let kept = &paths[..paths.len().min(THROUGH_KEPT)];
        let silent: Vec<_> = kept
            .iter()
            .filter(|p| side.unanswered.contains(**p))
            .copied()
            .collect();
        let mut named = Object::new();
        named.insert("project", &file.project);
        named.insert("path", &file.path);
        named.insert("through", kept.to_vec());
        if paths.len() > kept.len() {
            named.insert("more", (paths.len() - kept.len()) as i64);
        }
        if paths.is_empty() {
            named.insert("deleted", true);
        }
        if !silent.is_empty() {
            named.insert("unanswered", silent);
        }
        self.named.push(named.into());
    }
    fn finish(self) -> (Value, Vec<Value>) {
        let mut counts = Object::new();
        counts.insert("files", self.files);
        counts.insert("failures", self.failures);
        counts.insert("notDetermined", self.apart);
        counts.insert("running", self.waiting.len() as i64);
        counts.insert("unknown", self.unknown);
        if self.untracked > 0 {
            counts.insert("untracked", self.untracked);
        }
        if self.unanswered > 0 {
            counts.insert("unanswered", self.unanswered);
        }
        if !self.named.is_empty() {
            counts.insert("notDeterminedFiles", self.named);
        }
        (counts.into(), self.waiting)
    }
}

fn deleted(
    pool: &Pool,
    input: &Input,
    e: &WorktreeEngine,
    side: &Side,
) -> io::Result<Vec<TestFileRef>> {
    let view = e.status_view();
    let mut projects = HashSet::new();
    let mut listed = HashSet::new();
    for f in view.files() {
        projects.insert(f.project);
        listed.insert(f.path);
    }
    let mut known = writer::snapshot(&pool.scratch, StoreKind::Main, |tx| {
        let mut stmt = tx.prepare("SELECT project,path FROM test_files ORDER BY path,project")?;
        let rows = stmt.query_map([], |r| {
            Ok(TestFileRef::new(
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
            ))
        })?;
        rows.filter(|r| {
            r.as_ref().map_or(true, |f| {
                projects.contains(f.project.as_str())
                    && !listed.contains(f.path.as_str())
                    && side.committed.contains_key(&f.path)
                    && !input.files.contains_key(&f.path)
            })
        })
        .collect::<rusqlite::Result<Vec<_>>>()
    })?;
    known.dedup_by(|a, b| a.path == b.path);
    known.retain(|f| {
        input
            .env
            .root()
            .join(&f.path)
            .symlink_metadata()
            .is_err_and(|e| e.kind() == io::ErrorKind::NotFound)
    });
    Ok(known)
}

pub(super) fn tally(
    pool: &Pool,
    input: &Input,
    e: &mut WorktreeEngine,
    walks: &walks::Walks,
    side: &Side,
    ask: bool,
) -> io::Result<(Value, Vec<Value>)> {
    let mut counts = Counts::default();
    for file in deleted(pool, input, e, side)? {
        counts.files += 1;
        counts.name(&file, &[], side);
    }
    for detail in e.status_view().file_details() {
        counts.files += 1;
        let row = detail.file;
        let file = TestFileRef::new(row.project, row.path);
        let closure = || walks.paths(&file, row.key).into_iter().flatten();
        if !detail.keyed || walks.paths(&file, row.key).is_none() {
            counts.unknown += 1;
            continue;
        };
        let mut apart: Vec<_> = side.environment.iter().map(String::as_str).collect();
        for p in closure().filter(|p| side.different.contains(*p)) {
            if !apart.contains(&p) {
                apart.push(p);
            }
        }
        if !apart.is_empty() {
            counts.name(&file, &apart, side);
            continue;
        }
        if row.current {
            if let Some(k) = row.known {
                counts.failures += k
                    .states
                    .iter()
                    .filter(|s| s.outcome == Outcome::Fail)
                    .count() as i64;
            }
            continue;
        }
        let moment = detail
            .owner
            .filter(|g| g.index.is_some())
            .and_then(|g| g.at.as_str());
        if ask
            && moment == Some("commit")
            && (e.commit_asked(&file, row.key)
                // One run per new HEAD: only a report's first count asks (032-585).
                || row.rests
                || side.every
                || closure().any(|p| side.changed.contains(p)))
        {
            counts
                .waiting
                .push(object! {"project"=>row.project,"path"=>row.path,"key"=>row.key});
            counts.asks.push(file);
        } else if matches!(moment, Some("commit" | "manual"))
            || !matches!(row.phase, Some(Phase::Queued | Phase::Running(_)))
        {
            counts.unknown += 1;
        }
    }
    e.request_commit(&counts.asks)?;
    Ok(counts.finish())
}
