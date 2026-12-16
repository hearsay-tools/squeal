//! The lane can finish proof before the engine's disk and revision fences.
//! Keep records in flight, not in SQLite, until the result is publishable.
use super::*;
use squeal_remote::{coverage::SharedRecord, settings::Coverage};
impl Remote {
    pub(super) fn stage_coverage(&self, o: &mut DaemonOptions) {
        let open = o.start_host.clone();
        let enabled = Arc::new(AtomicBool::new(false));
        let mapped = enabled.clone();
        o.start_host = Arc::new(move |opts| {
            let on =
                opts.coverage == Coverage::Remote && opts.policy["coverage"] == Value::Bool(true);
            let host = open(opts)?;
            mapped.store(on, Ordering::Release);
            Ok(host)
        });
        let inputs = self.inputs.clone();
        o.hooks.coverage = Arc::new(move |id, file, record| {
            if !enabled.load(Ordering::Acquire) {
                return;
            }
            let (Some(project), Some(path)) = (file.project.as_str(), file.path.as_str()) else {
                return;
            };
            let f = TestFileRef::new(project, path);
            let mut current = inputs.lock().unwrap();
            if let Some(current) = current
                .runs
                .get_mut(id)
                .filter(|s| s.files.contains_key(&f))
            {
                current.coverage.insert(f, Arc::new(record));
            }
        });
    }
}
impl WorktreeEngine {
    /// From the pending run only. A refusal or local retry carries no mapped data.
    pub fn pending_coverage(&self) -> Vec<(String, Arc<SharedRecord>)> {
        let Some(run) = self.pending_run() else {
            return vec![];
        };
        let current = self.remote.inputs.lock().unwrap();
        let Some(current) = current
            .runs
            .get(&squeal_json::JsString::from(run.batch.run.run_id.as_str()))
        else {
            return vec![];
        };
        run.batch
            .files
            .iter()
            .filter_map(|f| {
                f.remote.as_ref()?;
                let key = if f.decision == crate::outcomes::Decision::Accepted {
                    &f.key
                } else {
                    &f.other.as_ref()?.0
                };
                Some((key.clone(), current.coverage.get(&f.file)?.clone()))
            })
            .collect()
    }
}
