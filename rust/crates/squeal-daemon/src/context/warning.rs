use super::*;
use crate::{consumers::Change, scratch::Scratch, sql_budget::HOOKS_READ, writer::snapshot};
use squeal_text::daemon;
use std::{
    collections::HashMap,
    io,
    path::Path,
    time::{Duration, Instant},
};

/// The most of a hook's time that the first look at the edited files may take.
/// The look before the message goes out takes about as long again.
const LOOK: Duration = Duration::from_millis(150);

/// The edited files that the hint about files without tests can name. It never
/// costs the hook its news: a path that cannot be read is left out, and without
/// the time to look at all of them there is no hint (032-1042).
/// The default gives no hint.
#[derive(Default, PartialEq)]
pub struct Existing(Option<Found>);

#[derive(PartialEq)]
struct Found {
    pin: Pin,
    revision: i64,
    changed: paths::Changed,
    /// Code files that this agent was not told of, then those on the disk.
    asked: Vec<String>,
    paths: Vec<J>,
}

impl Existing {
    /// False: this hook gives no hint.
    pub(crate) fn known(&self) -> bool {
        self.0.is_some()
    }
}

impl External {
    /// Capture the input set in SQL. Release the snapshot before touching files.
    pub fn existing(&self, scratch: &Scratch, pin: &Pin, end: Instant) -> io::Result<Existing> {
        external::deadline(end)?;
        let root = Path::new(&self.root);
        scratch.validate_root(root)?;
        let began = Instant::now();
        let by = began + LOOK.min((end - began) / 4);
        let (revision, changed, asked) = snapshot(scratch, StoreKind::Main, |tx| {
            let (revision, changed) = self.edited(tx, pin)?;
            let asked = untold(&slot(tx, pin, Slot::Uncovered)?, &changed.seen);
            Ok((revision, changed, asked))
        })?;
        Ok(Existing(on_disk(root, &asked, by).map(|paths| Found {
            pin: pin.clone(),
            revision,
            changed,
            asked,
            paths,
        })))
    }

    /// Whether all that a hint relies on is still as it was. The message already
    /// has the hint, so this look may take all the time that the hook has left.
    pub(crate) fn still(
        &self,
        scratch: &Scratch,
        old: &Existing,
        end: Instant,
    ) -> io::Result<bool> {
        let Some(old) = &old.0 else {
            return Ok(true);
        };
        let (revision, changed) =
            snapshot(scratch, StoreKind::Main, |tx| self.edited(tx, &old.pin))?;
        if (revision, &changed) != (old.revision, &old.changed) {
            return Ok(false);
        }
        let paths = on_disk(Path::new(&self.root), &old.asked, end);
        Ok(paths.ok_or(io::ErrorKind::TimedOut)? == old.paths)
    }

    fn edited(&self, tx: &Transaction<'_>, pin: &Pin) -> Result<(i64, paths::Changed)> {
        if pin.key().identity().worktree_id != self.id || !pin.current(tx)? {
            return Err(Error::InvalidQuery);
        }
        let s = &Snapshot::borrowed(tx, StoreKind::Main);
        let latest = repos::latest_revision(s, &self.id).map_err(store)?;
        Ok((latest.map_or(0, |r| r.number), paths::changed(tx, pin)?))
    }

    /// Only call for an edit. `showing` means a header actually accompanies this line.
    pub fn warning(
        &self,
        tx: &Transaction<'_>,
        pin: &Pin,
        status: &Status,
        edit: Option<(&Existing, &[Option<Vec<J>>])>,
        command: &J,
        showing: bool,
    ) -> Result<(header::Warning, Option<Patch>)> {
        // An engine that has not reported yet looks down, but it runs (032-545).
        let missing = self.live.edit_down.as_ref().filter(|_| !self.unanswered);
        let unavailable = missing.map(down).transpose()?;
        let mut told: Vec<J> = slot(tx, pin, Slot::Uncovered)?
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_js_str().cloned())
            .collect();
        let prior = told.len();
        let mut paths = &[][..];
        let configuration;
        let mut closures = Vec::new();
        if let (None, Some((Existing(Some(e)), paths_by_file))) = (&unavailable, edit)
            && status.header.listed
            && !status.header.pending
            && self.live.scanned
            // What changed since the look belongs to the next hook's hint.
            && e.revision == status.revision
            && paths::changed(tx, pin)? == e.changed
        {
            if paths_by_file.len() != status.keys.len() || &e.pin != pin {
                return Err(Error::InvalidQuery);
            }
            paths = &e.paths;
            for (file, closure) in status.keys.iter().zip(paths_by_file) {
                // Every listed file covers itself. A missing key is not a trusted closure.
                closures.push(file.key.as_ref().and(closure.as_deref()));
                told.push(J::from(&file.test_file.path));
            }
            if !paths.is_empty() && !closures.is_empty() {
                configuration = environments(tx, &self.id)?;
                closures.extend(configuration.iter().map(Option::as_deref));
            }
        }
        let coverage = header::Coverage {
            enabled: self
                .loaded
                .policy
                .get("delivery")
                .is_some_and(|p| p["uncoveredEdits"].as_bool() == Some(true)),
            fresh_complete_listing: !closures.is_empty(),
            changed_existing: paths,
            already_told: &told,
            closures: &closures,
        };
        let warning = header::warning(
            true,
            unavailable.as_ref(),
            showing && status.header.restarts(),
            command,
            &coverage,
        )
        .map_err(invalid)?;
        let patch = if warning.append_uncovered.is_empty() {
            None
        } else {
            told.truncate(prior);
            told.extend_from_slice(&warning.append_uncovered);
            Some(pin.patch(tx, Change::Uncovered(told))?)
        };
        Ok((warning, patch))
    }
}

