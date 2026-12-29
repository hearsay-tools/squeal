use super::*;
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
        let mut paths = if let Some(lists) = here.closures {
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
        paths.push(file.path.clone());
        let mut normalized = Vec::new();
        for p in paths {
            normalized.push(
                normalize(&p)
                    .ok_or_else(|| format!("invalid closure path {p} for {}", file.path))?,
            );
        }
        normalized.extend(
            strings(&observed["observed"])
                .iter()
                .filter(|p| !artifact(p))
                .filter_map(|p| normalize(p)),
        );
        normalized.retain(|p| {
            p.ends_with('/') || !(p.starts_with("node_modules/") || p.contains("/node_modules/"))
        });
        Ok(Some(sorted_unique(normalized)))
    }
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
