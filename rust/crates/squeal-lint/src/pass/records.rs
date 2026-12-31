//! The pass's own records are tool-scoped, except for the worktree-wide delivery cut.
use super::*;

pub fn lint_scope(worktree: &str, tool: LintTool) -> String {
    match tool {
        LintTool::Eslint => worktree.into(),
        LintTool::Oxlint => format!("{worktree}:{tool}"),
    }
}
pub(super) fn json(raw: Option<&str>) -> Value {
    raw.and_then(|s| squeal_json::parse(s).ok())
        .unwrap_or(Value::Null)
}
pub(super) fn write_map(batch: &mut LintBatch, key: &str, map: Object) {
    if map.is_empty() {
        batch.delete(key);
    } else {
        batch.set(key, to_string(&map.into()));
    }
}
pub(super) fn retire(store: &Storage, o: &LintPassOptions) -> Result<()> {
    let scope = o.scope();
    let mine = store.read(|db| {
        db.states(
            &o.worktree_id,
            LintStateFilter {
                tool: Some(o.tool),
                ..Default::default()
            },
        )
    })?;
    let mut batch = LintBatch::default();
    batch.remove(&o.worktree_id, mine.into_iter().map(|s| s.check).collect());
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
        batch.delete(&format!("lint-{name}:{scope}"));
    }
    store.commit(batch)
}
pub(super) fn keying(raw: Option<&str>) -> (i64, i64) {
    let v = json(raw);
    if let (Some(seq), Some(cut), Some("first" | "config"), Some(_), Some(_)) = (
        v["seq"].as_i64(),
        v["transition"].as_i64(),
        v["mode"].as_str(),
        v["at"].as_i64(),
        v["revision"].as_i64(),
    ) {
        (seq, cut)
    } else {
        (0, 0)
    }
}
pub(super) struct Records {
    pub scope: String,
    off: Option<String>,
    failures: i64,
    offs: i64,
    pub cursor: Option<(i64, String)>,
    /// `Round::refused` marked the cursor: the next keying looks at every file.
    pub refused: bool,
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
    pub fn read(store: &Storage, o: &LintPassOptions, paths: &mut Paths) -> Result<Self> {
        let scope = o.scope();
        let mut rows = store.read(|db| {
            [
                "cursor", "inputs", "quiet", "edited", "program", "timeouts", "off", "offs",
                "failures",
            ]
            .into_iter()
            .map(|name| Ok((name, db.meta(&format!("lint-{name}:{scope}"))?)))
            .collect::<Result<HashMap<_, _>>>()
        })?;
        let get = |name: &str| json(rows[name].as_deref());
        let v = get("cursor");
        let mark = &v["refused"];
        let refused = mark["quiet"].as_array().is_some();
        let environment = &if refused { mark } else { &v }["environment"];
        let cursor = v["revision"]
            .as_i64()
            .zip(environment.as_str().map(str::to_owned));
        let quiet = if refused {
            mark["quiet"].clone()
        } else {
            get("quiet")
        };
        let v = get("inputs");
        let inputs = cursor.as_ref().and_then(|(_, env)| valid_inputs(&v, env));
        let mut ids = |v: &Value| strings(v).map(|p| paths.intern(p)).collect::<Set>();
        let quiet = ids(&quiet);
        let mut edited = ids(&get("edited"));
        edited.retain(|p| quiet.contains(p));
        let mut program = get("program");
        if program["segment"].as_str().is_none() || program["files"].as_array().is_none() {
            program = Value::Null;
        }
        let whole = ids(&program["files"]);
        let extensions = strings(&program["extensions"]).map(str::to_owned).collect();
        let segment = program["segment"].as_str().unwrap_or_default().into();
        let timeouts = get("timeouts")
            .as_object()
            .into_iter()
            .flat_map(Object::iter)
            .filter_map(|(k, v)| Some((paths.intern(k.as_str()?), v.as_str()?.into())))
            .collect();
        Ok(Self {
            scope,
            failures: get("failures").as_i64().unwrap_or(0),
            offs: get("offs").as_i64().unwrap_or(0),
            off: rows.remove("off").flatten(),
            cursor,
            refused,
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
    pub fn write_paths(&self, batch: &mut LintBatch, paths: &Paths, name: &str, set: &Set) {
        let key = self.key(name);
        if set.is_empty() {
            return batch.delete(&key);
        }
        batch.set(&key, to_string(&names(paths, set).into()))
    }
    pub fn write_timeouts(&self, batch: &mut LintBatch, paths: &Paths) {
        let mut entries: Vec<_> = self
            .timeouts
            .iter()
            .map(|(&id, k)| (paths.name(id), k))
            .collect();
        entries.sort_by(|a, b| compare_utf16(a.0, b.0));
        write_map(batch, &self.key("timeouts"), entries.into_iter().collect())
    }
    pub fn failed(&mut self, batch: &mut LintBatch, why: &str) {
        batch.set(&self.key("failed"), why.into());
        self.failures = self.failures.saturating_add(1);
        batch.set(&self.key("failures"), self.failures.to_string());
    }
    pub fn off(&mut self, batch: &mut LintBatch, tool: LintTool, why: Option<&str>) {
        if self.off.as_deref() == why {
            return;
        }
        self.off = why.map(str::to_owned);
        let key = self.key("off");
        if let Some(text) = why {
            if tool == LintTool::Eslint
                || !(text.starts_with("no ESLint installed in ")
                    || text.starts_with("no oxlint installed in "))
            {
                self.offs = self.offs.saturating_add(1);
                batch.set(&self.key("offs"), self.offs.to_string());
            }
            batch.set(&key, text.into());
        } else {
            batch.delete(&key);
        }
    }
}
pub(super) fn names<'a>(paths: &'a Paths, set: &Set) -> Vec<&'a str> {
    paths
        .sorted(set)
        .into_iter()
        .map(|id| paths.name(id))
        .collect()
}
impl Round<'_> {
    pub fn write_keying(&self, batch: &mut LintBatch, keys: &Keys, mode: PassMode) -> Result<()> {
        let r = &self.records;
        let id = &self.o.worktree_id;
        let rev = self.source.revision;
        batch.set(
            &r.key("cursor"),
            to_string(&object! {"revision"=>rev,"environment"=>&keys.environment}),
        );
        let files = lint::key_input_files(&keys.basis, |p| self.blob(p).map(str::to_owned));
        batch.set(
            &r.key("inputs"),
            to_string(
                &object! {"environment"=>&keys.environment,"files"=>files,"installed"=>!keys.basis.packages.is_empty()},
            ),
        );
        if mode != PassMode::Edit {
            // First/config keying produces no transitions. Take the delivery
            // cut before submitting, rejecting a concurrent tool's rekey.
            let key = format!("lint-keying:{id}");
            let (previous, cut) = self
                .store
                .read(|db| Ok((db.meta(&key)?, db.last_id(id)?)))?;
            let seq = keying(previous.as_deref()).0.saturating_add(1);
            batch.expect(&key, previous);
            let mode = if mode == PassMode::First {
                "first"
            } else {
                "config"
            };
            let keying = object! {
                "seq" => seq, "mode" => mode, "revision" => rev,
                "at" => self.source.now, "transition" => cut,
            };
            batch.set(&key, to_string(&keying));
        }
        let program = object! {
            "segment" => &r.segment,
            "files" => names(self.paths, &r.whole),
            "extensions" => &r.extensions,
        };
        batch.set(&r.key("program"), to_string(&program));
        r.write_paths(batch, self.paths, "quiet", &r.quiet);
        r.write_paths(batch, self.paths, "edited", &r.edited);
        r.write_timeouts(batch, self.paths);
        batch.delete(&r.key("failed"));
        Ok(())
    }
}
