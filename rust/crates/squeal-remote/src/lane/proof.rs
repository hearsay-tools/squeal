//! Keep selection scoped to one run. A resend never re-reads declared inputs
//! from a newer selection, and partial success never proves a sibling.
use super::*;
use crate::tree::tree_paths_for;
use std::collections::HashSet;

pub(super) struct Inputs {
    configs: Vec<JsString>,
    by_file: Vec<(Value, Vec<JsString>)>,
}
impl Inputs {
    /// The files of the environments.
    pub fn configs(&self) -> &[JsString] {
        &self.configs
    }
    pub fn for_files(&self, files: &[Value]) -> Vec<JsString> {
        let mut seen = HashSet::new();
        self.configs
            .iter()
            .chain(
                self.by_file
                    .iter()
                    .filter(|(f, _)| contains(files, f))
                    .flat_map(|(_, p)| p),
            )
            .filter(|p| seen.insert(*p))
            .cloned()
            .collect()
    }
    fn tainted(
        &self,
        files: &[Value],
        observed: &[(Value, Vec<JsString>)],
        path: &JsString,
    ) -> Vec<Value> {
        let holders = files
            .iter()
            .filter(|f| {
                self.by_file
                    .iter()
                    .chain(observed)
                    .any(|(file, paths)| same(file, f) && paths.contains(path))
            })
            .cloned()
            .collect::<Vec<_>>();
        if holders.is_empty() || self.configs.contains(path) {
            files.to_vec()
        } else {
            holders
        }
    }
}
#[derive(Default)]
pub(super) struct Split {
    pub proven: Vec<Value>,
    pub retry: Vec<Value>,
    pub ignored: Vec<Value>,
    pub only_there: Vec<Value>,
    pub stayed: Vec<Value>,
    pub sync: Vec<JsString>,
    pub local_paths: Vec<JsString>,
    pub remote_paths: Vec<JsString>,
    pub persisted: Vec<JsString>,
}
impl Lane {
    pub(super) fn inputs(
        &self,
        h: &Session,
        files: &[Value],
        declared: &[Vec<JsString>],
    ) -> Result<Inputs> {
        let remote = self.o.config.planning == Planning::Remote;
        if remote {
            self.flush(h)?;
        }
        let walks = files.iter().map(|f| (Method::Closure, vec![f.clone()]));
        let asks: Vec<_> = walks.chain([(Method::Environment, vec![])]).collect();
        let mut answers = if remote {
            h.call(|host| host.call_together(asks))?
        } else {
            let here = asks.into_iter().map(|(m, args)| self.o.local.call(m, args));
            here.collect::<Result<_>>()?
        };
        let env = answers.pop().unwrap();
        let mut by_file = vec![];
        for ((f, extra), closure) in files.iter().zip(declared).zip(&answers) {
            let mut all = paths(&closure["paths"]);
            all.extend_from_slice(extra);
            by_file.push((f.clone(), all));
        }
        let unsent = self.unsent(&env)?;
        let configs = list(&env).iter().flat_map(|r| paths(&r["files"]));
        let configs = configs.filter(|p| !unsent.contains(p)).collect();
        Ok(Inputs { configs, by_file })
    }
    fn differing(&self, reply: &Value, sent: &Object) -> Result<Vec<JsString>> {
        if reply.get("refused").is_some() {
            return Ok(paths(&reply["refused"]));
        }
        let proof = reply["proof"]
            .as_object()
            .ok_or_else(|| Error::RemoteRefusal("remote run returned no proof".into()))?;
        let names = proof.iter().map(|(p, _)| p.clone()).collect::<Vec<_>>();
        let after = self.blobs(&names);
        let mut moved = vec![];
        let mut edited = vec![];
        for (path, value) in proof.iter() {
            let name = path.as_str().ok_or("invalid remote proof path")?;
            if after.get(name) != Some(value) {
                if sent.get(name) == Some(value) {
                    edited.push(path.clone())
                } else {
                    moved.push(path.clone())
                }
            }
        }
        for (p, _) in sent.iter() {
            if !names.contains(p) {
                moved.push(p.clone())
            }
        }
        if !edited.is_empty() {
            (self.o.log)(&format!(
                "remote {}: {} changed here during the run; the proof leaves it to the scheduler",
                self.target(),
                shown(&edited)
            ))
        }
        Ok(moved)
    }
    pub(super) fn split(
        &self,
        files: &[Value],
        inputs: &Inputs,
        reply: &Value,
        sent: &Object,
        resent: &[JsString],
    ) -> Result<Split> {
        let mut differ = self.differing(reply, sent)?;
        let mut observed: Vec<(Value, Vec<JsString>)> = vec![];
        if !differ.is_empty() && reply.get("observed").is_some() {
            let mut rows = vec![];
            for o in list(&reply["observed"]) {
                let mut subset = o.clone();
                let among = paths(&o["paths"])
                    .into_iter()
                    .filter(|p| differ.contains(p))
                    .collect::<Vec<_>>();
                if among.is_empty() {
                    continue;
                }
                set(&mut subset, "paths", among);
                rows.push(subset);
            }
            if !rows.is_empty() {
                let kept = (self.o.hooks.proven_observed)(&rows)?;
                if kept.len() != rows.len() {
                    return Err("remote proof: not one answer for each test file".into());
                }
                let files = rows.iter().map(|o| o["testFile"].clone());
                observed = files.zip(kept).collect();
            }
            differ.retain(|p| {
                sent.iter().any(|(k, _)| k == p) || observed.iter().any(|(_, ps)| ps.contains(p))
            });
        }
        let mut split = Split::default();
        if differ.is_empty() {
            split.proven = files.to_vec();
            return Ok(split);
        }
        self.blobs.lock().unwrap().evict(
            &differ
                .iter()
                .filter_map(JsString::as_str)
                .collect::<Vec<_>>(),
        );
        // Classification is advisory: without Git, require a resend for
        // possible tree inputs. Unsynced remote-only evidence still wins.
        let tree = tree_paths_for(&self.o.env, &differ).unwrap_or_else(|e| {
            (self.o.log)(&format!("remote proof: cannot classify tree paths: {e}"));
            differ.clone()
        });
        let local = self.blobs(&differ);
        let unsynced = paths(&reply["unsynced"]);
        let mut sync = vec![];
        let mut ignored = vec![];
        let mut remote = vec![];
        let mut persisted = vec![];
        for path in differ {
            let tainted = inputs.tainted(files, &observed, &path);
            let exists = local
                .get(path.as_str().ok_or("invalid remote path")?)
                .is_some_and(|v| !v.is_null());
            if !exists && unsynced.contains(&path) {
                remote.extend(tainted);
                split.remote_paths.push(path)
            } else if exists && !tree.contains(&path) {
                ignored.extend(tainted);
                split.local_paths.push(path)
            } else {
                if resent.contains(&path) {
                    persisted.extend_from_slice(&tainted);
                    split.persisted.push(path.clone())
                }
                sync.extend(tainted);
                split.sync.push(path)
            }
        }
        for file in files {
            let group = if contains(&remote, file) {
                &mut split.only_there
            } else if contains(&persisted, file) {
                &mut split.stayed
            } else if contains(&ignored, file) {
                &mut split.ignored
            } else if contains(&sync, file) || reply.get("refused").is_some() {
                &mut split.retry
            } else {
                &mut split.proven
            };
            group.push(file.clone());
        }
        Ok(split)
    }
}

pub(super) fn runtime(reply: &Value, files: &[Value], need: &[Vec<JsString>]) -> Vec<Value> {
    let unmade = reply
        .get("unmadeRuntime")
        .and_then(Value::as_array)
        .filter(|paths| paths.iter().all(|v| v.as_js_str().is_some()));
    list(&reply["completedFiles"])
        .iter()
        .filter_map(|file| {
            let requested = &need[files.iter().position(|f| same(f, file))?];
            if requested.is_empty() {
                return None;
            }
            let left = requested
                .iter()
                .filter(|p| unmade.is_none_or(|u| u.iter().any(|v| v.as_js_str() == Some(p))))
                .cloned()
                .collect::<Vec<_>>();
            Some(object! {"testFile"=>file.clone(),"paths"=>left})
        })
        .collect()
}
