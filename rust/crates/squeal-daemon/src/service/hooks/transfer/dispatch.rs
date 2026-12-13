//! The checked scratch transport supplies only the two private messages.
//! No receipt, lease or engine handle crosses the gap between them.
use super::{
    super::{HistoryAccess, HistoryRequest, Service},
    *,
};
use crate::{
    observer_data::clock::clock_bytes,
    socket::{
        Reply,
        native::Route,
        transfer::{FinishReply, Incoming, Message, Open, echo},
    },
};

impl Service {
    pub(in crate::service) fn transfer(&self, incoming: Incoming, end: Instant) -> Reply {
        let transfers = self.transfers.as_ref().ok_or(Refusal::Unavailable)?;
        let (reservation, finished) = match incoming.0 {
            Ok(Message::Open(open)) => return self.open_transfer(transfers, *open, end),
            Ok(Message::Finish(f)) => {
                transfers.redeem(&self.server, f.nonce, Some((f.secret, &f.progress)))?
            }
            Err(nonce) => transfers.redeem(&self.server, nonce, None)?,
        };
        self.registry.lock().unwrap().accepting(end)?;
        let retained = &finished.0;
        let hook = retained.hook.clone();
        let stamp = retained.turn.stamp(None);
        self.restore_observer(reservation, finished, end, |route, reply| {
            FinishReply {
                hook: &hook,
                route: &route.unwrap_or(Route::Unbound),
                stamp: &stamp,
            }
            .encode(reply)
        })
    }

    fn open_transfer(&self, transfers: &Transfers, open: Open, end: Instant) -> Reply {
        self.registry.lock().unwrap().accepting(end)?;
        let Open {
            settings,
            hook,
            clock,
            secret,
            opening,
        } = open;
        let clock = clock_bytes(clock).ok_or(Refusal::Invalid)?;
        let slot = self.reserve_observer(&settings, &hook, &clock, end)?;
        let by = slot.deadline();
        let burn = |ctx: &mut Call<'_>| {
            let challenge = transfers.open(ctx, &hook, &clock, secret, opening, slot)?;
            Ok(echo(&challenge))
        };
        match self.observation_engine(&settings, by)? {
            Some(id) => self.event_encoded(&settings.root, &id, Some(&settings), &hook, by, burn),
            None => HistoryAccess(self).admit(
                &settings,
                &hook,
                HistoryRequest::Prepare(None),
                by,
                |history| burn(history.call()?),
            ),
        }
    }
}
