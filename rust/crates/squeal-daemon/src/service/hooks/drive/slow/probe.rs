//! Service tests dispatch directly on the calling thread. Count submissions,
//! not just JS starts: a duplicate request might coalesce with a running file.
use super::{Step, hook_read};
use std::cell::Cell;

type BeforeCheck = Box<dyn FnOnce(&hook_read::Step<'_>)>;
thread_local! {
    static BEFORE_CHECK: Cell<Option<BeforeCheck>> = const { Cell::new(None) };
    static BEFORE_EFFECT: Cell<Option<Box<dyn FnOnce()>>> = const { Cell::new(None) };
    static RECORDS: Cell<u32> = const { Cell::new(0) };
    static REQUESTS: Cell<u32> = const { Cell::new(0) };
}

impl Step<'_> {
    pub(in crate::service) fn before_slow_check(run: impl FnOnce(&hook_read::Step<'_>) + 'static) {
        assert!(BEFORE_CHECK.replace(Some(Box::new(run))).is_none());
    }

    pub(in crate::service) fn before_slow_effect(run: impl FnOnce() + 'static) {
        assert!(BEFORE_EFFECT.replace(Some(Box::new(run))).is_none());
    }

    pub(in crate::service) fn slow_calls() -> (u32, u32) {
        (RECORDS.get(), REQUESTS.get())
    }
}

pub(super) fn check(s: &hook_read::Step<'_>) {
    if let Some(run) = BEFORE_CHECK.take() {
        run(s);
    }
}

pub(super) fn effect() {
    if let Some(run) = BEFORE_EFFECT.take() {
        run();
    }
}

pub(super) fn record() {
    RECORDS.set(RECORDS.get() + 1);
}

pub(super) fn request() {
    REQUESTS.set(REQUESTS.get() + 1);
}
