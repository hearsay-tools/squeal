//! Adapt host evidence, not verdicts. Outcomes still owns projection, the
//! fingerprint, re-observation, completion certificates and the writer barrier.
use super::*;
use squeal_hosts::{
    process::command::HostOutcome,
    pytest::run::{FileReport, Outcome, RunEnd, RunReport},
};
use squeal_json::JsString;

#[derive(Default)]
pub(super) struct Report {
    completed: Vec<Value>,
    results: Vec<Value>,
    errors: Vec<Value>,
    durations: Vec<Value>,
    observed: Vec<Value>,
    environment: Vec<Value>,
    skipped: Vec<Value>,
    focused: Vec<Value>,
    duration: f64,
    end: RunEnd,
    failure: Option<JsString>,
}
impl Report {
    fn completed(&mut self, file: &TestFileRef, duration: f64) {
        self.completed.push(file.json());
        self.durations
            .push(object! {"testFile"=>file.json(),"durationMs"=>duration});
    }
    pub fn command(
        &mut self,
        file: &TestFileRef,
        outcome: HostOutcome,
        expired: bool,
        cancelled: bool,
        elapsed: Duration,
    ) {
        let ms = elapsed.as_secs_f64() * 1000.;
        self.duration += ms;
        let (outcome, errors) = match outcome {
            HostOutcome::Error(e) => {
                self.failure = Some(e.described.summary);
                self.end = if expired {
                    RunEnd::TimedOut
                } else if cancelled {
                    RunEnd::Completed
                } else {
                    RunEnd::Crashed
                };
                return;
            }
            HostOutcome::Pass => ("pass", vec![]),
            HostOutcome::Fail(e) => {
                let errors = e
                    .errors
                    .into_iter()
                    .map(|error| {
                        let mut fields = error.as_object().unwrap().clone();
                        fields.insert("location", Value::Null);
                        Value::Object(fields)
                    })
                    .collect();
                ("fail", errors)
            }
        };
        self.completed(file, ms);
        self.results.push(object! {
            "check"=>object! {
                "kind"=>"test","project"=>&file.project,"testPath"=>&file.path,"fullName"=>"command"
            },
            "outcome"=>outcome,"durationMs"=>ms,"location"=>Value::Null,"errors"=>errors
        });
    }
    pub fn rekey(files: &[TestFileRef], reason: String) -> Value {
        let withheld = files.iter().map(TestFileRef::json).collect::<Vec<_>>();
        object! {
            "end"=>"completed","durationMs"=>0_i64,"failure"=>reason,
            "completedFiles"=>squeal_json::array![],"withheld"=>withheld,
            "fileErrors"=>squeal_json::array![],"results"=>squeal_json::array![]
        }
    }
    pub fn interrupted(end: RunEnd, failure: String) -> Self {
        Self {
            end,
            failure: Some(failure.into()),
            ..Self::default()
        }
    }
    pub fn pytest(r: RunReport) -> Self {
        let mut report = Self {
            end: r.end,
            failure: r.failure.map(Into::into),
            ..Self::default()
        };
        // An unassigned failure cannot certify even an apparently complete stream.
        if report.failure.is_some() && !r.ended_early {
            if report.end != RunEnd::TimedOut {
                report.end = RunEnd::Crashed;
            }
            report.duration = r.duration_ms as f64;
            return report;
        }
        report.files(&r.project, r.session, r.completed, r.duration_ms as f64);
        report
    }
    pub fn files(
        &mut self,
        project: &str,
        session: Vec<String>,
        completed: Vec<FileReport>,
        ms: f64,
    ) {
        self.duration = ms;
        if !session.is_empty() {
            self.environment
                .push(object! {"project"=>project,"paths"=>session});
        }
        for f in completed {
            let file = TestFileRef::new(project, &f.path);
            if f.empty_collection
                || !f.results.is_empty()
                || f.file_error.is_some()
                || f.skipped.is_some()
                || f.focused.is_some()
            {
                self.completed(&file, f.duration_ms as f64);
            }
            if let Some(o) = f.observed {
                self.observed.push(object! {
                    "testFile"=>file.json(),"paths"=>o.paths,"direct"=>o.direct,
                    "directories"=>Vec::<String>::new(),"written"=>o.written
                });
            }
            if let Some(e) = f.file_error {
                self.errors
                    .push(object! {"testFile"=>file.json(),"errors"=>e.errors});
            }
            if let Some(reason) = f.skipped {
                self.skipped
                    .push(object! {"testFile"=>file.json(),"reason"=>reason});
            }
            if f.focused.is_some() {
                self.focused.push(object! {"testFile"=>file.json()});
            }
            for result in f.results {
                let location = result
                    .location
                    .map(|l| object! {"path"=>l.path,"line"=>l.line,"column"=>l.column});
                let outcome = match result.outcome {
                    Outcome::Pass => "pass",
                    Outcome::Fail => "fail",
                    Outcome::Skip => "skip",
                };
                self.results.push(object! {
                    "check"=>object! {
                        "kind"=>"test","project"=>project,"testPath"=>&f.path,"fullName"=>result.full_name
                    },
                    "outcome"=>outcome,"durationMs"=>result.duration_ms,
                    "location"=>location,"errors"=>result.errors
                });
            }
        }
    }
    pub fn finish(self) -> Value {
        let end = match self.end {
            RunEnd::Completed => "completed",
            RunEnd::TimedOut => "timed-out",
            RunEnd::Crashed => "crashed",
        };
        object! {
            "end"=>end,"durationMs"=>self.duration,"failure"=>self.failure,
            "completedFiles"=>self.completed,"results"=>self.results,
            "fileErrors"=>self.errors,"fileDurations"=>self.durations,
            "observed"=>self.observed,"environmentObserved"=>self.environment,
            "skippedFiles"=>self.skipped,"focused"=>self.focused
        }
    }
}
