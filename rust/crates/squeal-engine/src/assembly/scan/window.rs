use super::*;
use std::time::Instant;

const WINDOW: usize = 32;

enum Slot {
    Pending(Pending<Closure>),
    Ready(Closure),
}

#[derive(Default)]
pub(super) struct Window {
    slots: VecDeque<Slot>,
    waiting_since: Option<Instant>,
    stalled: bool,
}

impl Scan {
    pub(in crate::assembly) fn stalled(&self, part: usize) -> bool {
        self.part == part && self.window.stalled
    }

    // Consume every available reply, but only publish the contiguous prefix
    // in testFiles order. A slow head also bounds out-of-order buffering.
    pub(super) fn closures(
        &mut self,
        host: &mut Session,
        budget: Duration,
    ) -> Result<Poll, ClientError> {
        let window = &mut self.window.slots;
        // A serial adapter can spend a full budget on each predecessor.
        // Bound time without ordered progress here, not at submission.
        let wire_budget = budget.saturating_mul(WINDOW as u32);
        let mut progress = Poll::Waiting;
        loop {
            while window.len() < WINDOW {
                let Some(file) = self.files.pop_front() else {
                    break;
                };
                window.push_back(
                    match self
                        .cache
                        .get_mut(&self.part)
                        .and_then(|part| part.take(&file))
                    {
                        Some(c) => Slot::Ready(c),
                        None => Slot::Pending(host.closure(&file, wire_budget)?),
                    },
                );
                progress = Poll::Progressed;
            }
            for slot in &mut *window {
                if let Slot::Pending(call) = slot
                    && let Some(reply) = call.try_take()
                {
                    *slot = Slot::Ready(reply?);
                    progress = Poll::Progressed;
                }
            }
            if window.is_empty() {
                return Ok(Poll::Done);
            }
            if let Some(Slot::Pending(call)) = window.front() {
                let since = self.window.waiting_since.get_or_insert_with(Instant::now);
                if since.elapsed() >= budget {
                    self.window.stalled = true;
                    return Err(ClientError::Lost {
                        reason: format!("closure #{} timed out", call.id()).into(),
                        timed_out: true,
                        stderr: String::new(),
                    });
                }
                return Ok(progress);
            }
            // Out-of-order replies cannot buy a stalled head more time.
            self.window.waiting_since = None;
            while let Some(Slot::Ready(c)) = window.pop_front_if(|s| matches!(s, Slot::Ready(_))) {
                self.closures.push(c);
            }
        }
    }
}
