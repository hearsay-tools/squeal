use super::{
    collect::{Collection, File},
    set,
};
use squeal_json::{Object, Value, object};
impl Collection {
    pub fn runs(&self) -> Vec<Value> {
        let mut out = vec![];
        for runner in ["vitest", "node-test"] {
            let files = self
                .files
                .iter()
                .filter(|f| !f.left && f.runner == runner)
                .collect::<Vec<_>>();
            if files.is_empty() {
                continue;
            }
            let paths = |include: fn(&File) -> bool| {
                squeal_keys::js::sorted_unique(files.iter().filter(|f| include(f)).map(|f| &f.path))
            };
            let mut row = object! {"runner"=>runner,"selected"=>paths(|_|true),"completed"=>paths(|f|f.ev.done()),"notFinished"=>paths(|f|!f.ev.done()&&!matches!(f.ev.why.as_deref(),Some("not-prepared"|"in-container")))};
            let not_started = paths(|f| f.ev.waiting);
            if !not_started.is_empty() {
                set(&mut row, "notStarted", not_started)
            }
            set(
                &mut row,
                "failed",
                files
                    .iter()
                    .filter(|f| !f.ev.failures.is_empty())
                    .map(|f| object! {"path"=>&f.path,"tests"=>f.failed()})
                    .collect::<Vec<_>>(),
            );
            if let Some(path) = self.logs.path(runner) {
                set(&mut row, "log", path);
            }
            if files
                .iter()
                .any(|f| matches!(f.ev.from, Some("parts" | "store")))
            {
                set(
                    &mut row,
                    "from",
                    files
                        .iter()
                        .map(|f| (&f.path, f.ev.from.unwrap_or("run")))
                        .collect::<Object>(),
                )
            }
            if runner == "vitest" && !self.refused.is_empty() {
                set(&mut row, "refused", self.refused.clone());
            }
            if runner == "node-test" && !self.containers.is_empty() {
                set(&mut row, "inContainer", &self.containers);
            }
            if runner == "node-test" && !self.prepares.is_empty() {
                set(&mut row, "prepare", &self.prepares)
            }
            let reruns = files
                .iter()
                .filter_map(|f| {
                    f.rerun
                        .map(|outcome| (&f.path, object! {"outcome"=>outcome}))
                })
                .collect::<Object>();
            if !reruns.is_empty() {
                set(&mut row, "storedRerun", reruns)
            }
            if let Some(estimate) = self.estimates.get(runner) {
                set(&mut row, "estimate", estimate.clone());
            }
            let duration = files
                .iter()
                .any(|f| f.ms > 0)
                .then(|| files.iter().map(|f| f.ms).sum::<i64>());
            set(&mut row, "durationMs", duration);
            out.push(row);
        }
        out
    }
}
