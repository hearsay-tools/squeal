use super::*;
use squeal_keys::failure::{SUMMARY_MAX_CHARS, cap};
use squeal_store::{ReadOptions, Snapshot, StoreError, StoreKind, read_with};
use std::collections::HashSet;

/// The reason a run left at the key that the file has now.
fn recorded(
    s: &Snapshot<'_>,
    worktree: &str,
    file: &TestFileRef,
) -> Result<Option<String>, StoreError> {
    let raw = s.meta(&format!("unknown-files:{worktree}"))?;
    let rows = raw.and_then(|raw| squeal_json::parse(&raw).ok());
    let rows = rows.as_ref().and_then(Value::as_array);
    let named = |v: &&Value| TestFileRef::from_json(&v["testFile"]).as_ref() == Some(file);
    let Some(row) = rows.into_iter().flatten().rev().find(named) else {
        return Ok(None);
    };
    let key: Option<String> = s
        .connection()
        .query_row(
            "SELECT key FROM test_file_keys WHERE worktree_id=? AND project=? AND path=?",
            (worktree, &file.project, &file.path),
            |row| row.get(0),
        )
        .map_err(|e| s.error(e))?;
    let stands = match key {
        Some(key) => row["key"] == key.as_str(),
        // No result of it is ever saved, and the entry says why.
        None => row["key"].is_null(),
    };
    let reason = row["reason"].as_js_str().filter(|_| stands);
    Ok(reason.map(|why| cap(why, SUMMARY_MAX_CHARS).to_string_lossy().into_owned()))
}

impl Live {
    pub(in crate::run) fn begin(
        &self,
        plan: &Plan,
        first: &Value,
        selection: &selection::Selection,
    ) -> io::Result<selection::Receipt> {
        let withdrawals = first["withdrawals"]
            .as_i64()
            .ok_or(io::ErrorKind::InvalidData)?;
        let receipt = self.send(|root, registration| Request::Explicit {
            root,
            registration,
            action: Explicit::Checkpoint {
                revision: selection.revision,
                withdrawals,
                fast: plan.args.mode == Mode::Fast,
                force: plan.args.force,
            },
        })?;
        if receipt["revision"] != selection.revision
            || receipt["total"] != selection.files.len() as i64
        {
            return Err(io::Error::other(
                "the inventory changed during the checkpoint",
            ));
        }
        let id = receipt["id"]
            .as_str()
            .filter(|id| !id.is_empty())
            .map(String::from)
            .ok_or(io::ErrorKind::InvalidData)?;
        let unknown: HashSet<_> = receipt["unknown"]
            .as_array()
            .ok_or(io::ErrorKind::InvalidData)?
            .iter()
            .filter_map(TestFileRef::from_json)
            .collect();
        let queued = receipt["queued"]
            .as_i64()
            .and_then(|n| usize::try_from(n).ok())
            .filter(|&n| n + unknown.len() <= selection.files.len())
            .ok_or(io::ErrorKind::InvalidData)?;
        Ok(selection::Receipt {
            id,
            queued,
            unknown,
        })
    }

    fn resting(&self) -> io::Result<bool> {
        let reply = whole(|| self.inventory(false), || self.pause())?;
        let mut rows = reply["files"].as_array().into_iter().flatten();
        Ok(rows.any(|row| row["rests"].as_bool() == Some(true)))
    }

    pub(in crate::run) fn install_command(&self) -> Option<String> {
        let db = self.layout.database(StoreKind::Main).ok()?;
        let id = worktree_id_for(&self.root).ok()?;
        read_with(&db, StoreKind::Main, ReadOptions::default(), |s| {
            s.meta(&format!("install-command.{id}"))
        })
        .ok()?
    }

    /// A folder that holds up a test, if nothing else is left to wait for.
    fn only_folder(&self) -> io::Result<Option<String>> {
        let reply = self.inventory(false)?;
        let rows = reply["files"].as_array().into_iter().flatten();
        let mut folder = None;
        for row in rows {
            if matches!(row["phase"].as_str(), Some("queued" | "running")) {
                return Ok(None);
            }
            folder = folder.or(row["awaitsFolder"].as_str());
        }
        Ok(folder.map(String::from))
    }

    /// Why a file has no result, as its last run left it in the store.
    pub(in crate::run) fn reason(&self, file: &TestFileRef) -> Option<String> {
        let db = self.layout.database(StoreKind::Main).ok()?;
        let worktree = worktree_id_for(&self.root).ok()?;
        squeal_store::read(&db, StoreKind::Main, |s| {
            if let Some(why) = recorded(s, &worktree, file)? {
                return Ok(why);
            }
            s.connection()
                .query_row(
                    "SELECT s.summary FROM known_states s JOIN checks c ON c.id=s.check_id
                     WHERE s.worktree_id=? AND c.project=? AND c.test_path=?
                     AND (s.outcome='unknown' OR s.validity='unknown') AND s.summary<>''
                     ORDER BY c.id LIMIT 1",
                    (&worktree, &file.project, &file.path),
                    |row| row.get(0),
                )
                .map_err(|e| s.error(e))
        })
        .ok()
    }

