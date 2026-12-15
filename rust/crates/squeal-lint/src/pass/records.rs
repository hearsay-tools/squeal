//! The pass's own records are tool-scoped, except for the worktree-wide delivery cut.
use super::*;

pub fn lint_scope(worktree: &str, tool: LintTool) -> String {
    match tool {
        LintTool::Eslint => worktree.into(),
        LintTool::Oxlint => format!("{worktree}:{tool}"),
    }
}
pub(super) fn json(db: &LintStore, key: &str) -> Result<Value> {
    Ok(db
        .meta(key)?
        .and_then(|s| squeal_json::parse(&s).ok())
        .unwrap_or(Value::Null))
}
pub(super) fn reason(db: &LintStore, key: &str, value: Option<&str>) -> Result<()> {
    if db.meta(key)?.as_deref() == value {
        return Ok(());
    }
    match value {
        Some(text) => db.set_meta(key, text),
        None => db.delete_meta(key),
    }
}
pub(super) fn write_map(db: &LintStore, key: &str, map: Object) -> Result<()> {
    if map.is_empty() {
        db.delete_meta(key)
    } else {
        reason(db, key, Some(&to_string(&map.into())))
    }
}
fn count(db: &LintStore, key: &str) -> Result<()> {
    db.set_meta(
        key,
        &json(db, key)?
            .as_i64()
            .unwrap_or(0)
            .saturating_add(1)
            .to_string(),
    )
}
pub(super) fn retire(db: &LintStore, o: &LintPassOptions) -> Result<()> {
    let scope = o.scope();
    db.transaction(|| {
        let mine = db.states(
            &o.worktree_id,
            LintStateFilter {
                tool: Some(o.tool),
                ..Default::default()
            },
        )?;
        db.remove_states(
            &o.worktree_id,
            &mine.into_iter().map(|s| s.check).collect::<Vec<_>>(),
        )?;
        for name in [
            "cursor",
            "quiet",
            "edited",
            "program",
            "inputs",
            "off",
            "failed",
            "timeouts",
            "release",
            "committed",
            "held",
        ] {
            db.delete_meta(&format!("lint-{name}:{scope}"))?;
        }
        Ok(())
    })
}
pub(super) fn keying(db: &LintStore, id: &str) -> Result<(i64, i64)> {
    let v = json(db, &format!("lint-keying:{id}"))?;
    if let (Some(seq), Some(cut), Some("first" | "config"), Some(_), Some(_)) = (
        v["seq"].as_i64(),
        v["transition"].as_i64(),
        v["mode"].as_str(),
        v["at"].as_i64(),
        v["revision"].as_i64(),
    ) {
        Ok((seq, cut))
    } else {
        Ok((0, 0))
    }
}
pub(super) struct Records {
    pub scope: String,
    pub cursor: Option<(i64, String)>,
    pub inputs: Option<Vec<(String, Option<String>)>>,
    pub whole: Set,
    pub segment: String,
    pub extensions: Vec<String>,
    pub quiet: Set,
    pub edited: Set,
    pub timeouts: HashMap<Id, String>,
}
fn strings(v: &Value) -> impl Iterator<Item = &str> {
    v.as_array().into_iter().flatten().filter_map(Value::as_str)
}
fn valid_inputs(v: &Value, env: &str) -> Option<Vec<(String, Option<String>)>> {
    if v["environment"] != env {
        return None;
    }
    v["installed"].as_bool()?;
    v["files"]
        .as_array()?
        .iter()
        .map(|pair| {
            let [path, blob] = pair.as_array()?.as_slice() else {
                return None;
            };
            Some((
                path.as_str()?.to_owned(),
                if blob.is_null() {
                    None
                } else {
                    Some(blob.as_str()?.to_owned())
                },
            ))
        })
        .collect()
}
impl Records {
    pub fn read(db: &LintStore, o: &LintPassOptions, paths: &mut Paths) -> Result<Self> {
        let scope = o.scope();
        let get = |name: &str| json(db, &format!("lint-{name}:{scope}"));
        let v = get("cursor")?;
        let cursor = v["revision"]
            .as_i64()
            .zip(v["environment"].as_str().map(str::to_owned));
        let v = get("inputs")?;
        let inputs = cursor.as_ref().and_then(|(_, env)| valid_inputs(&v, env));
        let mut ids = |v: &Value| strings(v).map(|p| paths.intern(p)).collect::<Set>();
        let quiet = ids(&get("quiet")?);
        let mut edited = ids(&get("edited")?);
        edited.retain(|p| quiet.contains(p));
        let mut program = get("program")?;
        if program["segment"].as_str().is_none() || program["files"].as_array().is_none() {
            program = Value::Null;
        }
        let whole = ids(&program["files"]);
        let extensions = strings(&program["extensions"]).map(str::to_owned).collect();
        let segment = program["segment"].as_str().unwrap_or_default().into();
        let timeouts = get("timeouts")?
            .as_object()
            .into_iter()
            .flat_map(Object::iter)
            .filter_map(|(k, v)| Some((paths.intern(k.as_str()?), v.as_str()?.into())))
            .collect();
        Ok(Self {
            scope,
            cursor,
            inputs,
            whole,
            segment,
            extensions,
            quiet,
            edited,
            timeouts,
        })
    }
    pub fn key(&self, name: &str) -> String {
        format!("lint-{name}:{}", self.scope)
    }
    pub fn write_paths(&self, db: &LintStore, paths: &Paths, name: &str, set: &Set) -> Result<()> {
        let key = self.key(name);
        if set.is_empty() {
            return db.delete_meta(&key);
        }
        db.set_meta(&key, &to_string(&names(paths, set).into()))
    }
    pub fn write_timeouts(&self, db: &LintStore, paths: &Paths) -> Result<()> {
        let mut entries: Vec<_> = self
            .timeouts
            .iter()
            .map(|(&id, k)| (paths.name(id), k))
            .collect();
        entries.sort_by(|a, b| compare_utf16(a.0, b.0));
        write_map(db, &self.key("timeouts"), entries.into_iter().collect())
    }
    pub fn failed(&self, db: &LintStore, why: &str) -> Result<()> {
        reason(db, &self.key("failed"), Some(why))?;
        count(db, &self.key("failures"))
    }
    pub fn off(&self, db: &LintStore, tool: LintTool, why: Option<&str>) -> Result<()> {
        let key = self.key("off");
        if let Some(text) = why
            && db.meta(&key)?.as_deref() != why
            && (tool == LintTool::Eslint
                || !(text.starts_with("no ESLint installed in ")
                    || text.starts_with("no oxlint installed in ")))
        {
            count(db, &self.key("offs"))?;
        }
        reason(db, &key, why)
    }
}
fn names<'a>(paths: &'a Paths, set: &Set) -> Vec<&'a str> {
    paths
        .sorted(set)
        .into_iter()
        .map(|id| paths.name(id))
        .collect()
}
impl Round<'_> {
    pub fn write_keying(&self, db: &LintStore, keys: &Keys, mode: PassMode) -> Result<()> {
        let r = &self.records;
        let id = &self.o.worktree_id;
        let rev = self.source.revision;
        db.set_meta(
            &r.key("cursor"),
            &to_string(&object! {"revision"=>rev,"environment"=>&keys.environment}),
        )?;
        let files = lint::key_input_files(&keys.basis, |p| self.blob(p).map(str::to_owned));
        reason(
            db,
            &r.key("inputs"),
            Some(&to_string(
                &object! {"environment"=>&keys.environment,"files"=>files,"installed"=>!keys.basis.packages.is_empty()},
            )),
        )?;
        if mode != PassMode::Edit {
            let seq = keying(db, id)?.0.saturating_add(1);
            let mode = if mode == PassMode::First {
                "first"
            } else {
                "config"
            };
            let keying = object! {
                "seq" => seq, "mode" => mode, "revision" => rev,
                "at" => self.source.now, "transition" => db.last_id(id)?,
            };
            db.set_meta(&format!("lint-keying:{id}"), &to_string(&keying))?;
        }
        let program = object! {
            "segment" => &r.segment,
            "files" => names(self.paths, &r.whole),
            "extensions" => &r.extensions,
        };
        db.set_meta(&r.key("program"), &to_string(&program))?;
        r.write_paths(db, self.paths, "quiet", &r.quiet)?;
        r.write_paths(db, self.paths, "edited", &r.edited)?;
        r.write_timeouts(db, self.paths)?;
        db.delete_meta(&r.key("failed"))
    }
}
