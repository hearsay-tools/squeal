use super::*;
pub(super) fn empty() -> Value {
    object! {"end"=>"completed","durationMs"=>0,"completedFiles"=>array![],"results"=>array![],"fileErrors"=>array![],"failure"=>Value::Null}
}
fn not_run(reason: Value, text: String) -> Value {
    let mut out = empty();
    if reason["kind"] != "cancelled" {
        set(&mut out, "end", "crashed")
    }
    set(&mut out, "failure", text);
    set(&mut out, "notRun", reason);
    out
}
pub(super) fn cancelled() -> Value {
    not_run(
        object! {"kind"=>"cancelled"},
        "cancelled while it waited for permits".into(),
    )
}
/// Not run here: the planner decides when these files start here.
pub(super) fn returned(files: &[Value]) -> Value {
    let mut out = empty();
    set(&mut out, "notRun", object! {"kind"=>"cancelled"});
    set(&mut out, "returned", files.to_vec());
    out
}
pub(super) fn refused(t: &str, why: &str) -> Value {
    not_run(
        object! {"kind"=>"remote-refused","remote"=>t,"why"=>why},
        format!("remote {t} refused ({why}); not run here (whenLost \"not-run\")"),
    )
}
pub(super) fn add_reason(report: &mut Value, other: &Value) {
    let mut text = report["failure"].as_js_str().cloned().unwrap_or_default();
    if !text.is_empty() {
        text.push_str("; ")
    }
    text.push_js(other["failure"].as_js_str().unwrap());
    set(report, "failure", text);
    let mut reasons = vec![];
    if let Some(r) = report.get("notRun") {
        if r["kind"] == "several" {
            reasons.extend_from_slice(list(&r["reasons"]))
        } else {
            reasons.push(r.clone())
        }
    }
    let r = other["notRun"].clone();
    set(
        report,
        "notRun",
        if reasons.is_empty() {
            r
        } else {
            reasons.push(r);
            object! {"kind"=>"several","reasons"=>reasons}
        },
    )
}
impl Lane {
    pub(super) fn left(&self, count: usize) {
        let mut s = self.state.lock().unwrap();
        s.not_run += count;
        s.outage |= count > 0;
        drop(s);
        self.tell()
    }
    pub(super) fn instead(
        &self,
        files: &[Value],
        run: &RunRequest,
        error: Option<Error>,
    ) -> Result<Value> {
        if run.interrupted() || self.ending() {
            return Ok(cancelled());
        }
        let full = if error.is_none() {
            self.o
                .slot
                .as_ref()
                .and_then(|s| s.pool_full().ok().flatten())
        } else {
            None
        };
        if self.when_lost() == WhenLost::Local {
            return self.local(files, run, "here");
        }
        self.left(files.len());
        let t = self.target();
        let count = files.len();
        if let Some(full) = full {
            let detail = if full.when_full == crate::pools::WhenFull::Wait {
                ", waiting for lease"
            } else {
                ""
            };
            return Ok(not_run(
                object! {"kind"=>"pool-full","remote"=>t,"pool"=>&full.pool,"counts"=>&full.counts,"whenFull"=>full.when_full.as_str()},
                format!(
                    "remote {t} unreachable: pool {} full {}{detail} (whenFull \"{}\"); not run here",
                    full.pool, full.counts, full.when_full
                ),
            ));
        }
        if let Some(Error::Lost { reason, timed_out }) = error {
            let mut lost = not_run(
                object! {"kind"=>"remote-lost","remote"=>t,"files"=>count as f64,"why"=>&reason,"whenLost"=>"not-run"},
                format!(
                    "remote {t} unreachable during the run of {count} files ({reason}); not run here (whenLost \"not-run\"); waits retry once {t} reconnects or run squeal retry"
                ),
            );
            if timed_out {
                set(&mut lost, "end", "timed-out")
            }
            return Ok(lost);
        }
        if let Some(e) = error {
            return Ok(refused(t, &e.to_string()));
        }
        let report = self.report();
        if report.state == LaneState::Refused {
            return Ok(refused(t, report.reason.as_deref().unwrap_or_default()));
        }
        Ok(not_run(
            object! {"kind"=>"remote-unreachable","remote"=>t},
            format!("remote {t} unreachable; not run here (whenLost \"not-run\")"),
        ))
    }
}
