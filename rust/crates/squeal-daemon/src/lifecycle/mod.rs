//! Clone-wide authority for hook lifecycle operations, independent of engine readiness.
mod client;
pub use client::call;

use crate::{
    consumers::Pin,
    scratch::Scratch,
    socket::Refusal,
    writer::{Writer, Writers},
};
use rusqlite::Transaction;
use squeal_store::StoreKind;
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Instant,
};

/// Delete a generation's saved main header in the transaction that removes it.
pub type Forget = fn(&Transaction<'_>, &Pin) -> rusqlite::Result<()>;

/// Construct once per clone lifetime. Only the guard owner supplies writer handles.
pub struct Owner {
    scratch: Scratch,
    main: Writer,
    code: Writer,
    lint: Writer,
    busy: AtomicBool,
    forget: Forget,
}

impl Owner {
    pub fn new(scratch: &Scratch, writers: &Writers, forget: Forget) -> Self {
        Self {
            scratch: scratch.clone(),
            main: writers.writer(StoreKind::Main),
            code: writers.writer(StoreKind::Code),
            lint: writers.writer(StoreKind::Lint),
            busy: AtomicBool::new(false),
            forget,
        }
    }

    /// Also use this admission for restoring durable pins into a new authority.
    /// A competing operation fails fast. No registry lock held during the work.
    pub fn exclusive<T>(
        &self,
        deadline: Instant,
        work: impl FnOnce() -> Result<T, Refusal>,
    ) -> Result<T, Refusal> {
        timely(deadline)?;
        if self.busy.swap(true, Ordering::Acquire) {
            return Err(Refusal::Busy);
        }
        let result = work();
        self.busy.store(false, Ordering::Release);
        timely(deadline)?;
        result
    }
}

fn timely(deadline: Instant) -> Result<(), Refusal> {
    if Instant::now() >= deadline {
        Err(Refusal::Unavailable)
    } else {
        Ok(())
    }
}
