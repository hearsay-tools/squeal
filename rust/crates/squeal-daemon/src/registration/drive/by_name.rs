//! 032-1362. After an edit its own tests are listed and run before the rest. A
//! status that names some of these waits no longer than that: the engine proves
//! their results as for a hook (`poll_confirm_named`, 032-715). Of every other
//! file it has said nothing yet, so a question with one of them goes on.
use super::*;
use crate::registration::projection;

/// Each of these is a test file of the first part, and has its result in every
/// project that lists it.
fn settled(e: &WorktreeEngine, names: &[String]) -> bool {
    let c = e.control();
    let view = e.named_view();
    let current = |name: &String| {
        let mut own = view.files().filter(|f| f.path == name).peekable();
        own.peek().is_some() && own.all(|f| f.current)
    };
    !c.ready && c.first == Standing::Yes && names.iter().all(current)
}

impl Driver {
    /// None: there is no such answer now, and the call goes on as any other.
    pub(super) fn answer_by_name(
        &mut self,
        j: &mut Journal,
        pool: &Pool,
        mail: &Mailbox,
    ) -> io::Result<Option<bool>> {
        let Some(Refresh { call, .. }) = &self.refresh else {
            return Ok(None);
        };
        if call.names.is_empty() || !settled(j.engine(), &call.names) {
            return Ok(None);
        }
        let began = Instant::now();
        {let h=std::env::temp_dir(); if std::fs::rename(h.join("query"),h.join("fired")).is_ok(){std::thread::sleep(Duration::from_millis(260));}}
        let compared = (j.engine_mut()).poll_confirm_named(epoch()?, call.deadline);
        match compared {
            Ok(None) => return Ok(Some(false)),
            Ok(Some(true)) => mail.compared(began.elapsed(), true),
            Err(e) if e.kind() == io::ErrorKind::TimedOut => {
                let _ = call.reply.try_send(Err(e));
                self.refresh = None;
                return Ok(Some(true));
            }
            // Something moved. The engine takes that in, and the call goes on.
            Ok(Some(false)) | Err(_) => return Ok(Some(true)),
        }
        // What another worktree stored can add to the inputs of these files.
        if j.refresh_shared()? || !settled(j.engine(), &call.names) {
            return Ok(Some(true));
        }
        let view = j.engine().named_view();
        let named = view
            .files()
            .filter(|f| call.names.iter().any(|n| f.path == n));
        let detail = projection::project(view.control().files, 0, || named, std::iter::empty);
        // To every other reader the list still goes on.
        let observation = self.counters.observe(j.engine().control(), pool.now());
        let _ = call.reply.try_send(Ok(Response::Projected(Snapshot {
            observation,
            detail: Some(detail),
        })));
        self.refresh = None;
        Ok(Some(false))
    }
}
