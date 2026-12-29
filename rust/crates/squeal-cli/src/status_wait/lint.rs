//! 017 D8, 032-1129. Read only the named paths' checks, never their readers'.
use super::*;
use squeal_json::JsString;
use squeal_lint::{
    store::LintTx,
    surface::{named_lint_snapshot, named_lint_waits},
};
use squeal_store::read_only::{ReadOnlyRefusal, open_read_only};
use squeal_text::{words::plural, work::next_step_text::from_base};

pub(super) struct Report {
    pub value: Value,
    base: Option<JsString>,
    retry: bool,
}

fn snapshot(store: &Store, revision: i64, busy: u32) -> Result<Option<Value>, String> {
    let path = &store.paths.lint;
    if matches!(path.try_exists(), Ok(false)) {
        return Err("no daemon has made the lint store yet".into());
    }
    let db = open_read_only(path, busy).map_err(|why| match why {
        ReadOnlyRefusal::Unreadable(e) => e,
        ReadOnlyRefusal::Schema(_) => "no daemon has made the lint store yet".into(),
        ReadOnlyRefusal::WalWithoutShm => {
            "the lint store has a WAL without its shared memory file".into()
        }
    })?;
    let tx = db
        .connection()
        .unchecked_transaction()
        .map_err(|e| e.to_string())?;
    let version: i64 = tx
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|e| e.to_string())?;
    if version > 1 {
        return Err(format!(
            "a newer Squeal made it (schema {version}; this one reads 1)"
        ));
    }
    let mut files = std::collections::HashSet::new();
    let mut dirs = vec![];
    for (p, dir) in &store.names {
        if *dir {
            dirs.push(if p == "." {
                String::new()
            } else {
                format!("{p}/")
            });
        } else if Path::new(p)
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
        {
            files.insert(p.clone());
        }
    }
    let named = |p: &str| files.contains(p) || dirs.iter().any(|d| p.starts_with(d));
    let snap = named_lint_snapshot(
        &LintTx::new(&tx),
        &store.id,
        crate::status::wall_ms() as i64,
        revision,
        &files.iter().cloned().collect::<Vec<_>>(),
        named,
    )
    .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    if db.changed() {
        return Err("the lint store changed while reading it".into());
    }
    Ok(snap.finish(|p, blob| {
        crate::code::disk_blob(&store.root, p, blob, true)
            .ok()
            .flatten()
            .is_some_and(|(actual, _)| actual == blob)
    }))
}

pub(super) fn read(store: &Store, cwd: &Path, revision: i64, end: Instant) -> Option<Report> {
    let policy = Value::Object(squeal_policy::load_bounded_policy(&store.root).ok()?.policy);
    if !yes(&policy["lint"]["enabled"]) {
        return None;
    }
    let busy = end
        .saturating_duration_since(Instant::now())
        .as_millis()
        .min(1000) as u32;
    let (value, retry) = match snapshot(store, revision, busy) {
        Ok(lint) => (lint?, false),
        Err(e) => {
            let retry = e.contains("database is locked") || e.contains("database is busy");
            let reason = if retry {
                format!("lint store busy: {e}")
            } else if e.contains("not a database") || e.contains("malformed") {
                format!("the file is damaged (Error: {e})")
            } else {
                e
            };
            (
                object! {"done"=>0i64,"pending"=>0i64,"failing"=>0i64,"unknown"=>0i64,"files"=>Vec::<Value>::new(),"unavailable"=>reason},
                retry,
            )
        }
    };
    let base = cwd
        .strip_prefix(&store.root)
        .ok()
        .and_then(Path::to_str)
        .map(JsString::from);
    Some(Report { value, base, retry })
}
impl Report {
    pub fn waits(&self) -> bool {
        self.retry || named_lint_waits(Some(&self.value)) > 0
    }
    pub fn lines(&self, cmd: &str, lines: &mut Vec<String>) {
        let v = &self.value;
        let label = "Lint of the named files:";
        if let Some(reason) = v["unavailable"].as_str() {
            lines.push(format!("{label} unavailable: {reason}."));
            return;
        }
        let files = list(&v["files"]);
        let mut line = format!(
            "{label} {}, {} linted",
            plural(files.len() as f64, "check"),
            n(&v["done"])
        );
        for (field, word) in [
            ("failing", "with findings"),
            ("pending", "pending"),
            ("unknown", "unknown"),
        ] {
            let count = n(&v[field]);
            if count > 0 {
                line += &format!(", {count} {word}");
            }
        }
        if n(&v["failing"]) > 0 {
            line += &format!("; {cmd} lint lists the findings");
        }
        lines.push(line + ".");
        let mut open = files.iter().filter(|f| f["outcome"] != "pass");
        for f in open.by_ref().take(10) {
            let path = from_base(self.base.as_ref(), &s(&f["path"]).into());
            let what = if f["outcome"] == "fail" {
                f["findings"].as_i64().map_or_else(
                    || "fails".to_owned(),
                    |count| plural(count as f64, "finding"),
                )
            } else {
                format!(
                    "{}: {}",
                    s(&f["outcome"]),
                    f["reason"].as_str().unwrap_or("no reason recorded")
                )
            };
            lines.push(format!(
                "  {} ({}): {what}",
                path.to_string_lossy(),
                s(&f["tool"])
            ));
        }
        let more = open.count();
        if more > 0 {
            lines.push(format!(
                "  and {} with no clean verdict",
                plural(more as f64, "more check")
            ));
        }
    }
}
