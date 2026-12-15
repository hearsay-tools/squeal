use crate::withheld::{items, strings};
use squeal_json::{Value, object};
pub(super) struct Comparison {
    pub commit: String,
    pub ignored: Vec<String>,
    pub remaining: Vec<String>,
    pub export: bool,
}
#[derive(Default)]
pub(super) struct Report {
    pub head: Option<String>,
    pub warnings: Vec<String>,
    pub candidates: Vec<Value>,
    closest: Option<Comparison>,
}
impl Report {
    pub fn consider(&mut self, a: &str, c: Comparison) {
        let n = c.remaining.len();
        self.candidates.push(object!{"against"=>a,"commit"=>&c.commit,"status"=>if n==0{"proven"}else{"differs"},"diffCount"=>n as i64});
        if self
            .closest
            .as_ref()
            .is_none_or(|old| n < old.remaining.len())
        {
            self.closest = Some(c);
        }
    }
    pub fn verdict(mut self) -> Value {
        let c = self.closest.as_ref();
        let proven = c.is_some_and(|c| c.remaining.is_empty());
        let coverage = c.map(|c| {
            if c.export {
                "inputs+export"
            } else {
                "inputs-only"
            }
        });
        if coverage == Some("inputs-only") {
            self.warnings.push("no export for the compared commit: the guard covers declared inputs only; re-include with ! in ci.proof.ignore any path tests read outside inputs".into());
        }
        let diff = c.map(|c| c.remaining.as_slice()).unwrap_or_default();
        object! {
            "format" => "squeal-ci-proof/1",
            "proven" => proven,
            "head" => self.head,
            "matchedCommit" => c.filter(|_| proven).map(|c| &c.commit),
            "comparedCommit" => c.map(|c| &c.commit),
            "guardCoverage" => coverage,
            "ignoredChangedPaths" => c.map(|c| c.ignored.as_slice()).unwrap_or_default(),
            "treeDiffPaths" => &diff[..diff.len().min(100)],
            "diffCount" => diff.len() as i64,
            "candidates" => self.candidates,
            "warnings" => self.warnings,
        }
    }
}
pub(super) fn text(r: &Value) -> String {
    let mut lines = vec![];
    let short = |k: &str| r[k].as_str().and_then(|s| s.get(..8)).unwrap_or("?");
    let coverage = r["guardCoverage"].as_str().unwrap_or_default();
    let plural = |n| if n == 1 { "" } else { "s" };
    if r["proven"].as_bool() == Some(true) {
        let n = items(&r["ignoredChangedPaths"]).len();
        lines.push(format!(
            "Proven: {} has the tree of {} apart from {n} ignored path{} (guard: {coverage}).",
            short("head"),
            short("matchedCommit"),
            plural(n)
        ));
    } else if r["comparedCommit"].is_null() {
        lines.push("Not proven: no --against commit could be compared.".into());
    } else {
        let n = r["diffCount"].as_i64().unwrap_or_default() as usize;
        lines.push(format!(
            "Not proven: {n} path{} differ from the closest commit, {} (guard: {coverage}).",
            plural(n),
            short("comparedCommit")
        ));
        for p in strings(&r["treeDiffPaths"]).iter().take(20) {
            lines.push(format!("  {p}"));
        }
        if n > 20 {
            lines.push(format!("  and {} more (--json lists up to 100)", n - 20));
        }
    }
    for c in items(&r["candidates"]) {
        if let Some(reason) = c["reason"].as_str() {
            lines.push(format!(
                "{}: {}, {reason}",
                c["against"].as_str().unwrap_or_default(),
                c["status"].as_str().unwrap_or_default()
            ));
        }
    }
    format!("{}\n", lines.join("\n"))
}
