use super::*;
use squeal_json::JsString;
use squeal_remote::{lane::Hooks, remote_key::executed_core_of};

impl host::Routed {
    /// A prepared host has received none of discovery's invalidations. Even
    /// the first ledger pass need not describe edits since it read the tree.
    /// Compare both directions, using only the names the sync carries.
    pub(in crate::assembly) fn activate(
        &self,
        listing: &Listing,
        ledger: &Ledger,
    ) -> std::task::Poll<bool> {
        use crate::revision::Content;
        self.runner.activate(|mut sent| {
            listing.members().all(|id| {
                let Some(name) = ledger.paths().resolve(id) else {
                    return false;
                };
                // The wire cannot carry a non-UTF-8 Git name.
                let Ok(path) = str::from_utf8(name) else {
                    return true;
                };
                if listing.outside(id) {
                    sent.remove(path);
                    return true;
                }
                match ledger.hash(id) {
                    Content::Absent => true,
                    Content::Unknown => false,
                    Content::Present(hash) => sent
                        .remove(path)
                        .is_some_and(|(blob, mode)| blob == hash && mode == listing.mode(id)),
                }
            }) && sent.is_empty()
        })
    }
}

#[derive(Default)]
pub(in crate::assembly) struct Inputs {
    pub(super) runs: HashMap<JsString, Selected>,
}

pub(super) struct Selected {
    pub(super) coverage: HashMap<TestFileRef, Arc<squeal_remote::coverage::SharedRecord>>,
    pub(super) files: HashMap<TestFileRef, Proof>,
}
#[derive(Clone)]
pub(super) struct Proof {
    machine: MachineCore,
    known: HashSet<JsString>,
    excluded: HashSet<JsString>,
    declared: Vec<JsString>,
    created: Vec<JsString>,
}
impl Inputs {
    pub(super) fn attach(inputs: &Arc<Mutex<Self>>, hooks: &mut Hooks, env: Arc<WorktreeEnv>) {
        let current = inputs.clone();
        hooks.proven_observed =
            Arc::new(move |rows| Self::kept(&current, &env, rows, None).map_err(Into::into));
        let current = inputs.clone();
        hooks.declared_inputs = Arc::new(move |f, id| {
            let current = current.lock().unwrap();
            let current = current.runs.get(id)?;
            Some(
                current
                    .files
                    .get(&TestFileRef::from_json(f)?)?
                    .declared
                    .clone(),
            )
        });
        let current = inputs.clone();
        hooks.created_by_run = Arc::new(move |f| {
            let current = current.lock().unwrap();
            TestFileRef::from_json(f)
                .and_then(|f| current.unique(&f))
                .map(|p| p.created.clone())
                .unwrap_or_default()
        });
    }
    // Hooks without a run id cannot attest two different selections of a
    // re-keyed file. Never borrow the sibling's proof in that case.
    fn unique(&self, file: &TestFileRef) -> Option<&Proof> {
        let mut proofs = self.runs.values().filter_map(|s| s.files.get(file));
        let proof = proofs.next()?;
        proofs.next().is_none().then_some(proof)
    }
    pub(in crate::assembly) fn release(&mut self, run: &str) {
        self.runs.remove(&JsString::from(run));
    }
    pub(in crate::assembly) fn select(
        &mut self,
        run: &str,
        files: &[TestFileRef],
        index: &Index,
        ledger: &Ledger,
    ) -> io::Result<()> {
        let resolve = |&id: &PathId| -> io::Result<JsString> {
            Ok(str::from_utf8(ledger.paths().require(id)?)
                .map_err(io::Error::other)?
                .into())
        };
        let mut selected = Selected {
            coverage: HashMap::new(),
            files: HashMap::new(),
        };
        for f in files {
            let k = index.get(ledger, f).unwrap();
            let d = &index.projects[&f.project].environment.descriptor;
            selected.files.insert(
                f.clone(),
                Proof {
                    machine: MachineCore {
                        node_version: d.node_version.clone(),
                        platform: d.platform.clone(),
                        arch: d.arch.clone(),
                    },
                    known: k.inputs.iter().map(resolve).collect::<io::Result<_>>()?,
                    excluded: k.excluded.iter().map(resolve).collect::<io::Result<_>>()?,
                    declared: k.declared.iter().map(resolve).collect::<io::Result<_>>()?,
                    created: k.created.iter().map(resolve).collect::<io::Result<_>>()?,
                },
            );
        }
        self.runs.insert(run.into(), selected);
        Ok(())
    }
}

