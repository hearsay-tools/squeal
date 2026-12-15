use super::disk::{CHECK, disk};
use squeal_remote::{
    disk_check::DiskVerdict,
    disk_recheck::*,
    settings::{DiskCheck, OnSlowDisk},
};
const MINUTE: i64 = 60_000;

fn held(decision: DiskDecision) -> DiskRefusal {
    let (DiskDecision::Refused { refusal, .. } | DiskDecision::Held(refusal)) = decision else {
        panic!("{decision:?}")
    };
    refusal
}

#[test]
fn hold_from_measurement_until_due_then_accept_recovery_for_the_incarnation() {
    let mut state = DiskRecheck::default();
    let now = std::cell::Cell::new(0);
    let first = state.check(
        CHECK,
        || now.get(),
        || {
            now.set(123);
            Ok(disk(24.))
        },
        None,
    );
    let refusal = held(first);
    assert_eq!(refusal.recheck_at, 123 + DISK_RECHECK_MS);
    assert_eq!(
        state.check(CHECK, || 123 + DISK_RECHECK_MS - 1, || panic!(), None),
        DiskDecision::Held(refusal.clone())
    );
    let next = held(state.check(CHECK, || refusal.recheck_at, || Ok(disk(24.)), None));
    assert_eq!(next.recheck_at, 123 + 2 * DISK_RECHECK_MS);
    assert_eq!(
        state.check(CHECK, || next.recheck_at, || Ok(disk(0.5)), None),
        DiskDecision::Proceed(DiskVerdict::Healthy(disk(0.5)))
    );
    assert_eq!(
        state.check(CHECK, || 65 * MINUTE, || panic!(), None),
        DiskDecision::Cached
    );
}

#[test]
fn backoff_probes_only_when_due_and_wake_always_remeasures() {
    let mut state = DiskRecheck::default();
    let mut probes = 0;
    for t in [0, 30, 90, 210, 510, 1110, 1710, 2310, 2910, 3510, 3900] {
        held(state.check(
            CHECK,
            || t * 1000,
            || {
                probes += 1;
                Ok(disk(24.))
            },
            None,
        ));
    }
    assert_eq!(probes, 8);
    state.wake();
    assert_eq!(
        state.check(CHECK, || 3_901_000, || Err("offline".into()), None),
        DiskDecision::Proceed(DiskVerdict::Unmeasured("offline".into()))
    );
    let warn = DiskCheck {
        on_slow_disk: OnSlowDisk::Warn,
        ..CHECK
    };
    assert!(matches!(
        state.check(warn, || 3_902_000, || Ok(disk(40.)), None),
        DiskDecision::Proceed(DiskVerdict::Slow { .. })
    ));
    assert_eq!(
        state.check(warn, || 4_000_000, || panic!(), None),
        DiskDecision::Cached
    );
}

