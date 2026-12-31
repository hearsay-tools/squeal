//! A retry is durable intent at one (project, path, key), never a deletion
//! of the failure it challenges. A daemon can pick it up after this CLI exits.
mod evidence;
pub(crate) use evidence::unlisted;
mod records;
use crate::{Io, run::live::Live};
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior};
use squeal_daemon::socket::Explicit;
use squeal_store::{
    layout,
    repos::{TestFileRef, wait_consumer},
};
use std::{
    os::unix::fs::MetadataExt,
    path::Path,
    time::{Duration, Instant},
};

const USAGE: &str = "usage: squeal retry <test file>... [--reason load|environment]\n       squeal retry --cancel <test file>...";
#[derive(Default)]
struct Options<'a> {
    cancel: bool,
    reason: Option<&'a str>,
    paths: Vec<&'a str>,
}
fn parse(args: &[String]) -> Result<Options<'_>, String> {
    let mut options = Options::default();
    let mut args = args.iter().map(String::as_str);
    while let Some(arg) = args.next() {
        match arg {
            "--cancel" => options.cancel = true,
            "--reason" => options.reason = Some(args.next().unwrap_or("")),
            _ if arg.starts_with("--reason=") => options.reason = arg.strip_prefix("--reason="),
            _ if arg.starts_with("--") => return Err(format!("unknown option \"{arg}\"")),
            _ => options.paths.push(arg),
        }
    }
    if options.paths.is_empty() {
        return Err("names no test file".into());
    }
    if let Some(reason) = options.reason {
        if options.cancel {
            return Err("--cancel takes no --reason".into());
        }
        if !matches!(reason, "load" | "environment") {
            return Err(format!(
                "--reason must be load or environment, not \"{reason}\""
            ));
        }
    }
    Ok(options)
}

// A v1 TS store need not have the additional lock files of a live Rust
// layout. Validate the existing file and its sidecars without creating them.
fn open(root: &Path) -> Option<Connection> {
    let common = layout::resolve_common_dir(root).ok()??;
    let safe = |m: &std::fs::Metadata| m.uid() == squeal_presence::host::uid() && m.mode() & 2 == 0;
    // A worktree pointer alone must not grant write access to another clone.
    let dot = root.join(".git");
    let m = dot.symlink_metadata().ok()?;
    if !safe(&m) {
        return None;
    }
    if m.is_file() {
        let git = layout::git_dir_of(root).ok()??;
        let back = git.join("gitdir");
        if git.parent()? != common.join("worktrees")
            || git.canonicalize().ok()? != git
            || !back.symlink_metadata().ok()?.is_file()
            || Path::new(std::fs::read_to_string(back).ok()?.trim_end()) != dot
        {
            return None;
        }
    } else if !m.is_dir() || common != dot {
        return None;
    }
    let dir = common.join("squeal");
    let m = dir.symlink_metadata().ok()?;
    if !m.is_dir() || !safe(&m) {
        return None;
    }
    for suffix in ["", "-wal", "-shm", "-journal"] {
        match dir.join(format!("store.sqlite{suffix}")).symlink_metadata() {
            Ok(m) if m.is_file() && m.nlink() == 1 && safe(&m) => (),
            Err(e) if !suffix.is_empty() && e.kind() == std::io::ErrorKind::NotFound => (),
            _ => return None,
        }
    }
    let db = Connection::open_with_flags(
        dir.join("store.sqlite"),
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )
    .ok()?;
    db.pragma_update(None, "trusted_schema", false).ok()?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0)).ok()?;
    squeal_store::withdrawn::hide(&db, false).ok()?;
    (version == 1).then_some(db)
}

