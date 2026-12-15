use super::*;
use squeal_json::JsString;
use squeal_remote::{lane::Hooks, remote_key::executed_core_of};

#[derive(Default)]
pub(in crate::assembly) struct Inputs {
    run: JsString,
    files: HashMap<TestFileRef, Proof>,
}
struct Proof {
    declared: Vec<JsString>,
    created: Vec<JsString>,
}
impl Inputs {
    pub(super) fn attach(inputs: &Arc<Mutex<Self>>, hooks: &mut Hooks) {
        let current = inputs.clone();
        hooks.declared_inputs = Arc::new(move |f, id| {
            let current = current.lock().unwrap();
            if &current.run != id {
                return None;
            }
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
                .and_then(|f| current.files.get(&f))
                .map(|p| p.created.clone())
                .unwrap_or_default()
        });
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
        self.run = run.into();
        self.files.clear();
        for f in files {
            let k = index.get(ledger, f).unwrap();
            self.files.insert(
                f.clone(),
                Proof {
                    declared: k.declared.iter().map(resolve).collect::<io::Result<_>>()?,
                    created: k.created.iter().map(resolve).collect::<io::Result<_>>()?,
                },
            );
        }
        Ok(())
    }
}

/// The lane, not the planning offer, knows where each split actually ran.
/// Its local adapter rejects remote tags. Only remove core overrides after
/// checking the machine fields against this selection's environment key.
pub(in crate::assembly) fn provenance(
    report: &mut Value,
    files: &[TestFileRef],
    index: &Index,
) -> io::Result<HashMap<TestFileRef, String>> {
    let mut remotes = HashMap::new();
    for file in files {
        if let Some(core) = executed_core_of(report, &file.json()) {
            let d = &index.projects[&file.project].environment.descriptor;
            if (d.node_version != "native" && core["nodeVersion"] != d.node_version.as_str())
                || core["platform"] != d.platform.as_str()
                || core["arch"] != d.arch.as_str()
            {
                return Err(io::Error::other(format!(
                    "executed machine differs from selection for {file:?}"
                )));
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
