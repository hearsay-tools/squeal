use super::*;
use crate::transfer::rows::list_hash;
use squeal_policy::InputMatcher;

/// Resolve each rule once against the commit, not the dirty working tree.
#[derive(Default)]
pub(in crate::transfer) struct Declared(Vec<(Option<InputMatcher>, Vec<String>)>);
impl Declared {
    pub fn new(here: &Rekeying<'_>) -> Result<Self> {
        let mut rules = vec![];
        if let (Some(input), Some(blobs), None) = (here.inputs, here.blobs, here.closures) {
            let selected = |v: &Value| -> Result<Vec<String>> {
                let m = InputMatcher::new(items(v).iter().filter_map(Value::as_js_str))
                    .map_err(|e| e.to_string())?;
                Ok(blobs
                    .keys()
                    .filter(|p| !p.ends_with('/') && p.as_str() != GIT_ENTRY && m.matches(p))
                    .cloned()
                    .collect())
            };
            if let Some(obj) = input.as_object() {
                for (k, v) in obj.iter() {
                    rules.push((
                        Some(InputMatcher::new([k]).map_err(|e| e.to_string())?),
                        selected(v)?,
                    ));
                }
            } else {
                rules.push((None, selected(input)?));
            }
        }
        Ok(Self(rules))
    }
    pub fn closure(
        &self,
        db: &Connection,
        here: &Rekeying<'_>,
        file: &TestFileRef,
        observed: &Value,
    ) -> Result<Option<Vec<String>>> {
        let paths = if let Some(lists) = here.closures {
            let Some(paths) = lists.get(file) else {
                return Ok(None);
            };
            paths.clone()
        } else {
            let Some(c) = stored(db, file)? else {
                return Ok(None);
            };
            let mut paths = strings(&c["paths"]);
            paths.retain(|p| !artifact(p));
            for (applies, selected) in &self.0 {
                if applies.as_ref().is_none_or(|m| m.matches(&file.path)) {
                    paths.extend_from_slice(selected);
                }
            }
            paths
        };
        Ok(Some(whole(paths, file, &observed["observed"])?))
    }
}
/// What a re-key compares: `paths`, the file itself and the names in `observed`.
fn whole(mut paths: Vec<String>, file: &TestFileRef, observed: &Value) -> Result<Vec<String>> {
    paths.push(file.path.clone());
    let mut normalized = Vec::new();
    for p in paths {
        normalized.push(
            normalize(&p).ok_or_else(|| format!("invalid closure path {p} for {}", file.path))?,
        );
    }
    normalized.extend(
        strings(observed)
            .iter()
            .filter(|p| !artifact(p))
            .filter_map(|p| normalize(p)),
    );
    normalized.retain(|p| {
        p.ends_with('/') || !(p.starts_with("node_modules/") || p.contains("/node_modules/"))
    });
    Ok(sorted_unique(normalized))
}

/// Which of the files that a worktree re-keyed have another list now: `compared`
/// has the hash each re-key left, `own` this worktree's lists. Both sides are
/// whole lists, as in stable's `relisted`. With the bare imports on one side, a
/// file whose runs observe a name outside them never matched, and each moved
/// list took such files again (032-1261). One without a list here waits for it.
pub fn moved(
    db: &Connection,
    mut compared: HashMap<TestFileRef, String>,
    own: impl Fn(&TestFileRef) -> Option<Vec<String>>,
) -> Result<HashSet<TestFileRef>> {
    let mut moved = HashSet::new();
    let mut judge = |file: TestFileRef, hash: String, observed: &Value| -> Result<()> {
        if let Some(paths) = own(&file)
            && list_hash(&whole(paths, &file, observed)?) != hash
        {
            moved.insert(file);
        }
        Ok(())
    };
    let projects: HashSet<_> = compared.keys().map(|f| f.project.clone()).collect();
    // The map of a large project has tens of MB: one file's names at a time.
    let mut names = db.prepare(
        "SELECT n.key,n.value FROM meta m,json_each(m.value) n WHERE m.key=? AND n.type='array'",
    )?;
    for project in projects {
        let mut rows = names.query([format!("observed.{project}")])?;
        while let Some(row) = rows.next()? {
            let file = TestFileRef::new(project.as_str(), row.get::<_, String>(0)?);
            if let Some(hash) = compared.remove(&file) {
                judge(file, hash, &parse(&row.get::<_, String>(1)?)?)?;
            }
        }
    }
    for (file, hash) in compared {
        judge(file, hash, &Value::Null)?;
    }
    Ok(moved)
}
fn normalize(p: &str) -> Option<String> {
    if p.ends_with('/') {
        return Some(p.into());
    }
    let slash = p.replace('\\', "/");
    if slash.starts_with('/')
        || (slash
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphabetic)
            && slash.get(1..3) == Some(":/"))
    {
        return None;
    }
    let mut out = vec![];
    for s in slash.split('/') {
        match s {
            "" | "." => {}
            ".." => {
                out.pop()?;
            }
            _ => out.push(s),
        }
    }
    (!out.is_empty()).then(|| out.join("/"))
}
fn artifact(p: &str) -> bool {
    let p = p.trim_end_matches('/');
    p.ends_with(".pyc")
        || p.ends_with(".pyo")
        || p.split('/').any(|s| {
            s.starts_with(".venv")
                || matches!(
                    s,
                    "__pycache__"
                        | ".pytest_cache"
                        | ".ruff_cache"
                        | ".mypy_cache"
                        | ".tox"
                        | ".nox"
                        | ".hypothesis"
                        | "__pypackages__"
                )
        })
}
