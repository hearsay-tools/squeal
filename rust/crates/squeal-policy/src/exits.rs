//! Worktree exit bounds (`src/core/daemon/policy.ts`, spec 026 D2.2).

use squeal_json::{Object, Value};

use crate::text::number;

const IDLE: &str = "idleExitMinutes";
const UNUSED: &str = "unusedExitMinutes";
const DEFAULT_IDLE: i64 = 60;
const DEFAULT_UNUSED: i64 = 30;
const EDIT_FREE_UNUSED: f64 = 2.0;

/// `withExits`: the default in place of an unset exit bound, and `daemon.set` when the file
/// sets either.
pub(crate) fn with_exits(policy: &mut Object) {
    let Some(daemon) = policy.get("daemon").and_then(Value::as_object) else {
        return;
    };
    let mut daemon = daemon.clone();
    let mut set = Object::new();
    let mut any = false;
    for (key, default) in [(IDLE, DEFAULT_IDLE), (UNUSED, DEFAULT_UNUSED)] {
        let given = daemon
            .get(key)
            .is_some_and(|v| !matches!(v, Value::Real(x) if x.is_nan()));
        if !given {
            daemon.insert(key, Value::Int(default));
        }
        set.insert(key, given);
        any |= given;
    }
    if any {
        daemon.insert("set", set);
    }
    policy.insert("daemon", daemon);
}

/// `daemonExits`: effective (idle, unused) minutes for one worktree's settled policy.
/// Fully deferred keying shortens implicit unused to two minutes and caps implicit idle
/// at the effective unused bound. These are not bounds on the lifetime of the clone's daemon.
pub fn worktree_exits(policy: &Object) -> (f64, f64) {
    let daemon = policy.get("daemon");
    let value = |key: &str| {
        daemon
            .and_then(|d| d.get(key))
            .and_then(number)
            .unwrap_or(f64::NAN)
    };
    let set = daemon.and_then(|d| d.get("set"));
    let implicit = |key: &str| set.and_then(|s| s.get(key)).and_then(Value::as_bool) != Some(true);
    let idle = value(IDLE);
    let unused = value(UNUSED);
    let derive_idle = idle == DEFAULT_IDLE as f64 && implicit(IDLE);
    let derive_unused = unused == DEFAULT_UNUSED as f64 && implicit(UNUSED);
    // Resolving groups can fail only for an invalid glob, which settlement rejects.
    let deferred =
        (derive_idle || derive_unused) && crate::keying_deferred(policy).unwrap_or(false);
    if !deferred {
        return (idle, unused);
    }
    let unused = if derive_unused {
        EDIT_FREE_UNUSED
    } else {
        unused
    };
    let idle = if derive_idle { idle.min(unused) } else { idle };
    (idle, unused)
}

#[cfg(test)]
mod tests {
    use squeal_json::{Object, Value, array, object};

    use crate::{ConfigFile, LoadedPolicy, worktree_exits};

    fn deferred(daemon: Value) -> Object {
        let mut file = Object::new();
        file.insert("daemon", daemon);
        file.insert(
            "checks",
            array![object! { "name" => "unit", "runner" => "vitest", "at" => "manual" }],
        );
        let loaded = LoadedPolicy::of(&ConfigFile::Object(file));
        assert!(loaded.problems.is_empty(), "{:?}", loaded.problems);
        loaded.policy
    }

    #[test]
    fn deferred_keying_changes_effective_exits_not_settled_defaults() {
        let ordinary = LoadedPolicy::defaults().policy;
        let manual = deferred(object! {});
        assert_eq!(worktree_exits(&ordinary), (60.0, 30.0));
        assert_eq!(worktree_exits(&manual), (2.0, 2.0));
        assert_eq!(manual.get("daemon"), ordinary.get("daemon"));
    }

    #[test]
    fn explicit_defaults_win_independently_and_only_implicit_idle_is_capped() {
        for (daemon, expected) in [
            (object! { "idleExitMinutes" => 60 }, (60.0, 2.0)),
            (object! { "unusedExitMinutes" => 30 }, (30.0, 30.0)),
            (
                object! { "idleExitMinutes" => 60, "unusedExitMinutes" => 30 },
                (60.0, 30.0),
            ),
            (object! { "unusedExitMinutes" => 90 }, (60.0, 90.0)),
            (object! { "unusedExitMinutes" => 0.5 }, (0.5, 0.5)),
        ] {
            assert_eq!(worktree_exits(&deferred(daemon)), expected);
        }
    }
}
