//! Prefer a known exact identity. Only fuzzy-match checks this worktree can name.
use super::*;
use squeal_states::model::Kind;
use squeal_text::check::{CheckId as Name, parse_check};
use std::collections::HashSet;

fn parse(query: &str) -> Option<CheckId> {
    let (kind, p, t, n) = match parse_check(&query.into())? {
        Name::Test {
            project,
            test_path,
            full_name,
        } => (Kind::Test, project, test_path, Some(full_name.to_string())),
        Name::File { project, test_path } => (Kind::File, project, test_path, None),
        Name::Setup { project, test_path } => (Kind::Setup, project, test_path, None),
    };
    Some(CheckId {
        kind,
        project: p.to_string(),
        test_path: t.to_string(),
        full_name: n,
    })
}

pub(super) fn check_id(s: &Snapshot<'_>, c: &CheckId) -> Read<Option<i64>> {
    Ok(s.select(
        "checks",
        &["id"],
        "WHERE project=? AND test_path=? AND kind=? AND full_name=?",
        (
            &c.project,
            &c.test_path,
            c.kind.as_str(),
            c.full_name.as_deref().unwrap_or_default(),
        ),
    )?
    .first()
    .and_then(|r| field(r, "id").as_i64()))
}

impl Context<'_, '_> {
    fn known(&self, c: &CheckId) -> Read<bool> {
        if let Some(n) = check_id(self.s, c)? {
            let sql =
                "SELECT EXISTS(SELECT 1 FROM known_states WHERE worktree_id=?1 AND check_id=?2)
                OR EXISTS(SELECT 1 FROM transitions WHERE worktree_id=?1 AND check_id=?2)
                OR EXISTS(SELECT 1 FROM results WHERE check_id=?2)";
            if self
                .s
                .connection()
                .query_row(sql, (self.id, n), |r| r.get::<_, bool>(0))
                .map_err(|e| self.s.error(e))?
            {
                return Ok(true);
            }
        }
        Ok(self.extra().any(|e| e == *c))
    }
    fn extra(&self) -> impl Iterator<Item = CheckId> + '_ {
        array(&self.focused)
            .iter()
            .flat_map(|run| array(&run["checks"]))
            .chain(&self.kept)
            .map(|e| check(&e["check"]))
    }
    fn candidates(&self) -> Read<Vec<CheckId>> {
        let s = self.s;
        let cols = &["project", "test_path", "kind", "full_name"];
        let decode = |r: &squeal_store::Row| {
            let kind = Kind::of(str_of(&field(r, "kind"))).unwrap_or(Kind::File);
            CheckId {
                kind,
                project: str_of(&field(r, "project")).into(),
                test_path: str_of(&field(r, "test_path")).into(),
                full_name: (kind == Kind::Test).then(|| str_of(&field(r, "full_name")).into()),
            }
        };
        let mut out: Vec<_> = s
            .select(
                "checks",
                cols,
                "WHERE id IN (SELECT check_id FROM known_states WHERE worktree_id=?)
            ORDER BY project,test_path,kind,full_name",
                [self.id],
            )?
            .iter()
            .map(decode)
            .collect();
        let held = s.select(
            "checks",
            cols,
            "WHERE id IN (SELECT r.check_id FROM test_file_keys k JOIN results r ON r.key=k.key
            WHERE k.worktree_id=?1 AND r.worktree_id!=?1 AND r.outcome='fail')
            ORDER BY project,test_path,kind,full_name",
            [self.id],
        )?;
        for c in held.iter().map(decode) {
            if self.key(&c) != self.confirmed[c.identity().as_str()].as_str() {
                out.push(c)
            }
        }
        out.extend(self.extra());
        Ok(out)
    }
    pub(super) fn resolve(&self, query: &str) -> Read<Report> {
        if let Some(c) = parse(query)
            && self.known(&c)?
        {
            return self.report(&c);
        }
        let query = squeal_keys::js::js_trim(query);
        let stem = query.strip_suffix("...");
        let mut seen = HashSet::new();
        let mut matches = vec![];
        let mut ending = vec![];
        for c in self.candidates()? {
            if !seen.insert(c.clone()) {
                continue;
            }
            let n = name(&c);
            if n.contains(query) || stem.is_some_and(|p| n.starts_with(p)) {
                if n.strip_suffix(query)
                    .is_some_and(|p| p.ends_with(" > ") || p.ends_with('/'))
                {
                    ending.push(c.clone())
                }
                matches.push(c);
            }
        }
        if let [c] = ending.as_slice() {
            return self.report(c);
        }
        if let [c] = matches.as_slice() {
            return self.report(c);
        }
        matches.truncate(20);
        let mut durations = vec![];
        for c in &matches {
            let rows = self.s.select(
                "results",
                &["outcome", "duration_ms"],
                "WHERE check_id=?",
                [check_id(self.s, c)?],
            )?;
            durations.push(stats(
                rows.iter()
                    .map(|r| (field(r, "outcome"), field(r, "duration_ms"))),
            ))
        }
        let sql =
            "SELECT COUNT(*) FROM test_file_keys k WHERE k.worktree_id=? AND k.pending IS NOT NULL
            AND k.key IS NOT NULL AND NOT EXISTS(SELECT 1 FROM results r WHERE r.key=k.key)";
        let queued: i64 = self
            .s
            .connection()
            .query_row(sql, [self.id], |r| r.get(0))
            .map_err(|e| self.s.error(e))?;
        let mut out = Object::new();
        out.insert("schemaVersion", 1i64);
        out.insert("available", true);
        out.insert("found", false);
        out.insert("query", query);
        out.insert(
            "candidates",
            matches.iter().map(CheckId::json).collect::<Vec<_>>(),
        );
        out.insert("candidateDurations", durations);
        out.insert("queuedWithoutResult", queued);
        self.rank(&mut out, |f| {
            f.path == query || f.path.ends_with(&format!("/{query}"))
        })?;
        Ok((out, None))
    }
    pub(super) fn rank(
        &self,
        out: &mut Object,
        select: impl Fn(&repos::TestFileRef) -> bool,
    ) -> Read<()> {
        let ranked = meta(self.s, &format!("slow-evidence:{}", self.id))?;
        for k in &self.keys {
            if select(&k.test_file) {
                let item = &ranked[k.id().as_str()];
                if k.key.is_some()
                    && item["key"].as_str() == k.key.as_deref()
                    && item["tokens"].as_array().is_some()
                {
                    out.insert(
                        "rankedBy",
                        object! {"testFile" => &k.test_file.path,"tokens" => item["tokens"].clone()},
                    );
                    break;
                }
            }
        }
        Ok(())
    }
}

pub(super) fn stats(rows: impl Iterator<Item = (Value, Value)>) -> Value {
    let (mut times, mut fail, mut skip) = (vec![], 0i64, 0i64);
    for (outcome, ms) in rows {
        if outcome == "skip" {
            skip += 1;
            continue;
        }
        if outcome == "fail" {
            fail += 1
        }
        times.push(number(&ms).unwrap_or_default());
    }
    times.sort_by(f64::total_cmp);
    let n = times.len();
    if n == 0 {
        return Value::Null;
    }
    object! {
        "results" => n as i64,
        "pass" => n as i64-fail,
        "fail" => fail,
        "skip" => skip,
        "minMs" => times[0],
        "medianMs" => times[(n-1)/2],
        "p95Ms" => times[(95*n-1)/100],
        "maxMs" => times[n-1]
    }
}
