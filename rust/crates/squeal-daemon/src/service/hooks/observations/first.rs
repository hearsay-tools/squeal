//! A missing main cannot follow an engine or acquire a different peer on Poll.
use super::*;
use drive::{FirstResume, FirstStep};

pub(in crate::service) struct First {
    epoch: String,
    state: Box<FirstResume>,
}

impl First {
    pub(super) fn retained_bytes(&self) -> Result<usize> {
        size_of::<Self>()
            .checked_add(self.epoch.capacity())
            .and_then(|n| n.checked_add(self.state.retention()))
            .ok_or(Refusal::TooLarge)
    }
}

impl Service {
    pub(in crate::service::hooks) fn first_observation(
        &self,
        settings: &Settings,
        slot: Slot,
        resume: Option<First>,
        end: Instant,
        encode: impl FnOnce(Option<Target>, Answer) -> Reply,
    ) -> Reply {
        let hook = slot.original().clone();
        let end = end.min(slot.expiry());
        let mut output = Candidate::new(slot, encode);
        let (mut epoch, mut state) = resume.map(|r| (r.epoch, *r.state)).unzip();
        loop {
            let result = HistoryAccess(self).admit_with(
                settings,
                &hook,
                HistoryRequest::Prepare(None),
                epoch.as_deref(),
                end,
                |history| {
                    let ctx = history.call()?;
                    let step = ctx.recorded_first(&hook, &Prior::Missing, state, || {
                        output.win().then_some(()).ok_or(Refusal::Conflict)
                    })?;
                    let epoch = history.epoch().to_owned();
                    let outcome = match step {
                        FirstStep::Tree(tree, by) => {
                            debug_assert!(by <= end);
                            return Ok(Continue((epoch, tree)));
                        }
                        FirstStep::Delay(state, ms) => {
                            let first = First {
                                epoch,
                                state: Box::new(state),
                            };
                            Continue((first, output.delay(ms)?))
                        }
                        FirstStep::Done(reply) => {
                            Break(output.answer(Target::History(epoch), reply)?)
                        }
                    };
                    Ok(Break(outcome))
                },
            )?;
            let (id, tree) = match result {
                Break(outcome) => return output.publish(outcome, Progress::First),
                Continue(probe) => probe,
            };
            epoch = Some(id);
            state = Some(tree.outside(&self.scratch, settings)?);
        }
    }
}
