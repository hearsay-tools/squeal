use super::*;
use std::time::Instant;

pub(super) const WINDOW: usize = 32;

enum Slot {
    Pending(Pending<Closure>),
    Ready(Closure),
}

#[derive(Default)]
pub(super) struct Window {
    slots: VecDeque<(TestFileRef, Slot)>,
    waiting_since: Option<Instant>,
    stalled: bool,
}

impl Window {
    /// Files whose walks were not handed on yet, with those that did arrive.
    pub(super) fn unread(self) -> impl Iterator<Item = (TestFileRef, Option<Closure>)> {
        self.slots.into_iter().map(|(file, slot)| match slot {
            Slot::Ready(c) => (file, Some(c)),
            Slot::Pending(_) => (file, None),
        })
    }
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
        walks: &mut Walks,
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
                let slot = match self
                    .cache
                    .get_mut(&self.part)
                    .and_then(|part| part.take(&file))
                {
                    Some(c) => Slot::Ready(c),
                    None => {
                        walks.asks(&file);
                        Slot::Pending(host.closure(&file, wire_budget)?)
                    }
                };
                window.push_back((file, slot));
                progress = Poll::Progressed;
            }
            for (_, slot) in &mut *window {
                if let Slot::Pending(call) = slot
                    && let Some(reply) = call.try_take()
                {
                    let walk = reply?;
                    walks.walk(&walk).map_err(ClientError::Invalid)?;
                    *slot = Slot::Ready(walk);
                    progress = Poll::Progressed;
                }
            }
            if window.is_empty() {
                return Ok(Poll::Done);
            }
            if let Some((_, Slot::Pending(call))) = window.front() {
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
            while let Some((_, Slot::Ready(c))) =
                window.pop_front_if(|(_, s)| matches!(s, Slot::Ready(_)))
            {
                self.closures.push(c);
            }
        }
    }
}
