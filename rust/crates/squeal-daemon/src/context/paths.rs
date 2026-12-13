use super::*;
use squeal_json::Object;
use std::collections::HashMap;

fn installed(path: &str) -> bool {
    [
        "node_modules/.package-lock.json",
        "node_modules/.yarn-state.yml",
        ".pnp.cjs",
        ".pnp.js",
        "node_modules/.yarn-integrity",
        "node_modules/.pnpm/lock.yaml",
        ".rush/temp/shrinkwrap-deps.json",
        "bun.lock",
        "bun.lockb",
    ]
    .iter()
    .any(|name| {
        path.strip_suffix(name)
            .is_some_and(|p| p.is_empty() || p.ends_with('/'))
    })
}

pub(super) fn range(
    tx: &Transaction<'_>,
    id: &str,
    after: i64,
    mut visit: impl FnMut(i64, bool, &Value) -> Result<()>,
) -> Result<()> {
    let mut q = tx.prepare(
        "SELECT number,trigger,changes FROM revisions WHERE worktree_id=? AND number>? ORDER BY number LIMIT 4097",
    )?;
    let mut rows = q.query((id, after))?;
    let mut bytes = 0;
    let mut count = 0;
    while let Some(r) = rows.next()? {
        let text = r.get_ref(2)?.as_str()?;
        bytes += text.len();
        count += 1;
        if bytes > 4 << 20 || count > 4096 {
            return Err(Error::InvalidQuery);
        }
        let changes = parse(text).map_err(invalid)?;
        for c in changes.as_array().ok_or(Error::InvalidQuery)? {
            visit(r.get(0)?, r.get_ref(1)?.as_str()? == "start", c)?;
        }
    }
    Ok(())
}

pub(super) fn header(
    tx: &Transaction<'_>,
    id: &str,
    since: Option<i64>,
    revision: i64,
    out: &mut Object,
) -> Result<()> {
    let after = since
        .filter(|&n| n < revision)
        .map_or(revision - 1, |n| n.max(0));
    let mut paths = Vec::new();
    let mut latest = HashMap::new();
    range(tx, id, after, |_, _, c| {
        let path = c["path"].as_str().ok_or(Error::InvalidQuery)?;
        if latest
            .insert(
                path.to_owned(),
                (c["ignored"] == Value::Bool(true), !c["newHash"].is_null()),
            )
            .is_none()
        {
            paths.push(path.to_owned())
        }
        Ok(())
    })?;
    if let Some(name) = paths.iter().find(|p| latest[*p].1 && installed(p)) {
        out.insert("installedLockfile", name)
    }
    out.insert(
        "ignoredPaths",
        paths.iter().filter(|p| latest[*p].0).collect::<Vec<_>>(),
    );
    out.insert("changedPaths", paths);
    Ok(())
}

pub(super) fn away(reg: &repos::Registration, n: i64) -> bool {
    reg.gaps.iter().any(|&(a, b)| n as f64 > a && n as f64 <= b)
}

#[derive(Default, PartialEq)]
pub(super) struct Changed {
    pub seen: Vec<String>,
    pub unknown: HashSet<String>,
}

pub(super) fn changed(tx: &Transaction<'_>, pin: &Pin) -> Result<Changed> {
    let c = pin.key().identity();
    let s = &Snapshot::borrowed(tx, StoreKind::Main);
    let reg = repos::registration(s, c)
        .map_err(store)?
        .ok_or(Error::InvalidQuery)?;
    let since = reg.since as i64;
    if since < 0 || since as f64 != reg.since {
        return Err(Error::InvalidQuery);
    }
    let mut out = Changed::default();
    let mut seen = HashSet::new();
    range(tx, &c.worktree_id, (since - 1).max(0), |n, start, c| {
        if away(&reg, n) || (n == since && (!start || reg.scanned.is_some())) {
            return Ok(());
        }
        let path = c["path"].as_str().ok_or(Error::InvalidQuery)?;
        if start {
            out.unknown.insert(path.to_owned());
        } else if seen.insert(path.to_owned()) {
            out.seen.push(path.to_owned());
        }
        Ok(())
    })?;
    Ok(out)
}

/// Restrict this hint to recorded Node projects. Empty inventory proves nothing.
pub(super) fn dependencies(
    tx: &Transaction<'_>,
    id: &str,
    failures: &[Value],
) -> Result<Option<bool>> {
    if failures.is_empty() {
        return Ok(None);
    }
    let runners = meta(&Snapshot::borrowed(tx, StoreKind::Main), "runners:", id)?;
    let mut projects = HashMap::new();
    for r in runners.as_array().into_iter().flatten() {
        if let (Some(p), Some(runner)) = (r["project"].as_str(), r["runner"].as_str()) {
            projects.insert(p, runner);
        }
    }
    let node = failures.iter().any(|f| {
        matches!(
            f["check"]["project"]
                .as_str()
                .and_then(|p| projects.get(p).copied()),
            Some("vitest" | "node-test")
        )
    });
    if !node {
        return Ok(None);
    }
    let mut q = tx.prepare("SELECT path FROM file_hashes WHERE worktree_id=?")?;
    let mut rows = q.query([id])?;
    let mut result = None;
    while let Some(row) = rows.next()? {
        if installed(row.get_ref(0)?.as_str()?) {
            return Ok(Some(true));
        }
        result = Some(false);
    }
    Ok(result)
}

/// The session may have just taken up a parked registration. Read its gaps
/// after open and retain the result, never re-attribute it at render time.
pub(super) fn annotate(tx: &Transaction<'_>, pin: &Pin, failures: &mut [Value]) -> Result<()> {
    if failures.is_empty() {
        return Ok(());
    }
    let changed = changed(tx, pin)?;
    if changed.seen.is_empty() {
        return Ok(());
    }
    let seen: HashSet<_> = changed.seen.into_iter().collect();
    let mut q = tx.prepare(
        "SELECT f.closure_paths FROM test_files f
         WHERE f.project=?2 AND f.path=?3 AND (f.updated_by=?1 OR EXISTS (
           SELECT 1 FROM test_file_keys a JOIN test_file_keys b USING(project,path,key)
           WHERE a.project=f.project AND a.path=f.path AND a.worktree_id=?1
           AND b.worktree_id=f.updated_by AND a.key IS NOT NULL))",
    )?;
    let mut by_file = HashMap::new();
    for f in failures {
        let check = &f["check"];
        let project = check["project"].as_str().ok_or(Error::InvalidQuery)?;
        let path = check["testPath"].as_str().ok_or(Error::InvalidQuery)?;
        let file = repos::TestFileRef::new(project, path);
        let paths = match by_file.entry(file) {
            std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::hash_map::Entry::Vacant(e) => {
                let raw: Option<String> = q
                    .query_row((&pin.key().identity().worktree_id, project, path), |r| {
                        r.get(0)
                    })
                    .optional()?;
                let mut touched = vec![];
                if let Some(raw) = raw {
                    let closure = parse(&raw).map_err(invalid)?;
                    for p in closure.as_array().ok_or(Error::InvalidQuery)? {
                        let p = p.as_str().ok_or(Error::InvalidQuery)?;
                        if changed.unknown.contains(p) {
                            touched.clear();
                            break;
                        }
                        if seen.contains(p) {
                            touched.push(p.to_owned());
                        }
                    }
                }
                e.insert(touched)
            }
        };
        if !paths.is_empty()
            && let Value::Object(o) = f
        {
            o.insert("changesInClosure", paths.clone());
        }
    }
    Ok(())
}
