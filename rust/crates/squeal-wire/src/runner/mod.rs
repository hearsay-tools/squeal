//! Local RunnerAdapter calls (032-50). One session per host, not per run.
//! All calls except launch and close submit without waiting for a reply.
mod observations;
mod pending;
mod run;
mod shared;

pub use observations::{
    Affected, Closure, Environment, Invalidation, ModuleGlobs, WalkSettings, affected, closure,
    environment_entry, environments, files, invalidation,
};
pub use pending::Pending;
pub use run::{CancelCause, CancelDelivery};
pub use shared::{FileImports, Shared};

use crate::{
    Client, ClientError, Event, HostRunner, HostStarted, HostValues, Launch, Member, Method,
    Notice, Ring, WireError,
};
use squeal_json::{Value, object};
use squeal_store::repos::TestFileRef;
use std::collections::HashMap;
use std::os::fd::BorrowedFd;
use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

pub struct Session {
    client: Client,
    values: HostValues,
    shared: Shared,
    /// For an owner that numbers its edits: what this host has answered to, by
    /// path. It goes with the session, as the host's own knowledge does.
    pub heard: HashMap<String, u64>,
}

impl From<Client> for Session {
    fn from(client: Client) -> Self {
        let values = client.started().values.clone();
        Self {
            client,
            values,
            shared: Shared::default(),
            heard: HashMap::new(),
        }
    }
}

impl Session {
    /// `options` and `policy` are the protocol's HostAdapterOptions and HostPolicy.
    pub fn start(
        launch: Launch,
        runner: HostRunner,
        options: Value,
        policy: Value,
        timeout: Duration,
    ) -> Result<Self, ClientError> {
        Client::start(launch, runner, options, policy, timeout).map(Self::from)
    }

    /// Verified handshake. Use `host`, not the test project's runnerVersion, for D14.
    pub fn started(&self) -> &HostStarted {
        self.client.started()
    }

    pub fn lost(&self) -> Option<&ClientError> {
        self.client.lost()
    }
    /// See `Client::on_answer`.
    pub fn on_answer(&self, ring: Ring) {
        self.client.on_answer(ring);
    }
    /// Readable once `lost` answers.
    pub fn ended(&self) -> BorrowedFd<'_> {
        self.client.ended()
    }

    /// Latest values as of the last drained event, initially the start reply's.
    pub fn values(&self) -> &HostValues {
        &self.values
    }

    fn take(&mut self, event: Event) -> Event {
        if let Event::Values(values) = &event {
            self.values = values.clone();
        }
        event
    }

    /// Pop one event. None means no queued event; check lost() for idle host loss.
    pub fn try_event(&mut self) -> Option<Event> {
        self.client
            .events()
            .try_recv()
            .ok()
            .map(|event| self.take(event))
    }

    pub fn event_timeout(&mut self, timeout: Duration) -> Result<Event, RecvTimeoutError> {
        self.client
            .events()
            .recv_timeout(timeout)
            .map(|event| self.take(event))
    }

    /// Send before the first request with changed policy, in submission order.
    pub fn policy(&self, policy: Value) -> Result<(), ClientError> {
        policy.as_object().ok_or(WireError::Invalid("policy"))?;
        self.client.notice(Notice::Policy(policy))
    }

    pub fn test_files(
        &mut self,
        timeout: Duration,
    ) -> Result<Pending<Vec<TestFileRef>>, ClientError> {
        let call = self.client.request(Method::TestFiles, vec![], timeout)?;
        Ok(Pending::new(call, |v| observations::files(&v)))
    }

    pub fn environment(
        &mut self,
        timeout: Duration,
    ) -> Result<Pending<Vec<Environment>>, ClientError> {
        let call = self.client.request(Method::Environment, vec![], timeout)?;
        let shared = self.shared.clone();
        Ok(Pending::new(call, move |v| {
            observations::environments(v, &shared)
        }))
    }

    pub fn closure(
        &mut self,
        file: &TestFileRef,
        timeout: Duration,
    ) -> Result<Pending<Closure>, ClientError> {
        let call = self
            .client
            .request(Method::Closure, vec![file.json()], timeout)?;
        let (file, shared) = (file.clone(), self.shared.clone());
        Ok(Pending::new(call, move |v| {
            observations::closure(v, file, &shared)
        }))
    }

    pub fn enumerate(
        &mut self,
        file: &TestFileRef,
        timeout: Duration,
    ) -> Result<Pending<Vec<Value>>, ClientError> {
        let call = self
            .client
            .request(Method::Enumerate, vec![file.json()], timeout)?;
        Ok(Pending::new(call, records))
    }

    pub fn affected(
        &mut self,
        paths: &[String],
        timeout: Duration,
    ) -> Result<Pending<Affected>, ClientError> {
        let call = self
            .client
            .request(Method::Affected, vec![paths.into()], timeout)?;
        Ok(Pending::new(call, observations::affected))
    }

    pub fn invalidate(
        &mut self,
        paths: &[InvalidatedPath],
        timeout: Duration,
    ) -> Result<Pending<Invalidation>, ClientError> {
        let paths = Value::Array(paths.iter().map(InvalidatedPath::json).collect());
        let call = self
            .client
            .request(Method::Invalidate, vec![paths], timeout)?;
        Ok(Pending::new(call, observations::invalidation))
    }

    /// None means the host did not advertise this member.
    pub fn recheck(
        &mut self,
        timeout: Duration,
    ) -> Result<Option<Pending<Invalidation>>, ClientError> {
        if !self.started().adapter.members.contains(&Member::Recheck) {
            return Ok(None);
        }
        let call = self.client.request(Method::Recheck, vec![], timeout)?;
        Ok(Some(Pending::new(call, observations::invalidation)))
    }

    pub fn global_setups(
        &mut self,
        timeout: Duration,
    ) -> Result<Option<Pending<Vec<Value>>>, ClientError> {
        if !self
            .started()
            .adapter
            .members
            .contains(&Member::GlobalSetups)
        {
            return Ok(None);
        }
        let call = self.client.request(Method::GlobalSetups, vec![], timeout)?;
        Ok(Some(Pending::new(call, records)))
    }

    pub fn close(self, timeout: Duration) -> Result<(), ClientError> {
        self.client.close(timeout)
    }

    /// A clean exit can leave a child to report in the worktree log.
    pub fn shutdown(self, budget: Duration) -> Result<Option<String>, ClientError> {
        self.client.shutdown(budget)
    }
}

fn records(value: Value) -> Result<Vec<Value>, WireError> {
    match value {
        Value::Array(items) if items.iter().all(|v| v.as_object().is_some()) => Ok(items),
        _ => Err(WireError::Invalid("runner records")),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Add,
    Change,
    Delete,
    Touch,
    NamedTouch,
}

#[derive(Clone, Debug)]
pub struct InvalidatedPath {
    pub path: String,
    pub kind: Change,
}

impl InvalidatedPath {
    pub fn json(&self) -> Value {
        let kind = match self.kind {
            Change::Add => "add",
            Change::Change => "change",
            Change::Delete => "delete",
            Change::Touch => "touch",
            Change::NamedTouch => {
                return object! {"path" => &self.path, "kind" => "touch", "named" => true};
            }
        };
        object! {"path" => &self.path, "kind" => kind}
    }
}