#[test]
fn fresh_machine_once_per_check_and_twice_per_rolling_hour() {
    assert_eq!(DISK_RECHECK_MS, 5 * MINUTE);
    assert_eq!(
        REPLACEMENT_BUDGET,
        Budget {
            count: 2,
            window_ms: 60 * MINUTE
        }
    );
    let mut budget = ReplacementBudget::default();
    let mut state = DiskRecheck::default();
    let mut calls = vec![];
    let mut probes = 0;
    for min in [0, 0, 5, 5, 10, 15, 20, 55, 61] {
        let mut remove = || {
            calls.push(min);
            Ok(())
        };
        let result = state.check(
            CHECK,
            || min * MINUTE,
            || {
                probes += 1;
                Ok(disk(40.))
            },
            Some(Replacement {
                budget: &mut budget,
                remove: &mut remove,
            }),
        );
        match result {
            DiskDecision::FreshMachine { .. } => state = DiskRecheck::default(),
            DiskDecision::Refused {
                kept: Some(reason), ..
            } => assert_eq!(
                reason,
                if min < 10 {
                    "it replaced a slow machine at this check"
                } else {
                    "2 of 2 replacements for a slow disk in the last hour spent"
                }
            ),
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(calls, [0, 5, 61]);
    assert_eq!(probes, 9);
    assert!(matches!(
        state.check(CHECK, || 61 * MINUTE, || Ok(disk(0.4)), None),
        DiskDecision::Proceed(DiskVerdict::Healthy(_))
    ));
}

#[test]
fn exact_rolling_boundary_and_window_names() {
    for (minutes, text) in [(30, "30 min"), (60, "hour"), (120, "2 hours")] {
        let mut b = replacement_budget(
            Budget {
                count: 1,
                window_ms: minutes * MINUTE,
            },
            DISK_RECHECK_MS,
        );
        b.spend(0);
        assert_eq!(
            b.refusal(minutes * MINUTE - 1).unwrap(),
            format!("1 of 1 replacements for a slow disk in the last {text} spent")
        );
        assert_eq!(b.refusal(minutes * MINUTE), None);
    }
}

fn failed_removal_after_wake() -> DiskRecheck {
    let mut state = DiskRecheck::default();
    let mut budget = ReplacementBudget::default();
    state.check(CHECK, || 0, || Ok(disk(0.5)), None);
    state.wake();
    let r = state.check(
        CHECK,
        || 1000,
        || Ok(disk(40.)),
        Some(Replacement {
            budget: &mut budget,
            remove: &mut || Err("busy".into()),
        }),
    );
    assert!(matches!(r,DiskDecision::Refused{kept:Some(why),..} if why.contains("busy")));
    assert!(budget.refusal(1000).is_some());
    state
}

#[derive(Default)]
struct Registry {
    owner: Option<&'static str>,
    deleting: bool,
    fails: bool,
    calls: Vec<&'static str>,
}
impl RemovalFence for Registry {
    type Claim = u32;
    fn claim_removal(&mut self) -> Result<Option<Self::Claim>, String> {
        self.calls.push("claim");
        if self.owner == Some("B") {
            return Ok(None);
        }
        self.deleting = true;
        Ok(Some(42))
    }
    fn remove(&mut self) -> Result<(), String> {
        assert!(self.deleting);
        self.calls.push("remove");
        if self.fails {
            Err("busy".into())
        } else {
            Ok(())
        }
    }
    fn forget_claim(&mut self, claim: u32) -> Result<(), String> {
        assert_eq!(claim, 42);
        self.calls.push("forget");
        self.deleting = false;
        Ok(())
    }
}

#[test]
fn never_remove_or_forget_after_idle_sleep_and_a_foreign_claim() {
    let mut registry = Registry {
        owner: Some("B"),
        ..Default::default()
    };
    assert_eq!(
        failed_removal_after_wake().remove_at_exit(&mut registry),
        Ok(ExitRemoval::NotClaimed)
    );
    assert_eq!(registry.calls, ["claim"]);
    assert_eq!(registry.owner, Some("B"));
}

#[test]
fn retry_only_through_a_claim_even_when_still_leased_or_idle() {
    for owner in [Some("A"), None] {
        let mut registry = Registry {
            owner,
            ..Default::default()
        };
        assert_eq!(
            failed_removal_after_wake().remove_at_exit(&mut registry),
            Ok(ExitRemoval::Removed)
        );
        assert_eq!(registry.calls, ["claim", "remove", "forget"]);
    }
}

#[test]
fn failed_exit_removal_stays_deleting_for_prune() {
    let mut registry = Registry {
        fails: true,
        ..Default::default()
    };
    assert_eq!(
        failed_removal_after_wake().remove_at_exit(&mut registry),
        Err(ExitError::Removal("busy".into()))
    );
    assert!(registry.deleting);
    assert_eq!(registry.calls, ["claim", "remove"]);
}

#[test]
fn healthy_wake_cancels_the_exit_retry() {
    let mut state = failed_removal_after_wake();
    state.wake();
    assert!(matches!(
        state.check(CHECK, || 2000, || Ok(disk(0.5)), None),
        DiskDecision::Proceed(DiskVerdict::Healthy(_))
    ));
    let mut registry = Registry::default();
    assert_eq!(
        state.remove_at_exit(&mut registry),
        Ok(ExitRemoval::NotPending)
    );
    assert!(registry.calls.is_empty());
}
