//! Decode completed files, not process exits. Both commands use the same staged failures.
use super::list;
use squeal_code_pass::store::CoverageRecord;
use squeal_json::{Value, object};
use squeal_store::repos::TestFileRef;
#[derive(Default)]
pub struct Evidence {
    pub end: &'static str,
    pub why: Option<String>,
    pub from: Option<&'static str>,
    pub failures: Vec<Value>,
    pub skipped: bool,
    pub record: Option<CoverageRecord>,
    pub runs: i64,
    pub waiting: bool,
    pub log: Option<std::path::PathBuf>,
}
impl Evidence {
    pub fn unknown(reason: impl Into<String>) -> Self {
        Self {
            end: "unknown",
            why: Some(reason.into()),
            ..Self::default()
        }
    }
    pub fn done(&self) -> bool {
        matches!(self.end, "pass" | "fail")
    }
    pub(super) fn report(report: &Value, file: &TestFileRef) -> Self {
        let mut out = Self {
            from: Some("run"),
            runs: 1,
            ..Self::default()
        };
        if !list(&report["completedFiles"])
            .iter()
            .any(|r| TestFileRef::from_json(r).as_ref() == Some(file))
        {
            if report["end"] == "timed-out" {
                out.end = "timeout"
            } else {
                out.end = "unknown";
                out.why = Some(
                    report["failure"]
                        .as_str()
                        .unwrap_or("the file did not finish")
                        .into(),
                )
            }
            return out;
        }
        for failure in list(&report["fileErrors"]) {
            if TestFileRef::from_json(&failure["testFile"]).as_ref() == Some(file) {
                out.failures.push(
                    object! {"test"=>"(file-level error)","errors"=>failure["errors"].clone()},
                );
            }
        }
        for r in list(&report["results"]) {
            let check = &r["check"];
            if check["project"] != file.project.as_str() || check["testPath"] != file.path.as_str()
            {
                continue;
            }
            out.skipped |= r["outcome"] == "skip";
            if r["outcome"] == "fail" {
                out.failures
                    .push(object! {"test"=>check["fullName"].clone(),"errors"=>r["errors"].clone()})
            }
        }
        out.end = if out.failures.is_empty() {
            "pass"
        } else {
            "fail"
        };
        out
    }
}
