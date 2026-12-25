use super::*;
use squeal_daemon::{scratch::Scratch, socket::Explicit};
use squeal_store::{StoreKind, layout::worktree_id_for};
use std::collections::HashSet;

pub(super) struct Lint {
    pub enabled: bool,
    pub tools: Vec<String>,
}
#[derive(Default)]
struct Counts {
    pending: usize,
    unknown: usize,
    failing: HashSet<String>,
    files: HashSet<String>,
}
impl Plan {
    pub fn lint_note(&self) -> String {
        format!(
            "Group {} lints the changed paths' lint checks only; a check current at its key keeps its result.",
            self.args.name
        )
    }
}
impl Lint {
    pub fn new(policy: &Value, index: Option<usize>) -> Self {
        let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
        let groups = list(&policy["checks"]);
        let tools = list(&policy["lint"]["tools"])
            .into_iter()
            .filter(|t| {
                groups
                    .iter()
                    .position(|g| g["lint"].as_bool() == Some(true) || list(&g["lint"]).contains(t))
                    == index
            })
            .filter_map(|s| s.as_str().map(str::to_owned))
            .collect();
        Self {
            enabled: policy["lint"]["enabled"].as_bool() == Some(true),
            tools,
        }
    }
    fn counts(&self, p: &Plan, live: &Live) -> io::Result<Counts> {
        let path = Scratch::open_live(&p.root)?.database(StoreKind::Lint)?;
        let db =
            rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
                .map_err(io::Error::other)?;
        db.busy_timeout(
            live.end
                .saturating_duration_since(Instant::now())
                .min(Duration::from_secs(2)),
        )
        .map_err(io::Error::other)?;
        let id = worktree_id_for(&p.root)?;
        let mut q = db
            .prepare(
                "SELECT c.path,c.tool,s.outcome,s.stale FROM states s
             JOIN checks c ON c.id=s.check_id WHERE s.worktree_id=?",
            )
            .map_err(io::Error::other)?;
        let mut counts = Counts::default();
        let rows = q
            .query_map([id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, bool>(3)?,
                ))
            })
            .map_err(io::Error::other)?;
        for row in rows {
            let (path, tool, outcome, stale) = row.map_err(io::Error::other)?;
            if !self.tools.contains(&tool)
                || (!p.args.paths.is_empty() && !p.args.paths.contains(&path))
            {
                continue;
            }
            counts.files.insert(path.clone());
            if stale || outcome == "pending" {
                counts.pending += 1;
            } else if outcome == "fail" {
                counts.failing.insert(path);
            } else if outcome != "pass" {
                counts.unknown += 1;
            }
        }
        Ok(counts)
    }
    pub fn run(&self, p: &Plan, io: &mut Io<'_>, live: &Live, first: &Value) -> io::Result<u8> {
        let name = &p.args.name;
        let revision = first["observation"]["revision"]
            .as_i64()
            .ok_or(io::ErrorKind::InvalidData)?;
        // A cold registration can list tests before lint publishes its
        // cursor. Count the requested checks only after that initial pass.
        let mut observation = first["observation"].clone();
        while self.enabled && observation["lint"]["revision"] != revision {
            if observation["lint"]["problem"].as_bool() == Some(true)
                || observation["held"].as_bool() == Some(true)
            {
                break;
            }
            live.pause()?;
            observation = live.snapshot(false, false)?["observation"].clone();
            if observation["revision"] != revision {
                return Err(io::Error::other(
                    "the revision changed during lint selection",
                ));
            }
        }
        let queued = self.counts(p, live)?.pending;
        live.explicit(Explicit::Lint {
            group: name.clone(),
            paths: p.args.paths.clone(),
        })?;
        let line = if queued == 0 {
            format!(
                "No lint checks of group {name} to lint at revision {revision}: none is pending."
            )
        } else {
            format!(
                "Group {name} requested at revision {revision}: {} queued; they lint now.",
                plural(queued, "lint check")
            )
        };
        let mut code = 0;
        let verdict = if p.args.wait.is_none() {
            None
        } else {
            let (why, result) = self.wait(p, live, revision)?;
            code = result;
            Some(format!(
                "Group {name} {}{why}",
                if code == 3 { "has no verdict: " } else { "" }
            ))
        };
        if p.args.json {
            let verdict = verdict.map(|line| object! {"line"=>line,"code"=>i64::from(code)});
            p.json(
                io,
                object! {
                    "revision"=>revision, "queued"=>queued as i64, "line"=>line,
                    "verdict"=>verdict, "code"=>i64::from(code), "note"=>p.lint_note()
                },
            );
        } else {
            if p.args.base.is_some() {
                writeln!(
                    io.stdout,
                    "{}; group {name} lints the lint checks of these paths.",
                    p.head()
                )?;
            }
            if let Some(v) = verdict {
                writeln!(io.stdout, "{v}")?;
            }
            writeln!(io.stdout, "{line}")?;
        }
        Ok(code)
    }
    fn wait(&self, p: &Plan, live: &Live, rev: i64) -> io::Result<(String, u8)> {
        if !self.enabled {
            return Ok((
                "lint is off: lint.enabled is false in squeal.config.json".into(),
                3,
            ));
        }
        let since = Instant::now();
        loop {
            live.rest(since)?;
            let state = live.snapshot(false, false)?;
            let obs = &state["observation"];
            let lint = &obs["lint"];
            if obs["revision"] != rev {
                return Ok(("the revision changed after the request".into(), 3));
            }
            if lint["problem"].as_bool() == Some(true) {
                return Ok((
                    "the lint store cannot be read or the provider failed".into(),
                    3,
                ));
            }
            if lint["revision"] != rev {
                continue;
            }
            let counts = self.counts(p, live)?;
            if counts.pending != 0 {
                continue;
            }
            if counts.files.is_empty() {
                return Ok(("the group has no lint checks".into(), 3));
            }
            if counts.unknown > 0 {
                return Ok((
                    format!(
                        "{} could not be linted",
                        plural(counts.unknown, "lint check")
                    ),
                    3,
                ));
            }
            let files = plural(counts.files.len(), "file");
            if counts.failing.is_empty() {
                return Ok((format!("completed: no lint findings in {files}"), 0));
            }
            return Ok((
                format!(
                    "completed: lint findings in {} of {files}; `squeal lint` lists them",
                    counts.failing.len()
                ),
                1,
            ));
        }
    }
}
