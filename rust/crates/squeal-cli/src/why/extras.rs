//! Additional evidence is optional. Do not claim a session's changes without a trusted closure.
use super::*;
use std::collections::{HashMap, HashSet};

pub(super) fn imports(out: &mut Object, s: &Snapshot<'_>) -> Read<()> {
    if !s.has_table("imports")? || !s.has_table("import_files")? {
        return Ok(());
    }
    let mut sources = Object::new();
    for row in s.select(
        "imports",
        &["id", "header"],
        "ORDER BY imported_at DESC,id",
        [],
    )? {
        let Ok(h) = squeal_json::parse(str_of(&field(&row, "header"))) else {
            continue;
        };
        if h["squealVersion"].as_js_str().is_none()
            || number(&h["keyFormat"]).is_none()
            || number(&h["createdAt"]).is_none()
            || h["dirty"].as_bool().is_none()
            || !matches!(h.get("commit"), Some(Value::Null | Value::String(_)))
        {
            continue;
        }
        let src = &h["source"];
        let at = h["commit"]
            .as_str()
            .map(|sha| sha.chars().take(8).collect::<String>())
            .unwrap_or_else(|| "an unborn commit".into());
        let label = match src["kind"].as_str() {
            Some("local") => format!("local export at {at}"),
            Some("github") => format!(
                "CI run {} on {} at {at}",
                match &src["runId"] {
                    Value::Null => "?".into(),
                    Value::String(run) => run.to_string(),
                    run => squeal_json::to_string(run),
                },
                src["repository"]
                    .as_str()
                    .unwrap_or("an unnamed repository")
            ),
            _ => continue,
        };
        sources.insert(str_of(&field(&row, "id")), label);
    }
    if !sources.is_empty() {
        out.insert("importSources", sources)
    }
    Ok(())
}
impl Context<'_, '_> {
    pub(super) fn details(&self, out: &mut Object, c: &CheckId) -> Read<()> {
        let file = c.test_file();
        if let Some(run) = array(&self.focused)
            .iter()
            .rev()
            .find(|r| repos::TestFileRef::from_json(&r["testFile"]).as_ref() == Some(&file))
            && let Some(i) = array(&run["checks"])
                .iter()
                .position(|v| check(&v["check"]) == *c)
        {
            let key = self.key(c);
            let moved = key != run["key"].as_str();
            let applies = !moved
                && key.is_some()
                && self
                    .s
                    .select("results", &["key"], "WHERE key=? LIMIT 1", [key])?
                    .is_empty();
            let status = focused(run, applies);
            let selected = status["checks"][i].clone();
            out.insert(
                "focused",
                object! {"run" => status,"result" => selected,"keyMoved" => moved},
            );
        }
        let policy = squeal_status::Policies::default().of(self.root);
        let runtime = squeal_sections::runtime::runtime_files(
            self.s,
            self.id,
            &self.keys,
            &policy.runtime(),
        )?;
        if let Some(Value::Object(v)) = runtime.get("runtimeFiles") {
            let mut status = v.clone();
            let readers = v
                .get("readers")
                .map(array)
                .unwrap_or_default()
                .iter()
                .filter(|v| repos::TestFileRef::from_json(&v["testFile"]).as_ref() == Some(&file))
                .cloned()
                .collect::<Vec<_>>();
            status.insert("readers", readers);
            out.insert("runtimeFiles", status)
        }
        self.rank(out, |f| f == &file)
    }
    pub(super) fn changes(
        &self,
        out: &mut Object,
        c: &CheckId,
        state: &Value,
        revision: Option<i64>,
    ) -> Read<()> {
        let Some(current) = revision else {
            return Ok(());
        };
        if let Some(from) = state["observedAt"].as_i64()
            && from < current
        {
            let mut paths = Vec::new();
            let mut revisions: HashMap<String, Vec<i64>> = HashMap::new();
            for (n, _, changes) in self.range(from as f64, current)? {
                for item in array(&changes) {
                    let path = str_of(&item["path"]);
                    let numbers = revisions.entry(path.to_owned()).or_insert_with(|| {
                        paths.push(path.to_owned());
                        vec![]
                    });
                    if numbers.last() != Some(&n) {
                        numbers.push(n)
                    }
                }
            }
            if !paths.is_empty() {
                let total = paths.len();
                let paths = paths
                    .iter()
                    .take(20)
                    .map(|p| {
                        let v = &revisions[p];
                        object! {
                            "path"  =>  p,
                            "revisions"  =>  &v[..20.min(v.len())],
                            "revisionCount"  =>  v.len() as i64
                        }
                    })
                    .collect::<Vec<_>>();
                out.insert(
                    "changedSince",
                    object! {"revision" => from,"paths" => paths,"total" => total as i64},
                )
            }
        }
        if state["outcome"] == "fail"
            && let Some(session) = &self.shell.session
            && let Some(paths) = self.closure(c, current, session)?
        {
            out.insert("changesInClosure", paths)
        }
        Ok(())
    }
    fn range(&self, from: f64, to: i64) -> Read<Vec<(i64, bool, Value)>> {
        self.s
            .select(
                "revisions",
                &["number", "trigger", "changes"],
                "WHERE worktree_id=? AND number>? AND number<=? ORDER BY number",
                (self.id, from, to),
            )?
            .iter()
            .map(|r| {
                Ok((
                    field(r, "number").as_i64().unwrap_or_default(),
                    field(r, "trigger") == "start",
                    self.s.json("changes", str_of(&field(r, "changes")))?,
                ))
            })
            .collect()
    }
    fn closure(&self, c: &CheckId, current: i64, session: &str) -> Read<Option<Vec<Value>>> {
        let Some(consumer) = repos::consumers(self.s, self.id)?
            .into_iter()
            .map(|r| r.consumer)
            .filter(|v| {
                v.session_id == session
                    && self.shell.agent.as_ref().is_none_or(|a| *a == v.agent_id)
            })
            .min_by_key(|v| v.agent_id != "main")
        else {
            return Ok(None);
        };
        let Some(reg) = repos::registration(self.s, &consumer)? else {
            return Ok(None);
        };
        let filter = "WHERE project=?1 AND path=?2 AND (updated_by=?3 OR EXISTS
            (SELECT 1 FROM main.test_file_keys k WHERE k.worktree_id=test_files.updated_by
            AND k.project=?1 AND k.path=?2 AND k.key=?4))";
        let rows = self.s.select(
            "test_files",
            &["closure_paths"],
            filter,
            (&c.project, &c.test_path, self.id, self.key(c)),
        )?;
        let Some(row) = rows.first() else {
            return Ok(None);
        };
        let paths = self
            .s
            .json("closure_paths", str_of(&field(row, "closure_paths")))?;
        let mut changed = HashSet::new();
        for (n, start, changes) in self.range((reg.since - 1.).max(0.), current)? {
            let n = n as f64;
            if reg.gaps.iter().any(|&(a, b)| a < n && n <= b)
                || n == reg.since && (!start || reg.scanned.is_some())
            {
                continue;
            }
            for item in array(&changes) {
                if start {
                    if array(&paths).contains(&item["path"]) {
                        return Ok(None);
                    }
                } else {
                    changed.insert(str_of(&item["path"]).to_owned());
                }
            }
        }
        let touched: Vec<_> = array(&paths)
            .iter()
            .filter(|p| changed.contains(str_of(p)))
            .cloned()
            .collect();
        if touched.is_empty()
            && (reg.scanned.is_none()
                || repos::worktree(self.s, self.id)?
                    .and_then(|w| w.daemon)
                    .map(|d| d.started_at as f64)
                    != reg.scanned)
        {
            return Ok(None);
        }
        Ok(Some(touched))
    }
}
fn copy(o: &mut Object, v: &Value, keys: &[&str]) {
    for &k in keys {
        if let Some(value) = v.get(k) {
            o.insert(k, value.clone())
        }
    }
}
fn focused(run: &Value, applies: bool) -> Value {
    let mut out = Object::new();
    copy(
        &mut out,
        run,
        &[
            "testFile",
            "key",
            "revision",
            "texts",
            "runId",
            "logDir",
            "startedAt",
            "endedAt",
        ],
    );
    out.insert(
        "durationMs",
        number(&run["endedAt"])
            .zip(number(&run["startedAt"]))
            .map(|(end, start)| (end - start).max(0.)),
    );
    copy(&mut out, run, &["end", "reason", "collected", "matched"]);
    let checks = array(&run["checks"])
        .iter()
        .map(|v| {
            let mut o = Object::new();
            o.insert("check", v["check"].clone());
            o.insert("name", name(&check(&v["check"])));
            copy(&mut o, v, &["outcome", "durationMs", "summary", "location"]);
            Value::Object(o)
        })
        .collect::<Vec<_>>();
    out.insert("checks", checks);
    copy(&mut out, run, &["more"]);
    let counts = &run["outcomes"];
    let fields = ["pass", "fail", "skip"];
    if fields
        .iter()
        .all(|&k| counts[k].as_i64().is_some_and(|n| n >= 0))
    {
        let mut o = Object::new();
        copy(&mut o, counts, &fields);
        out.insert("outcomes", o)
    }
    out.insert("applies", applies);
    out.into()
}
