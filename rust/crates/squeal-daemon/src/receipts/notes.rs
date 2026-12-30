//! Optional tool intent belongs to this enrollment, never to a receipt CAS.
use super::*;

impl<E, P> Authority<E, P> {
    /// A lost process may lose progress text. It cannot change told results.
    pub(crate) fn begin_write(&self, pin: &Pin, before: i64) -> Result<(), Error> {
        self.access(pin, |slot| {
            slot.writing.get_or_insert(before);
            Ok(())
        })
    }

    pub(crate) fn writer_intent(&self, pin: &Pin) -> Option<(i64, Option<i64>)> {
        self.access(pin, |slot| {
            Ok(match (slot.writing, slot.written) {
                (Some(before), written) => {
                    Some((written.map_or(before, |w| w.0.min(before)), None))
                }
                (None, written) => written.map(|(first, last)| (first, Some(last))),
            })
        })
        .ok()
        .flatten()
    }

    /// Even an empty or refused batch ends its possible writer's window.
    /// A witnessed revision remains bounded in memory for later late/caught-up
    /// messages. It cannot attribute a later revision to this completed call.
    pub(crate) fn end_write(&self, pin: &Pin, revision: Option<i64>) {
        let _ = self.access(pin, |slot| {
            if let Some(before) = slot.writing.take()
                && let Some(last) = revision.filter(|r| *r > before)
            {
                slot.written = Some(match slot.written {
                    Some((first, through)) => (first.min(before), through.max(last)),
                    None => (before, last),
                });
            }
            Ok(())
        });
    }
}