/// The lane, not the planning offer, knows where each split actually ran.
/// Its local adapter rejects remote tags. Only remove core overrides after
/// checking the machine fields against this selection's environment key.
pub(in crate::assembly) fn provenance(
    report: &mut Value,
    inputs: &Inputs,
    run: &str,
    others: &mut crate::keying::Others,
) -> io::Result<HashMap<TestFileRef, String>> {
    let mut remotes = HashMap::new();
    for (file, proof) in &inputs.runs[&JsString::from(run)].files {
        if let Some(core) = executed_core_of(report, &file.json()) {
            let d = &proof.machine;
            if (d.node_version != "native" && core["nodeVersion"] != d.node_version.as_str())
                || core["platform"] != d.platform.as_str()
                || core["arch"] != d.arch.as_str()
            {
                let actual = MachineCore {
                    node_version: if d.node_version == "native" {
                        "native"
                    } else {
                        core["nodeVersion"].as_str().unwrap_or_default()
                    }
                    .into(),
                    platform: core["platform"].as_str().unwrap_or_default().into(),
                    arch: core["arch"].as_str().unwrap_or_default().into(),
                };
                others.insert(
                    file.clone(),
                    crate::keying::OtherMachine { actual, key: None },
                );
            }
        }
        let name = if let Some(rows) = report.get("fileRemotes") {
            rows.as_array()
                .and_then(|rows| {
                    rows.iter()
                        .find(|r| TestFileRef::from_json(&r["testFile"]).as_ref() == Some(file))
                })
                .map(|r| &r["remote"])
        } else {
            report.get("remote")
        };
        if let Some(name) = name.and_then(Value::as_str).filter(|s| !s.is_empty()) {
            remotes.insert(file.clone(), name.into());
        }
    }
    if report.get("executedCore").is_some() || report.get("fileCores").is_some() {
        *report = Value::Object(
            report
                .as_object()
                .unwrap()
                .iter()
                .filter(|(k, _)| *k != "executedCore" && *k != "fileCores")
                .map(|(k, v)| (k, v.clone()))
                .collect(),
        );
    }
    Ok(remotes)
}

impl Inputs {
    // Lane proof receives just the differences. Apply the same selection to
    // the whole observation before growth, still on the adapter worker.
    pub(in crate::assembly) fn filtered(
        current: &Mutex<Self>,
        env: &WorktreeEnv,
        mut report: Value,
        run: &JsString,
    ) -> io::Result<Value> {
        if let Some(rows) = report.get("observed").and_then(Value::as_array)
            && !rows.is_empty()
        {
            let mut rows = rows.clone();
            let kept = Self::kept(current, env, &rows, Some(run))?;
            for (row, paths) in rows.iter_mut().zip(kept) {
                if let Value::Object(o) = row {
                    o.insert("paths", paths);
                }
            }
            if let Value::Object(o) = &mut report {
                o.insert("observed", rows);
            }
        }
        Ok(report)
    }
    /// The paths of each row that stay evidence. Git here is asked once for all
    /// rows, since its list can be that of the whole tree (032-1288).
    fn kept(
        current: &Mutex<Self>,
        env: &WorktreeEnv,
        rows: &[Value],
        run: Option<&JsString>,
    ) -> io::Result<Vec<Vec<JsString>>> {
        let rows = rows.iter().map(|o| Self::read_there(current, o, run));
        let mut rows = rows.collect::<io::Result<Vec<_>>>()?;
        let mut fresh: Vec<_> = rows.iter().flat_map(|r| &r.fresh).cloned().collect();
        fresh.sort_unstable();
        fresh.dedup();
        if !fresh.is_empty() {
            let tracked = squeal_remote::tree::tree_paths_for(env, &fresh)?;
            let tracked = tracked.into_iter().collect::<HashSet<_>>();
            let mut input = Vec::new();
            for p in fresh.iter().filter(|p| !tracked.contains(*p)) {
                input.extend_from_slice(b"./");
                input.extend_from_slice(p.as_str().unwrap().as_bytes());
                input.push(0);
            }
            let vars = env.vars().clone().into_iter().collect::<Vec<_>>();
            let raw = squeal_wire::tree::Tree {
                root: env.root(),
                temp_dir: env.temp(),
                git: env.git(),
                env: &vars,
                timeout: Duration::from_secs(10),
            }
            .raw_ignored(&input)?;
            let ignored = raw
                .split(|&b| b == 0)
                .filter_map(|s| s.strip_prefix(b"./"))
                .collect::<HashSet<_>>();
            for row in &mut rows {
                // What one test wrote can be an input of another.
                let own = &row.fresh;
                row.paths.retain(|p| {
                    !(own.contains(p) && ignored.contains(p.as_str().unwrap().as_bytes()))
                });
            }
        }
        Ok(rows.into_iter().map(|row| row.paths).collect())
    }
    fn read_there(current: &Mutex<Self>, o: &Value, run: Option<&JsString>) -> io::Result<Row> {
        let invalid = || io::Error::other("invalid observed inputs");
        let file = TestFileRef::from_json(&o["testFile"]).ok_or_else(invalid)?;
        let proof = {
            let inputs = current.lock().unwrap();
            match run {
                Some(id) => inputs.runs.get(id).and_then(|s| s.files.get(&file)),
                None => inputs.unique(&file),
            }
            .cloned()
            .ok_or_else(invalid)?
        };
        let written = o["written"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect::<HashSet<_>>();
        let mut row = Row::default();
        for p in o["paths"].as_array().ok_or_else(invalid)? {
            let path = p.as_str().ok_or_else(invalid)?;
            let name = p.as_js_str().unwrap();
            if proof.excluded.contains(name) {
                continue;
            }
            if !proof.known.contains(name)
                && path
                    .match_indices('/')
                    .any(|(i, _)| i > 0 && written.contains(&path[..i]))
            {
                crate::paths::validate(path.as_bytes())?;
                row.fresh.insert(name.clone());
            }
            row.paths.push(name.clone());
        }
        Ok(row)
    }
}

/// What one test read there. `fresh` lies in a folder that its run wrote and
/// was no input before, so it is the run's own product if Git ignores it here.
#[derive(Default)]
struct Row {
    paths: Vec<JsString>,
    fresh: HashSet<JsString>,
}
