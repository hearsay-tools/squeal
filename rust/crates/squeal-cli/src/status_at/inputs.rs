//! A generated resolution candidate is not an input the commit can supply.
//! Keep the git walks outside the read transaction and outside the wait loop.
use super::*;
use crate::{
    code_gate::{Stop, cache},
    proof::held::Held,
};
use rusqlite::OptionalExtension;
use squeal_graph::js::Graph;

pub(super) struct Inputs<'a> {
    call: &'a Call,
    tree: &'a Path,
    at: Held,
    head: Option<Held>,
    end: Instant,
}
impl<'a> Inputs<'a> {
    pub fn new(call: &'a Call, tree: &'a Path, end: Instant) -> Result<Self, Stop> {
        let at = Held::read(&call.root, &call.commit, end)?;
        Ok(Self {
            call,
            tree,
            at,
            head: None,
            end,
        })
    }
    pub fn needs(&mut self, paths: &[String]) -> Result<Option<String>, Stop> {
        let root = &self.call.root;
        for path in paths {
            if self.at.has(root, path, self.end)? || path.split('/').any(|p| p == "node_modules") {
                continue;
            }
            if self.tree.join(path).exists() {
                return Ok(Some(path.clone()));
            }
            if root.join(path).exists() {
                if self.head.is_none() {
                    self.head = Some(Held::read(root, "HEAD", self.end)?);
                }
                if let Some(head) = &self.head
                    && !head.has(root, path, self.end)?
                {
                    return Ok(Some(path.clone()));
                }
            }
        }
        Ok(None)
    }
}
#[derive(Default)]
pub(super) struct Facts {
    pub completeness: HashMap<File, String>,
    pub refused: HashMap<File, String>,
}
impl Facts {
    pub fn read(c: &Call, tree: &Path, side: &mut Side, end: Instant) -> Result<Self, Stop> {
        let mut out = Self::default();
        let mut inputs = Inputs::new(c, tree, end)?;
        let mut loads = squeal_store::read(&c.store, StoreKind::Main, |db| {
            let mut query = db
                .connection()
                .prepare(
                    "SELECT t.closure_paths FROM test_files t JOIN main.test_file_keys k
                ON k.project=t.project AND k.path=t.path AND k.worktree_id=t.updated_by
                WHERE t.project=?1 AND t.path=?2 AND k.key=?3",
                )
                .map_err(|e| db.error(e))?;
            let mut paths = HashMap::new();
            // Parse the project's observed map only once, in the same cut
            // as its key rows. A malformed map is not proof of no inputs.
            let mut observed = HashMap::new();
            for f in &side.selected {
                if !observed.contains_key(&f.project) {
                    let key = format!("observed.{}", f.project);
                    let value = db
                        .meta(&key)?
                        .map(|s| db.json(&key, &s))
                        .transpose()?
                        .unwrap_or(Value::Null);
                    observed.insert(f.project.clone(), value);
                }
                paths.insert(f.clone(), strings(&observed[&f.project][f.path.as_str()]));
                let Some(key) = side.states[f]["key"].as_str() else {
                    continue;
                };
                let raw = query
                    .query_row([&f.project, &f.path, key], |r| r.get::<_, String>(0))
                    .optional()
                    .map_err(|e| db.error(e))?;
                if let Some(raw) = raw {
                    paths
                        .entry(f.clone())
                        .or_default()
                        .extend(strings(&db.json("closure_paths", &raw)?));
                }
            }
            Ok(paths)
        })
        .map_err(|e| e.to_string())?;
        // The frozen daemon inventory writes no completeness evidence. Ask the
        // same JS graph, and say unchecked for adapters without that evidence.
        let policy = Value::Object(squeal_policy::load_policy(tree).policy);
        for project in list(&policy["nodeTest"]) {
            let refs: Vec<_> = side
                .selected
                .iter()
                .filter(|f| project["name"] == f.project.as_str())
                .collect();
            if refs.is_empty() {
                continue;
            }
            let files: Vec<_> = refs.iter().map(|f| f.path.as_str()).collect();
            let argv = strings(&project["argv"]);
            let args: Vec<_> = argv.iter().map(String::as_str).collect();
            let graph = Graph::new(tree, project["cwd"].as_str().unwrap_or("."), &args, &files)?;
            for f in refs {
                let closure = graph.closure(&f.path)?;
                out.completeness.insert(
                    f.clone(),
                    if closure.complete {
                        "complete"
                    } else {
                        "incomplete"
                    }
                    .into(),
                );
                loads.entry(f.clone()).or_default().extend(closure.paths);
            }
        }
        let mut extra = None;
        for f in &side.selected {
            let declared = cache::declared(&policy["inputs"], &f.path);
            if c.changed
                .iter()
                .any(|p| declared.iter().any(|m| m.matches(p)))
            {
                side.affected.insert(f.clone());
            }
            let paths = loads.entry(f.clone()).or_default();
            paths.push(f.path.clone());
            if !declared.is_empty() {
                let other = extra.get_or_insert_with(|| {
                    names(tree, &["ls-files", "--others", "--exclude-standard", "-z"])
                });
                paths.extend(
                    other
                        .as_ref()
                        .map_err(Clone::clone)?
                        .iter()
                        .filter(|p| declared.iter().any(|m| m.matches(p)))
                        .cloned(),
                );
            }
            if let Some(path) = inputs.needs(paths)? {
                out.refused.insert(f.clone(), format!("needs {path}"));
            }
        }
        Ok(out)
    }
    pub fn json(&self) -> Vec<Value> {
        self.completeness.keys()
            .chain(self.refused.keys().filter(|f| !self.completeness.contains_key(*f)))
            .map(|f| object! {
                "project"=>&f.project,"path"=>&f.path,
                "closure"=>self.completeness.get(f).cloned(),"refused"=>self.refused.get(f).cloned()
            })
            .collect()
    }
    pub fn extend(&mut self, v: &Value) {
        for row in list(v) {
            let Some(f) = File::from_json(row) else {
                continue;
            };
            if let Some(s) = row["closure"].as_str() {
                self.completeness.insert(f.clone(), s.into());
            }
            if let Some(s) = row["refused"].as_str() {
                self.refused.insert(f, s.into());
            }
        }
    }
}
