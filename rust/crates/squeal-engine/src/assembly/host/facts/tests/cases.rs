//! Every runner in every place it can meet.
use super::home::command;
use crate::assembly::{
    host::{
        HostRunner, Spec,
        facts::{At, Place, kind},
    },
    *,
};
use squeal_policy::Kind;
use std::sync::{Condvar, Mutex};

const JS: [Kind; 3] = [Kind::Vitest, Kind::NodeTest, Kind::Jest];
/// Every runner in every place it can meet. No container has Vitest.
pub fn everywhere() -> Vec<At> {
    let at = |place| {
        move |runner| At {
            runner: Some(runner),
            place,
        }
    };
    let mut all: Vec<_> = JS.map(at(Place::JsHere)).into();
    all.extend(JS.map(at(Place::JsRouted)));
    all.extend([Place::PytestHere, Place::PytestRouted].map(|p| at(p)(Kind::Pytest)));
    all.extend([Kind::NodeTest, Kind::Jest, Kind::Pytest].map(at(Place::Container)));
    all.push(At {
        runner: None,
        place: Place::Process,
    });
    all
}
/// A case may run. Each has an engine and its runners, so all cases of all
/// tests at once would hold more open files than a process may have.
pub struct Turn;
static TURNS: (Mutex<usize>, Condvar) = (Mutex::new(6), Condvar::new());
impl Turn {
    pub fn take() -> Self {
        let left = TURNS.0.lock().unwrap();
        *TURNS.1.wait_while(left, |left| *left == 0).unwrap() -= 1;
        Self
    }
}
impl Drop for Turn {
    fn drop(&mut self) {
        *TURNS.0.lock().unwrap() += 1;
        TURNS.1.notify_one();
    }
}
/// The same in every place. Each has a home of its own.
pub fn each(check: impl Fn(At) + Sync) {
    std::thread::scope(|all| {
        for at in everywhere() {
            let check = &check;
            let name = format!("{at:?}");
            let thread = std::thread::Builder::new().name(name);
            let run = move || {
                let _turn = Turn::take();
                check(at)
            };
            thread.spawn_scoped(all, run).unwrap();
        }
    });
}
pub fn routed(at: At) -> bool {
    matches!(at.place, Place::JsRouted | Place::PytestRouted)
}
/// Where the project is configured, before a machine takes it.
pub fn configured(at: At) -> Place {
    match at.place {
        Place::JsRouted => Place::JsHere,
        Place::PytestRouted => Place::PytestHere,
        place => place,
    }
}
/// This part of the configuration, as [`At`] says it.
pub fn spec(at: At, options: Value) -> Spec {
    let runner = |k| {
        let mut all = [HostRunner::Vitest, HostRunner::NodeTest, HostRunner::Pytest]
            .into_iter()
            .chain([HostRunner::Jest]);
        all.find(|r| kind(*r) == k).unwrap()
    };
    match (configured(at), at.runner) {
        (Place::JsHere, Some(k)) => Spec::Js(runner(k), options),
        (Place::PytestHere, _) => Spec::Pytest(options),
        (Place::Container, Some(k)) => Spec::Container(runner(k), options),
        _ => Spec::Process(command("p")),
    }
}
