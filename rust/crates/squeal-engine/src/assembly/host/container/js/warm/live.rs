//! The one runner host in the container: its questions and its cancel.
use super::*;
use squeal_wire::{Cancel, leftovers::VARIABLE};
use std::time::Instant;

pub(super) struct Live {
    /// Another one for each host.
    pub number: u32,
    pub client: Client,
    pub ready: Ready,
    /// The project's directory and its packages before this host started.
    pub root: String,
    pub install: Option<String>,
    /// No listing of it lacks files that no reason explains.
    pub whole: bool,
}

impl Live {
    pub fn hear(&mut self) {
        while let Ok(event) = self.client.events().try_recv() {
            if let Event::Values(values) = event {
                self.whole = values.left_out().is_some();
            }
        }
    }
    pub fn answer(&mut self, call: &Call, stop: &AtomicBool) -> Result<Value, ClientError> {
        loop {
            self.hear();
            if let Some(reply) = call.try_take() {
                self.hear();
                return reply;
            }
            if stop.load(Ordering::Acquire) {
                return Err(ClientError::Closed);
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Starts a run, beside the others that this host has.
    pub fn run(&mut self, logs: &Path, job: &Job, mark: &Mark) -> Result<Call, ClientError> {
        let files = job.files.iter().map(TestFileRef::json).collect();
        let budget = Duration::from_millis(job.timeout).saturating_add(GRACE);
        let mut options = run_options(logs, job)?;
        if let Value::Object(options) = &mut options {
            options.insert("childEnv", object! {VARIABLE=>mark.value()});
        }
        let run = vec![Value::Array(files), options];
        self.client.request(Method::Run, run, budget)
    }

    /// What the host says of a run by now. A cancelled one has a while for it.
    pub fn said(
        &mut self,
        asked: &mut Asked,
        target: &Target,
        job: &Job,
    ) -> Option<Result<Value, ClientError>> {
        self.hear();
        if let Some(reply) = asked.call.try_take() {
            self.hear();
            return Some(reply);
        }
        if target.stop.load(Ordering::Acquire) {
            return Some(Err(ClientError::Closed));
        }
        match &asked.cut {
            None if job.cancel.load(Ordering::Acquire) => match self.cut(asked.call.id()) {
                Ok(cut) => asked.cut = Some(cut),
                Err(e) => return Some(Err(e)),
            },
            Some((end, _)) if *end <= Instant::now() => return Some(Err(ClientError::Closed)),
            _ => (),
        }
        None
    }

    /// Cancelled, and the host stays if it says how far the run came.
    fn cut(&mut self, run: i64) -> Result<(Instant, [Call; 2]), ClientError> {
        let stop = self.client.cancel(run, Cancel::Stop, None, GRACE)?;
        let why = Some("stop".into());
        let signal = self.client.cancel(run, Cancel::Signal, why, GRACE)?;
        Ok((Instant::now() + GRACE, [stop, signal]))
    }
}