pub(crate) fn command(args: &[String], io: &mut Io<'_>) -> u8 {
    let options = match parse(args) {
        Ok(o) => o,
        Err(e) => {
            let _ = writeln!(io.stderr, "squeal retry: {e}\n{USAGE}");
            return 2;
        }
    };
    let Some(root) = crate::run::root(io) else {
        return 1;
    };
    let Some(mut db) = open(&root) else {
        let _ = writeln!(
            io.stderr,
            "squeal retry: no Squeal store for {}; start a daemon with squeal start",
            root.display()
        );
        return 1;
    };
    let session = wait_consumer(io.env)
        .session
        .or_else(|| (io.env)("PI_SESSION_ID"))
        .unwrap_or_default();
    let Ok(id) = layout::worktree_id_for(&root) else {
        return 1;
    };
    // Take the lane snapshot before the writer transaction. The new retry
    // itself may open a manual group; do not describe that as a prior start.
    let lanes = options.reason.and_then(|_| evidence::Lanes::read(&root));
    let start = Instant::now();
    let deadline = start + Duration::from_secs(10);
    let mut code = 0;
    let mut accepted = false;
    for given in &options.paths {
        let rel = crate::code::relative(&root, &io.cwd, given);
        let (status, line) = if rel == ".." || rel.starts_with("../") {
            (
                1,
                format!(
                    "Not retried: {given} is not a test file Squeal has keyed in this worktree."
                ),
            )
        } else {
            let request = Request {
                root: &root,
                id: &id,
                session: &session,
                path: &rel,
                given,
                options: &options,
                lanes: lanes.as_ref(),
            };
            let before = Instant::now();
            let result = db
                .busy_timeout(deadline.saturating_duration_since(before))
                .and_then(|_| request.apply(&mut db));
            match result {
                Ok(answer) => answer,
                Err(e) if e.sqlite_error_code() == Some(rusqlite::ErrorCode::DatabaseBusy) => {
                    let not = if options.cancel {
                        "Not withdrawn"
                    } else {
                        "Not retried"
                    };
                    (
                        1,
                        format!(
                            "{not}: {rel}: store busy, waited {} ms: another process holds the store's lock; run the command again for this file once it is released.",
                            before.elapsed().as_millis()
                        ),
                    )
                }
                Err(e) => (1, format!("Not retried: {rel}: {e}")),
            }
        };
        let _ = writeln!(io.stdout, "{line}");
        accepted |= status == 0;
        if status == 1 || code == 0 {
            code = status;
        }
    }
    drop(db);
    if accepted
        && Live::connect(&root, Instant::now() + Duration::from_secs(2), false)
            .and_then(|live| live.explicit(Explicit::Retries))
            .is_err()
    {
        let _ = writeln!(
            io.stdout,
            "No daemon took the request now; it waits in the store for the next daemon at this file's inputs (squeal start starts one)."
        );
    }
    code
}
struct Request<'a> {
    root: &'a Path,
    id: &'a str,
    session: &'a str,
    path: &'a str,
    given: &'a str,
    options: &'a Options<'a>,
    lanes: Option<&'a evidence::Lanes>,
}
type Answer = (u8, String);
impl Request<'_> {
    fn apply(&self, db: &mut Connection) -> rusqlite::Result<Answer> {
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let path = self.path;
        let row: Option<(String, Option<String>, bool)> = tx
            .query_row(
                "SELECT project,key,pending IS NOT NULL FROM test_file_keys
             WHERE worktree_id=? AND path=? ORDER BY project LIMIT 1",
                (self.id, path),
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let Some((project, Some(key), queued)) = row else {
            return self.not_keyed(&tx);
        };
        let file = TestFileRef::new(project, path);
        let mut failure = false;
        let mut current = false;
        let mut pending = queued;
        let mut stale = false;
        let mut unknown = false;
        if !self.options.cancel {
            let mut query = tx.prepare(
                "SELECT s.outcome,s.validity FROM known_states s JOIN checks c ON c.id=s.check_id
                 WHERE s.worktree_id=? AND c.project=? AND c.test_path=? AND c.kind!='setup'",
            )?;
            let mut rows = query.query((self.id, &file.project, path))?;
            while let Some(row) = rows.next()? {
                match row.get::<_, String>(1)?.as_str() {
                    "current" => {
                        current = true;
                        failure |= row.get::<_, String>(0)? == "fail";
                    }
                    "pending" => pending = true,
                    "stale" => stale = true,
                    _ => unknown = true,
                }
            }
            if failure && self.options.reason.is_none() {
                return Ok((
                    1,
                    format!(
                        "Not retried: {path} has a known failure at its inputs; a retry of it needs --reason load or --reason environment, the cause outside the code."
                    ),
                ));
            }
            if !failure && pending {
                return Ok((
                    0,
                    format!(
                        "{path} has a run queued or running at its inputs already, so nothing more is queued. {}",
                        self.wait()
                    ),
                ));
            }
            if !failure && current && !stale && !unknown {
                return Ok((
                    1,
                    format!("Not retried: {path} has no known failure in this worktree."),
                ));
            }
        }
        let answer = self.record(&tx, &file, &key, failure, stale && !unknown)?;
        tx.commit()?;
        Ok(answer)
    }
    fn wait_command(&self) -> String {
        format!(
            "squeal status --wait 60000 {}",
            squeal_text::words::shell_word(&self.given.into())
        )
    }
    fn wait(&self) -> String {
        format!(
            "{} waits for its result and moves it ahead in the queue.",
            self.wait_command()
        )
    }
}
