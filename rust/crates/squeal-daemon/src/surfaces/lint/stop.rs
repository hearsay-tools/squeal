use super::{Budget, Connection, Lint, LintCheck, Read, Result, list, plural};

pub(in crate::surfaces) fn open(
    db: &Connection,
    wt: &str,
    budget: &mut Budget,
    mut visit: impl FnMut(&str, &str) -> Result<()>,
) -> Result<()> {
    let mut q = db.prepare(
        "SELECT c.path,c.tool,s.outcome,s.stale,s.check_id,s.judged_key,s.judged_revision FROM states s LEFT JOIN checks c ON c.id=s.check_id
        WHERE s.worktree_id=? AND (s.stale=1 OR s.outcome='pending') ORDER BY c.path,c.tool",
    )?;
    let mut rows = q.query([wt])?;
    while let Some(row) = rows.next()? {
        budget.row(row)?;
        visit(row.get_ref(0)?.as_str()?, row.get_ref(1)?.as_str()?)?;
    }
    Ok(())
}

pub(super) fn blocking(db: &Connection, read: Read<'_>, cut: i64) -> Result<Vec<LintCheck>> {
    if !read.blocking || read.since.is_none() {
        return Ok(vec![]);
    }
    candidates(
        db,
        &read.target.consumer.worktree_id,
        cut,
        &mut Budget::ordinary(),
        |n| read.own(n),
    )
}

pub(in crate::surfaces) fn candidates(
    db: &Connection,
    wt: &str,
    cut: i64,
    budget: &mut Budget,
    include: impl Fn(i64) -> bool,
) -> Result<Vec<LintCheck>> {
    // Last entry into failure after keying, not the revision of a later
    // fingerprint change. The last transition must still leave it failing.
    let mut stmt = db.prepare(
        "SELECT c.path,c.tool,json_array_length(r.findings),
            (SELECT revision FROM transitions
             WHERE worktree_id=s.worktree_id AND check_id=s.check_id AND id>?
               AND kind IN ('first-seen-fail','pass-to-fail') ORDER BY id DESC LIMIT 1),
            s.check_id,s.judged_key,s.judged_revision
         FROM states s JOIN checks c ON s.check_id=c.id
         LEFT JOIN results r ON r.check_id=c.id AND r.key=s.judged_key
         WHERE s.worktree_id=? AND s.outcome='fail' AND s.stale=0 AND
            (SELECT kind FROM transitions WHERE worktree_id=s.worktree_id AND check_id=s.check_id
             ORDER BY id DESC LIMIT 1) IN ('first-seen-fail','pass-to-fail','fail-changed')
         ORDER BY c.path,c.tool",
    )?;
    let mut rows = stmt.query((cut, wt))?;
    let mut files = Vec::new();
    while let Some(row) = rows.next()? {
        budget.row(row)?;
        if let Some(revision) = row.get::<_, Option<i64>>(3)?
            && include(revision)
        {
            files.push(LintCheck {
                path: row.get(0)?,
                tool: row.get(1)?,
                findings: row.get::<_, Option<u32>>(2)?.map(|n| n as usize),
                revision,
            });
        }
    }
    Ok(files)
}
impl LintCheck {
    pub(super) fn subject(&self) -> String {
        if self.tool == "eslint" {
            self.path.clone()
        } else {
            format!("{} ({})", self.path, self.tool)
        }
    }
}
impl Lint {
    /// Call separately for ordinary and required tools: only required groups
    /// spend a Stop hold. The caller supplies the live group mapping.
    pub fn blocking_reason(&self, command: &str, include: impl Fn(&str) -> bool) -> Option<String> {
        let files: Vec<_> = self
            .blocking
            .iter()
            .filter(|c| include(&c.tool))
            .map(|c| match c.findings {
                Some(n) => format!("{} ({})", c.path, plural(n, "finding")),
                None => c.path.clone(),
            })
            .collect();
        if files.is_empty() {
            return None;
        }
        Some(format!(
            "Squeal policy lint.blocking is on and {} went to fail lint since this session started: {}. `{command} lint --changed` lists them.",
            plural(files.len(), "file"),
            list(&files, 5)
        ))
    }

    pub fn findings_reason<'a>(
        &self,
        revision: i64,
        group: impl Fn(&str) -> Option<&'a str>,
    ) -> Option<String> {
        let mut groups: Vec<(&str, Vec<String>)> = Vec::new();
        for check in &self.untold {
            let Some(g) = group(&check.tool) else {
                continue;
            };
            if let Some((_, files)) = groups.iter_mut().find(|(k, _)| *k == g) {
                files.push(check.subject());
            } else {
                groups.push((g, vec![check.subject()]));
            }
        }
        if groups.is_empty() {
            return None;
        }
        Some(
            groups
                .into_iter()
                .map(|(g, files)| {
                    let lead = if g == "slow" {
                        "Squeal policy stop.requireSlowSuite is on and the slow tier".into()
                    } else {
                        format!("Squeal policy checks puts the {g} group at stop and the {g} group")
                    };
                    let verb = if files.len() == 1 { "has" } else { "have" };
                    format!(
                        "{lead} ran at revision {revision}: {} {verb} lint findings: {}.",
                        plural(files.len(), "file"),
                        list(&files, 10)
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"),
        )
    }
}
