//! The one runner host in the container: its questions and its cancel.
use super::*;
use squeal_wire::{Call, Cancel, leftovers::VARIABLE};
use std::time::Instant;

pub(super) struct Live {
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

    pub fn report(
        &mut self,
        target: &Target,
        logs: &Path,
        job: &Job,
        mark: &Mark,
    ) -> Result<Value, ClientError> {
        let files = job.files.iter().map(TestFileRef::json).collect();
        let budget = Duration::from_millis(job.timeout).saturating_add(GRACE);
        let mut options = run_options(logs, job)?;
        if let Value::Object(options) = &mut options {
            options.insert("childEnv", object! {VARIABLE=>mark.value()});
        }
        let run = vec![Value::Array(files), options];
        let call = self.client.request(Method::Run, run, budget)?;
        match self.answer(&call, &job.cancel) {
            Err(ClientError::Closed) if self.client.lost().is_none() => (),
            answer => return answer,
        }
        if target.stop.load(Ordering::Acquire) {
            return Err(ClientError::Closed);
        }
        // Cancelled, and the host stays if it says how far it came.
        let stop = self.client.cancel(call.id(), Cancel::Stop, None, GRACE)?;
        let why = Some("stop".into());
        let signal = self.client.cancel(call.id(), Cancel::Signal, why, GRACE)?;
        let end = Instant::now() + GRACE;
        while Instant::now() < end && !target.stop.load(Ordering::Acquire) {
            self.hear();
            if let Some(reply) = call.try_take() {
                return reply;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        drop((stop, signal));
        Err(ClientError::Closed)
    }
}
