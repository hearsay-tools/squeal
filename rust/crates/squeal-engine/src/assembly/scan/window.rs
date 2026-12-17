use super::*;

const WINDOW: usize = 32;

enum Slot {
    Pending(Pending<Closure>),
    Ready(Closure),
}

#[derive(Default)]
pub(super) struct Window(VecDeque<Slot>);

impl Scan {
    // Consume every available reply, but only publish the contiguous prefix
    // in testFiles order. A slow head also bounds out-of-order buffering.
    pub(super) fn closures(
        &mut self,
        host: &mut Session,
        budget: Duration,
    ) -> Result<Poll, ClientError> {
        let window = &mut self.window.0;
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
                        None => Slot::Pending(host.closure(&file, budget)?),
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
            if matches!(window.front(), Some(Slot::Pending(_))) {
                return Ok(progress);
            }
            while let Some(Slot::Ready(c)) = window.pop_front_if(|s| matches!(s, Slot::Ready(_))) {
                self.closures.push(c);
            }
        }
    }
}
