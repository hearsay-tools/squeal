//! Count all changed JS/TS bodies before applying the path filter: moves across files are not new functions.
use super::{Args, changes, list, set};
use squeal_ci::{
    endpoints::object_format,
    git_names::{git, git_bytes},
};
use squeal_code_pass::count::{FileCount, FunctionCount, Language, count_file};
use squeal_json::{Value, object};
use squeal_keys::files::blob_hash;
use squeal_policy::{InputMatcher, LoadedPolicy};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::Path,
};

pub struct Inventory {
    pub base: String,
    pub head: String,
    pub dirty: bool,
    pub loaded: LoadedPolicy,
    pub policy: Value,
    pub changed: Vec<String>,
    pub blobs: Vec<Value>,
    pub uncounted: Vec<Value>,
    pub omitted: Vec<Value>,
    pub counted: Vec<Counted>,
}
pub struct Counted {
    pub path: String,
    pub head: FileCount,
    pub changed: Vec<(usize, Option<i64>)>,
}
fn identity(f: &FunctionCount) -> (&str, i64) {
    (&f.qualified_name, f.occurrence)
}
pub fn matcher(v: &Value) -> Result<InputMatcher, String> {
    InputMatcher::new(list(v).iter().filter_map(Value::as_js_str)).map_err(|e| e.to_string())
}
impl Inventory {
    pub fn read(root: &Path, a: &Args) -> Result<Self, String> {
        let name = &a.base;
        if name.starts_with('-') {
            return Err(format!("--base \"{name}\" is not a ref"));
        }
        let commit = git(
            root,
            &[
                "rev-parse",
                "--verify",
                "--end-of-options",
                &format!("{name}^{{commit}}"),
            ],
        )
        .map_err(|_| format!("--base \"{name}\" names no commit"))?;
        let base = git(root, &["merge-base", &commit, "HEAD"])
            .map_err(|_| format!("--base \"{name}\" and HEAD have no common commit"))?;
        let head = git(root, &["rev-parse", "--verify", "HEAD"])?;
        let tmp = tempfile::tempdir().map_err(|e| e.to_string())?;
        if !git(root, &["ls-tree", &base, "--", "squeal.config.json"])?.is_empty() {
            let bytes = git_bytes(
                root,
                &["cat-file", "blob", &format!("{base}:squeal.config.json")],
            )?;
            fs::write(tmp.path().join("squeal.config.json"), bytes).map_err(|e| e.to_string())?;
        }
        let loaded = squeal_policy::load_policy(tmp.path());
        let p = Value::Object(loaded.policy.clone());
        for issue in &loaded.problems {
            eprintln!("squeal code: {issue}")
        }
        let cc = &p["complexity"];
        let coverage = &p["coverage"];
        let mut policy = object! {"complexityThreshold"=>cc["threshold"].clone(),"crapThreshold"=>p["crap"]["threshold"].clone(),"coverageExclude"=>coverage["exclude"].clone(),"complexityInclude"=>cc["include"].clone(),"complexityExclude"=>cc["exclude"].clone(),"complexityMaxFileBytes"=>cc["maxFileBytes"].clone()};
        if coverage["children"].as_bool() == Some(true) {
            set(&mut policy, "coverageChildren", true)
        }
        set(&mut policy, "gateGroups", p["gate"]["groups"].clone());
        let dirty = !changes(root, "HEAD")?.is_empty();
        let changed = changes(root, &base)?;
        let mut out = Self {
            base,
            head,
            dirty,
            loaded,
            policy,
            changed,
            blobs: vec![],
            uncounted: vec![],
            omitted: vec![],
            counted: vec![],
        };
        out.count(root, a)?;
        out.changed.retain(|p| a.includes(p));
        Ok(out)
    }
    fn count(&mut self, root: &Path, a: &Args) -> Result<(), String> {
        let include = matcher(&self.policy["complexityInclude"])?;
        let exclude = matcher(&self.policy["complexityExclude"])?;
        let format = object_format(root)?;
        let limit = self.loaded.typed().complexity.max_file_bytes as usize;
        let mut bases = BTreeMap::new();
        let mut heads = BTreeMap::new();
        for path in &self.changed {
            let Some(lang) = Language::of(path) else {
                continue;
            };
            if lang == Language::Python
                || path.split('/').any(|p| p == "node_modules")
                || !include.matches(path)
                || exclude.matches(path)
            {
                continue;
            }
            if let Ok(bytes) = git_bytes(
                root,
                &["cat-file", "blob", &format!("{}:{path}", self.base)],
            ) && bytes.len() <= limit
            {
                let base = count_file(&String::from_utf8_lossy(&bytes), lang, None);
                bases.insert(path, base);
            }
            let file = root.join(path);
            let reason = match fs::symlink_metadata(&file) {
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                    ) =>
                {
                    continue;
                }
                Err(e) => return Err(format!("{path}: {e}")),
                Ok(meta) if !meta.is_file() => "unsupported",
                Ok(_) => {
                    let bytes = fs::read(&file).map_err(|e| format!("{path}: {e}"))?;
                    let hash = blob_hash(&bytes, format);
                    if a.includes(path) {
                        self.blobs.push(object! {"path"=>path,"blob"=>&hash})
                    }
                    if bytes.len() > limit {
                        "too-large"
                    } else {
                        let head = count_file(&String::from_utf8_lossy(&bytes), lang, Some(&hash));
                        let ok = head.errors.is_empty();
                        heads.insert(path, head);
                        if ok {
                            continue;
                        }
                        "parse-error"
                    }
                }
            };
            if a.includes(path) {
                self.uncounted
                    .push(object! {"path"=>path,"reason"=>reason,"gap"=>"not-counted"})
            }
        }
        let mut old = HashMap::new();
        for (&path, base) in &bases {
            for f in &base.functions {
                old.entry(&f.body_hash).or_insert((path, f));
            }
        }
        let current: HashSet<_> = heads
            .values()
            .flat_map(|h| h.functions.iter().map(|f| f.body_hash.clone()))
            .collect();
        for (path, head) in heads {
            if !a.includes(path) {
                continue;
            }
            let mut changed = vec![];
            let mut hunks = None;
            for (i, f) in head.functions.iter().enumerate() {
                let at = bases
                    .get(path)
                    .and_then(|b| b.functions.iter().find(|b| identity(b) == identity(f)));
                if let Some((from, prior)) = old.get(&f.body_hash) {
                    if hunks.is_none() {
                        hunks = Some(touched(root, &self.base, path)?)
                    }
                    if !hunks.as_ref().unwrap().iter().any(|&(s, n)| {
                        if n == 0 {
                            f.range.start_line <= s && s < f.range.end_line
                        } else {
                            s <= f.range.end_line && s + n > f.range.start_line
                        }
                    }) {
                        continue;
                    }
                    let same = at.is_some_and(|b| b.body_hash == f.body_hash);
                    let mut row = object! {"path"=>path,"qualifiedName"=>&f.qualified_name,"occurrence"=>f.occurrence,"line"=>f.range.start_line,"reason"=>if same{"unchanged"}else{"moved"}};
                    if !same {
                        set(
                            &mut row,
                            "base",
                            object! {"path"=>*from,"qualifiedName"=>&prior.qualified_name,"occurrence"=>prior.occurrence},
                        )
                    }
                    self.omitted.push(row);
                } else {
                    changed.push((
                        i,
                        at.filter(|b| !current.contains(&b.body_hash))
                            .map(|b| b.complexity),
                    ))
                }
            }
            if !changed.is_empty() {
                self.counted.push(Counted {
                    path: path.clone(),
                    head,
                    changed,
                })
            }
        }
        self.omitted.sort_by(|x, y| {
            x["path"]
                .as_str()
                .cmp(&y["path"].as_str())
                .then(
                    x["qualifiedName"]
                        .as_str()
                        .cmp(&y["qualifiedName"].as_str()),
                )
                .then(x["occurrence"].as_i64().cmp(&y["occurrence"].as_i64()))
        });
        Ok(())
    }
}
fn touched(root: &Path, base: &str, path: &str) -> Result<Vec<(i64, i64)>, String> {
    let diff = git(
        root,
        &[
            "--literal-pathspecs",
            "diff",
            "-U0",
            "--inter-hunk-context=0",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--text",
            "--no-renames",
            base,
            "--",
            path,
        ],
    )?;
    if diff.is_empty() {
        return Ok(vec![(1, i32::MAX as i64)]);
    }
    Ok(diff
        .lines()
        .filter_map(|line| {
            let h = line
                .strip_prefix("@@ -")?
                .split_once(" +")?
                .1
                .split_once(" @@")?
                .0;
            let (s, n) = h.split_once(',').unwrap_or((h, "1"));
            Some((s.parse().ok()?, n.parse().ok()?))
        })
        .collect())
}
