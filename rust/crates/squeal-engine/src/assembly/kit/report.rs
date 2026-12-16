use super::*;
use squeal_json::JsString;

/// The exact raw reply and the separately acknowledged writer batch. No
/// reply means host loss, not an incomplete file or a successful cut.
pub struct KitRun {
    pub raw: Option<Value>,
    pub committed: ResultBatch,
    pub learned: Option<Value>,
    pub delivered: Option<CancelCause>,
}

#[derive(Debug)]
pub struct KitFile<'a> {
    pub completed: bool,
    pub file_error: bool,
    pub results: Vec<KitCheck<'a>>,
    /// Only this invocation's `observed.paths`, never the accumulated union.
    pub observed: Vec<&'a str>,
    pub direct: Vec<&'a str>,
    pub environment_observed: Vec<&'a str>,
}
#[derive(Debug)]
pub struct KitCheck<'a> {
    pub full_name: &'a JsString,
    pub outcome: &'a str,
}

fn paths(value: &Value) -> Option<Vec<&str>> {
    value.as_array()?.iter().map(Value::as_str).collect()
}

impl KitRun {
    pub fn end(&self) -> Option<&str> {
        self.raw.as_ref()?["end"].as_str()
    }

    /// Resolve by both project and path, including every dispatched but
    /// incomplete file. None for a missing/malformed reply or unrequested file.
    pub fn file(&self, file: &TestFileRef) -> Option<KitFile<'_>> {
        let report = self.raw.as_ref()?;
        if !self.committed.files.iter().any(|f| f.file == *file) {
            return None;
        }
        let same =
            |v: &Value| v["project"] == file.project.as_str() && v["path"] == file.path.as_str();
        let completed = report["completedFiles"].as_array()?.iter().any(same);
        let file_error = report["fileErrors"]
            .as_array()?
            .iter()
            .any(|r| same(&r["testFile"]));
        let mut results = vec![];
        for r in report["results"].as_array()? {
            let check = &r["check"];
            if check["kind"] == "test"
                && check["project"] == file.project.as_str()
                && check["testPath"] == file.path.as_str()
            {
                results.push(KitCheck {
                    full_name: check["fullName"].as_js_str()?,
                    outcome: r["outcome"].as_str()?,
                });
            }
        }
        let mut raw = KitFile {
            completed,
            file_error,
            results,
            observed: vec![],
            direct: vec![],
            environment_observed: vec![],
        };
        for row in report["observed"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|r| same(&r["testFile"]))
        {
            raw.observed.extend(paths(&row["paths"])?);
            if let Some(direct) = row.get("direct") {
                raw.direct.extend(paths(direct)?);
            }
        }
        for row in report["environmentObserved"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|r| r["project"] == file.project.as_str())
        {
            raw.environment_observed.extend(paths(&row["paths"])?);
        }
        Some(raw)
    }
}
