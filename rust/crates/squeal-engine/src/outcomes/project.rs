//! `scheduler/records.ts`: file errors expand to known tests which didn't
//! report, not to tests that reported their own verdict before teardown.
use super::{
    report::{Evidence, milliseconds},
    *,
};
use squeal_keys::failure::{SourceLocation, describe_runner_failure, failure_text};
use std::sync::Arc;

pub(super) fn location(v: &Value) -> Option<Option<SourceLocation>> {
    match v.get("location")? {
        Value::Null => Some(None),
        value => Some(Some(SourceLocation::from_json(value)?)),
    }
}

pub(super) fn error(v: &Value) -> Option<()> {
    v["name"].as_js_str()?;
    v["message"].as_js_str()?;
    location(v)?;
    Some(())
}

impl Evidence<'_> {
    pub fn project(
        &self,
        out: &mut FileOutcome,
        previous: &[State],
        roots: &TempRoots,
    ) -> Option<()> {
        if self.skipped && !self.errors.is_empty() {
            return None;
        }
        let mut ran = HashSet::new();
        for r in &self.results {
            let check = &r["check"];
            if check["kind"] != "test" {
                return None;
            }
            let check = Check::Test(check["fullName"].as_js_str()?.clone());
            if !ran.insert(check.clone()) {
                return None;
            }
            let errors = r["errors"].as_array()?;
            errors.iter().try_for_each(error)?;
            let outcome = match r["outcome"].as_str()? {
                "skip" if errors.is_empty() => Outcome::Skip,
                "pass" if !self.skipped && errors.is_empty() => Outcome::Pass,
                "fail" if !self.skipped => Outcome::Fail,
                _ => return None,
            };
            let mut state = State::new(
                check,
                outcome,
                milliseconds(&r["durationMs"])?,
                location(r)?,
            );
            if outcome == Outcome::Fail {
                let location = state.location.clone();
                let text = state.describe(roots, errors)?;
                out.failures
                    .insert(state.check.clone(), Failure { text, location });
            }
            out.states.push(state);
        }
        if self.skipped && previous.iter().any(|s| s.check != Check::File) {
            out.states = previous
                .iter()
                .filter(|s| s.check != Check::File)
                .map(|s| State::new(s.check.clone(), Outcome::Skip, 0., None))
                .collect();
        }
        let duration = self.duration.unwrap_or_default();
        if self.errors.is_empty() {
            // With no fallback test or previous check a module skip is the
            // only evidence. Do not turn it into a lone pass.
            let loaded = if self.skipped && out.states.is_empty() {
                Outcome::Skip
            } else {
                Outcome::Pass
            };
            out.states
                .push(State::new(Check::File, loaded, duration, None));
            return Some(());
        }
        let phase = if ran.is_empty() {
            "load"
        } else {
            "after-tests"
        };
        let mut errors = Vec::new();
        for value in &self.errors {
            error(value)?;
            let mut ordered = value.as_object()?.clone();
            ordered.insert("phase", phase);
            errors.push(Value::Object(ordered));
        }
        let mut file = State::new(Check::File, Outcome::Fail, duration, None);
        let text = file.describe(roots, &errors)?;
        let failure = Failure {
            text,
            location: file.location.clone(),
        };
        for s in previous {
            if s.check != Check::File && !ran.contains(&s.check) {
                out.states.push(State {
                    check: s.check.clone(),
                    duration_ms: Some(0.),
                    ..file.clone()
                });
                out.failures.insert(s.check.clone(), failure.clone());
            }
        }
        out.failures.insert(Check::File, failure);
        out.states.push(file);
        Some(())
    }
}

impl State {
    fn new(
        check: Check,
        outcome: Outcome,
        duration: f64,
        location: Option<SourceLocation>,
    ) -> Self {
        Self {
            check,
            outcome,
            duration_ms: Some(duration),
            location,
            summary: None,
            fingerprint: None,
        }
    }

    fn describe(
        &mut self,
        roots: &TempRoots,
        errors: &[Value],
    ) -> Option<Arc<squeal_keys::failure::FailureText>> {
        let described = describe_runner_failure(roots, errors, self.location.as_ref());
        if let Some(first) = errors.first() {
            self.location = location(first)?.or(self.location.take());
        }
        self.fingerprint = Some(described.fingerprint);
        self.summary = Some(described.summary);
        Some(Arc::new(failure_text(self.summary.as_ref(), errors)?))
    }
}
