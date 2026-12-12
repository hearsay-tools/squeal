//! `containers` and `containerBlock` cases (`containers-cases.ts`): `docker ps` is the case's
//! stdout (`null`: the run failed) and signal 0 answers by the case's `signals`, as the
//! golden's fake `process.kill` does.

use std::cell::RefCell;

use squeal_json::{JsString, Value};
use squeal_ps::model::containers::{
    PsContainer, SignalRefusal, container_block, list_managed_containers, pid_alive,
};

use super::read;
use crate::common::{num, number_at, obj, opt};

/// The case's `signals`: pids that answer, that refuse with `EPERM`, and with another code.
pub struct Signals {
    live: Vec<f64>,
    eperm: Vec<f64>,
    other: Vec<f64>,
    /// Each pid a signal went to, in order.
    pub sent: RefCell<Vec<f64>>,
}

fn pids(v: &Value, at: &str) -> Vec<f64> {
    v.as_array()
        .unwrap_or_else(|| panic!("{at}: not a list: {v:?}"))
        .iter()
        .enumerate()
        .map(|(i, n)| number_at(n, &format!("{at}[{i}]")))
        .collect()
}

impl Signals {
    pub fn of(v: &Value, at: &str) -> Self {
        let list = |key: &str| {
            let item = read::field(v, key, at);
            pids(item, &format!("{at}.{key}"))
        };
        Self {
            live: list("live"),
            eperm: list("eperm"),
            other: list("other"),
            sent: RefCell::new(Vec::new()),
        }
    }

    /// Signal 0 to `pid`, by the case's lists; any other pid is `ESRCH`.
    pub fn send(&self, pid: i32) -> Result<(), SignalRefusal> {
        let pid = f64::from(pid);
        self.sent.borrow_mut().push(pid);
        if self.live.contains(&pid) {
            Ok(())
        } else if self.eperm.contains(&pid) {
            Err(SignalRefusal::NotPermitted)
        } else if self.other.contains(&pid) {
            Err(SignalRefusal::Other)
        } else {
            Err(SignalRefusal::NoProcess)
        }
    }

    pub fn sent_json(&self) -> Value {
        Value::Array(self.sent.borrow().iter().copied().map(num).collect())
    }
}

fn text(v: &Value, key: &str, at: &str) -> String {
    match v.get(key) {
        Some(Value::String(s)) => s
            .as_str()
            .unwrap_or_else(|| panic!("{at}.{key}: a lone surrogate"))
            .to_owned(),
        other => panic!("{at}.{key}: not text: {other:?}"),
    }
}

fn container_json(c: &PsContainer) -> Value {
    obj([
        ("id", Value::from(&c.id)),
        ("name", Value::from(&c.name)),
        ("state", Value::from(&c.state)),
        ("worktree", Value::from(&c.worktree)),
        ("target", Value::from(&c.target)),
        ("image", Value::from(&c.image)),
        ("pid", opt(c.pid)),
        ("ownerAlive", Value::Bool(c.owner_alive)),
    ])
}

/// A `PsContainer` of the golden's input, every field checked.
fn container_of(v: &Value, at: &str) -> PsContainer {
    read::object(v, at);
    let id = match v.get("id") {
        Some(Value::String(s)) => s.clone(),
        other => panic!("{at}.id: not text: {other:?}"),
    };
    let pid = match v.get("pid") {
        Some(Value::Null) => None,
        Some(n) => Some(number_at(n, &format!("{at}.pid"))),
        None => panic!("{at}.pid: missing"),
    };
    let owner_alive = match v.get("ownerAlive") {
        Some(Value::Bool(b)) => *b,
        other => panic!("{at}.ownerAlive: not a boolean: {other:?}"),
    };
    assert_eq!(
        v.as_object().map(|o| o.len()),
        Some(8),
        "{at}: eight fields"
    );
    PsContainer {
        id,
        name: text(v, "name", at),
        state: text(v, "state", at),
        worktree: text(v, "worktree", at),
        target: text(v, "target", at),
        image: text(v, "image", at),
        pid,
        owner_alive,
    }
}

fn containers_case(input: &Value) -> Value {
    read::object(input, "input");
    let stdout = match input.get("stdout") {
        Some(Value::Null) => None,
        Some(Value::String(s)) => Some(s.as_str().expect("input.stdout: well-formed").to_owned()),
        other => panic!("input.stdout: not text or null: {other:?}"),
    };
    let signals = Signals::of(read::field(input, "signals", "input"), "input.signals");
    let mut args: Vec<Value> = Vec::new();
    let mut run = |given: &[String]| {
        args.push(Value::Array(given.iter().map(Value::from).collect()));
        stdout.clone()
    };
    let send = |pid: i32| signals.send(pid);
    let alive = |pid: f64| pid_alive(pid, &send);
    let containers = list_managed_containers(&mut run, &alive);
    obj([
        ("args", Value::Array(args)),
        (
            "containers",
            Value::Array(containers.iter().map(container_json).collect()),
        ),
        ("signalled", signals.sent_json()),
    ])
}

/// The output of a `containers` or `containerBlock` case.
pub fn case(kind: &str, line: &Value) -> Value {
    let input = read::field(line, "input", "line");
    match kind {
        "containers" => containers_case(input),
        "containerBlock" => {
            let containers: Vec<PsContainer> = input
                .as_array()
                .expect("input: a list")
                .iter()
                .enumerate()
                .map(|(i, c)| container_of(c, &format!("input[{i}]")))
                .collect();
            let lines: Vec<JsString> = container_block(&containers);
            Value::Array(lines.into_iter().map(Value::from).collect())
        }
        other => panic!("unknown kind {other}"),
    }
}
