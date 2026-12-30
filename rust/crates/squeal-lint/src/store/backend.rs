//! The pass owns no database lifetime. Each query is synchronous and each
//! commit transfers a complete, replayable job to the owner of the writer.
use super::*;
use std::sync::Mutex;

/// Pass directly to `writer::snapshot`. Its borrowed inputs cannot escape
/// the call and the closure returns only a database result to the writer.
pub type LintQuery<'a> = Box<dyn FnOnce(&Transaction<'_>) -> Result<()> + 'a>;

/// Serialize passes per worktree. Run `read` once in a short read-only
/// snapshot. Submit `move |tx| batch.apply(tx)` to the writer, returning Ok
/// only after commit. Replay only on rejection or confirmed rollback.
pub trait LintBackend: Send + Sync {
    fn snapshot(&self, read: LintQuery<'_>) -> Result<()>;
    fn commit(&self, batch: LintBatch) -> Result<()>;
    /// The files that a newer revision than that of the pass has with other bytes.
    fn written(&self) -> std::collections::HashSet<String> {
        Default::default()
    }

    /// Optional provider cache. A busy backend may skip either operation.
    /// A failed snapshot is a cache miss, not a provider failure.
    fn cache_read(&self, key: &str) -> Option<String> {
        read(self, |db| db.meta(key)).ok().flatten()
    }
    /// Use a separate job: losing cache data must not roll back a judgment.
    fn cache_write(&self, key: &str, value: String) {
        let mut batch = LintBatch::default();
        batch.set(key, value);
        let _ = self.commit(batch);
    }
}

pub(crate) fn read<T>(
    backend: &(impl LintBackend + ?Sized),
    query: impl FnOnce(&LintTx<'_>) -> Result<T>,
) -> Result<T> {
    let mut result = None;
    backend.snapshot(Box::new(|tx| {
        result = Some(query(&LintTx::new(tx))?);
        Ok(())
    }))?;
    result.ok_or(Error::InvalidQuery)
}

impl LintBackend for Mutex<LintStore> {
    fn snapshot(&self, read: LintQuery<'_>) -> Result<()> {
        let db = self.lock().map_err(|_| Error::InvalidQuery)?;
        let tx = db.connection().unchecked_transaction()?;
        read(&tx)?;
        tx.rollback()
    }
    fn commit(&self, batch: LintBatch) -> Result<()> {
        let db = self.lock().map_err(|_| Error::InvalidQuery)?;
        let tx = Transaction::new_unchecked(db.connection(), TransactionBehavior::Immediate)?;
        batch.apply(&tx)?;
        tx.commit()
    }
    fn cache_read(&self, key: &str) -> Option<String> {
        self.try_lock().ok()?.meta(key).ok().flatten()
    }
    fn cache_write(&self, key: &str, value: String) {
        if let Ok(db) = self.try_lock() {
            let _ = db.set_meta(key, &value);
        }
    }
}