/// What each project's environment stands for: the runner's configuration, the
/// files that this imports, and those that run before the tests. Every test of the
/// project depends on them, though none reads them (032-1283). None: the list is
/// not stored yet, or cannot be read here.
pub(super) fn environments(tx: &Transaction<'_>, wt: &str) -> Result<Vec<Option<Vec<J>>>> {
    let mut lists = tx.prepare(
        "SELECT w.files FROM worktree_environment_hashes e LEFT JOIN environment_walks w
         ON w.project=e.project AND w.environment=e.hash WHERE e.worktree_id=?",
    )?;
    let mut left = HOOKS_READ.0;
    let lists = lists.query_map([wt], |r| {
        let text = r.get_ref(0)?.as_str_or_null()?;
        Ok(text.and_then(|text| {
            left = left.checked_sub(text.len())?;
            let list = parse(text).ok()?;
            let names = list.as_array()?.iter();
            names.map(|name| name.as_js_str().cloned()).collect()
        }))
    })?;
    lists.collect()
}

/// The code files of `paths` that this agent was not told of.
pub(super) fn untold(told: &Value, paths: &[String]) -> Vec<String> {
    let told = told.as_array().into_iter().flatten();
    let told: HashSet<_> = told.filter_map(Value::as_js_str).collect();
    let code = paths.iter().filter(|p| {
        let path = J::from(*p);
        header::code(&path) && !told.contains(&path)
    });
    code.cloned().collect()
}

/// Those of `paths` that exist, as they are named. A path out of the root, or one
/// that cannot be read, is not among them. None: not all were looked at in time.
fn on_disk(root: &Path, paths: &[String], by: Instant) -> Option<Vec<J>> {
    let inside = |path: &Path| path.canonicalize().is_ok_and(|p| p.starts_with(root));
    let mut folders = HashMap::new();
    let mut found = Vec::new();
    for path in paths {
        if Instant::now() >= by {
            return None;
        }
        if path.contains('\0') || path.split('/').any(|part| matches!(part, "" | "." | "..")) {
            continue;
        }
        let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
        let within = *folders
            .entry(folder)
            .or_insert_with(|| inside(&root.join(folder)));
        let file = root.join(path);
        // Only a link can lead out of its folder.
        let exists = within
            && file
                .symlink_metadata()
                .is_ok_and(|m| !m.is_symlink() || inside(&file));
        if exists {
            found.push(J::from(path));
        }
    }
    Some(found)
}

// The paid edit can observe a different down daemon from the header.
fn down(d: &squeal_presence::Down) -> Result<daemon::Down> {
    let mut runs = Vec::new();
    for r in d.died.iter().flatten() {
        let test_files = r
            .test_files
            .as_array()
            .ok_or(Error::InvalidQuery)?
            .iter()
            .map(|v| squeal_text::views::TestFileRef::decode(v, "edit").map_err(invalid))
            .collect::<Result<_>>()?;
        runs.push(daemon::InFlightRun {
            id: r.id.as_str().into(),
            revision: r.revision as f64,
            test_files,
        });
    }
    Ok(daemon::Down {
        since: d.since.map(|n| n as f64),
        stopping: d.stopping.as_ref().map(|s| daemon::Stopping {
            from: s.from.clone(),
            since: s.since,
            to: s.to.as_ref().map(|(to, _)| to.clone()),
            overdue: s.overdue,
        }),
        starting_since: d.starting.map(|s| s.since),
        start_mark: d.starting.map(|s| match s.mark {
            squeal_presence::StartMark::Start => daemon::StartMark::Start,
            squeal_presence::StartMark::Spawn => daemon::StartMark::Spawn,
        }),
        start_slow: d.start_slow,
        start_stopped: d.start_stopped,
        resting: false,
        stopped: d.stopped,
        until_start: d.stopped && d.until_start,
        died: d.died.as_ref().map(|_| daemon::Death { runs }),
        heartbeat_late: d.heartbeat_late,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::symlink};

    /// Each odd path is left out alone, and no time left is no answer.
    #[test]
    fn only_files_of_the_project_are_on_the_disk() {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().canonicalize().unwrap();
        let root = base.join("root");
        for dir in [root.join("a/b"), base.join("out")] {
            fs::create_dir_all(dir).unwrap();
        }
        for file in ["root/a/b/x.ts", "root/y.ts", "out/z.ts"] {
            fs::write(base.join(file), "").unwrap();
        }
        for (to, link) in [
            ("../out", "out"),
            ("../out/z.ts", "away.ts"),
            ("round.ts", "round.ts"),
            ("nothing.ts", "broken.ts"),
            ("y.ts", "inside.ts"),
            ("a", "folder"),
        ] {
            symlink(to, root.join(link)).unwrap();
        }
        let paths = [
            "a/b/x.ts",
            "out/z.ts",
            "away.ts",
            "round.ts",
            "broken.ts",
            "gone/x.ts",
            "y.ts/x.ts",
            "../root/y.ts",
            "a//b/x.ts",
            "nul\0.ts",
            "long".repeat(100).as_str(),
            "inside.ts",
            "folder/b/x.ts",
            "y.ts",
        ]
        .map(String::from);
        let soon = Instant::now() + Duration::from_secs(60);
        let found = on_disk(&root, &paths, soon).unwrap();
        assert_eq!(
            found,
            ["a/b/x.ts", "inside.ts", "folder/b/x.ts", "y.ts"].map(J::from)
        );
        assert!(on_disk(&root, &paths, Instant::now()).is_none());
        assert!(on_disk(&root, &[], Instant::now()).is_some());
    }
}
