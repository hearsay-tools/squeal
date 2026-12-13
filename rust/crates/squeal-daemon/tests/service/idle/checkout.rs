use super::*;
use crate::service::unbound::{Progress, Retained, Table};

// Stand in for 223's progress enum. The actual checkout owns cancellation.
struct ProgressIdle(IdleResume);
impl Progress for ProgressIdle {
    fn retained(&self) -> Result<Retained<'_>, Refusal> {
        Ok(Retained {
            slow: None,
            other_bytes: self.0.retention()?,
        })
    }
}

#[test]
fn cancel_during_wake_or_quiet_poll_leaves_no_claim_or_successor() {
    for wake in [false, true] {
        let f = Fixture::new();
        let s = seed(&f, Harness::ClaudeCode, Some(at_k()));
        let hook = s.hook(s.wait());
        let table = Table::default();
        let first = start(&s, &hook);
        let checkout = table.reserve(&f.settings, &hook, first.expiry()).unwrap();
        let state = delayed(&s, &hook, first);
        let wait = checkout.park(ProgressIdle(state)).unwrap();
        let poll = s.hook(Action::Poll(wait.clone()));
        let (mut slot, ProgressIdle(state)) = table.poll(&f.settings, &poll).unwrap();
        let cancel = || {
            table
                .cancel(&f.settings, &s.hook(Action::Cancel(wait.clone())))
                .unwrap()
        };
        if wake {
            sql(&f, RED);
        } else {
            cancel();
        }
        let result = f.service.peer_idle(
            &f.settings,
            &hook,
            IdleInput::Resume(state),
            None,
            end(),
            || {
                assert!(wake);
                cancel();
                slot.win().is_ok()
            },
            |_, _| unreachable!(),
        );
        if wake {
            assert!(matches!(result, Err(Refusal::Conflict)));
            peer(&f, &hook, None, |ctx| {
                hooks::drive::reserve(ctx)?.abandon();
                Ok(())
            })
            .unwrap();
        } else {
            let Ok(Continue((state, _))) = result else {
                panic!()
            };
            assert!(matches!(
                slot.park(ProgressIdle(state)),
                Err(Refusal::Conflict)
            ));
        }
        assert_eq!(s.idle().unwrap().owed, at_k().owed);
        assert!(table.poll(&f.settings, &poll).is_err());
    }
}