    /// The global setups of these projects that failed and have not worked since.
    /// The stable counts them in every verdict (032-1415).
    pub(in crate::run) fn broken_setups(&self, projects: &HashSet<&str>) -> io::Result<usize> {
        let db = self.layout.database(StoreKind::Main)?;
        let worktree = worktree_id_for(&self.root)?;
        let rows = squeal_store::read(&db, StoreKind::Main, |s| {
            let of = "SELECT c.project FROM known_states s JOIN checks c ON c.id=s.check_id
                      WHERE s.worktree_id=? AND c.kind='setup' AND s.outcome='fail'";
            let mut query = s.connection().prepare(of).map_err(|e| s.error(e))?;
            let rows = query.query_map([&worktree], |row| row.get::<_, String>(0));
            let rows: Result<Vec<_>, _> = rows.map_err(|e| s.error(e))?.collect();
            rows.map_err(|e| s.error(e))
        });
        let rows = rows.map_err(io::Error::other)?;
        Ok(rows
            .iter()
            .filter(|p| projects.contains(p.as_str()))
            .count())
    }

    /// Completion is a committed writer fact, not a local count of current files.
    /// Its row keeps the request's revision until it completes, then names the
    /// one it was confirmed at. A final live refresh still has to corroborate the selected file keys.
    ///
    /// `Some` is why it ended without a verdict. The caller's read then says
    /// which files have no result: some can still run (032-737). `folder` is one in
    /// which somebody writes, if that held it up to the deadline.
    pub(in crate::run) fn wait_checkpoint(
        &self,
        id: &str,
        revision: i64,
        (fast, rests): (bool, bool),
        folder: &mut Option<String>,
    ) -> io::Result<Option<String>> {
        let late = |_| {
            io::Error::new(
                io::ErrorKind::TimedOut,
                "the deadline passed before checkpoint completion",
            )
        };
        let db = self.layout.database(StoreKind::Main)?;
        let worktree = worktree_id_for(&self.root)?;
        let since = Instant::now();
        let (mut asked, mut looked) = (None::<Instant>, false);
        loop {
            let remaining = self.end.saturating_duration_since(Instant::now());
            let options = ReadOptions {
                retry: remaining.min(squeal_store::READ_RETRY),
                busy_timeout: remaining.min(squeal_store::BUSY_TIMEOUT),
            };
            let (row, owner) = read_with(&db, StoreKind::Main, options, |s| {
                squeal_states::reads::checkpoint_by_id(s, id)
            })
            .map_err(io::Error::other)?
            .ok_or(io::ErrorKind::NotFound)?;
            // One that was open before this request has the revision of its own until
            // it is complete.
            if owner != worktree
                || row.completed_at.is_some() && row.revision < revision
                || row.lane.as_deref() != fast.then_some("fast")
            {
                return Err(io::Error::other("checkpoint provenance changed"));
            }
            // The store alone says when the run ends. Whether the daemon still answers and
            // holds nothing is asked once a second, and again at the end (032-638).
            if row.end.is_none() && asked.is_some_and(|at| at.elapsed() < PATIENT) {
                // Who holds it up is asked once, while the daemon can still answer.
                if remaining < PATIENT && !looked {
                    (*folder, looked) = (self.only_folder().ok().flatten(), true);
                }
                self.rest(since).map_err(late)?;
                continue;
            }
            let obs = self.snapshot(false, false)?;
            asked = Some(Instant::now());
            if obs["observation"]["held"].as_bool() == Some(true) {
                return Err(io::Error::other("validation is on hold"));
            }
            match row.end.as_deref() {
                Some("completed") if row.completed_at.is_some() => return Ok(None),
                // 003-52: the runners that listed are done. The verdict names the other.
                Some(_) if obs["observation"]["failedRunners"].as_i64().is_some() => {
                    return Ok(None);
                }
                // 032-585: a file that rests got no run, and all others are done.
                Some(_) if rests || self.resting()? => return Ok(None),
                Some(end) => {
                    let mut why = format!("checkpoint ended {end}");
                    if let Ok(now) = self.revision()
                        && now != revision
                    {
                        why += &format!(
                            "; revision {now} was recorded after the request's revision {revision}"
                        );
                    }
                    return Ok(Some(why));
                }
                None if self.gives_up(since)
                    && let Some(folder) = self.only_folder()? =>
                {
                    return Err(io::Error::other(selection::gives_up(&folder)));
                }
                None => self.rest(since).map_err(late)?,
            }
        }
    }
}
