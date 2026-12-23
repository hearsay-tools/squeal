//! 032-369: a stop's evidence of startup intents taken at Ready and not yet
//! resolved (`Stats.intents`). Only `target_state` reads it.
use super::*;
use squeal_json::{Value, object};

const SERVER: &str = "0123456789abcdef0123456789abcdef";
const WT: &str = "0123456789abcdef";
const OTHER: &str = "fedcba9876543210";
const REG1: &str = "11111111111111111111111111111111";

fn with(roots: Vec<Value>, intents: Option<Value>) -> Value {
    let mut stats = object! { "server" => SERVER, "roots" => Value::Array(roots) };
    if let (Value::Object(o), Some(intents)) = (&mut stats, intents) {
        o.insert("intents", intents);
    }
    stats
}
fn ids(ids: &[&str]) -> Option<Value> {
    Some(Value::Array(ids.iter().map(|i| Value::from(*i)).collect()))
}
fn active(wt: &str) -> Value {
    object! { "worktree" => wt, "phase" => "active", "registration" => REG1 }
}

#[test]
fn an_own_pending_intent_is_starting_whatever_the_row() {
    let absent = with(vec![], ids(&[WT]));
    assert_eq!(target_state(&absent, SERVER, WT).unwrap(), Target::Starting);
    // A registration that won before the intent resolved: still waited on.
    let won = with(vec![active(WT)], ids(&[OTHER, WT]));
    assert_eq!(target_state(&won, SERVER, WT).unwrap(), Target::Starting);
    // Strict readers are unaffected.
    assert_eq!(registration(&absent, SERVER, WT).unwrap(), None);
    assert_eq!(registration(&won, SERVER, WT).unwrap(), Some(REG1.into()));
}

#[test]
fn another_worktrees_intent_or_none_changes_nothing() {
    let other = with(vec![active(WT)], ids(&[OTHER]));
    assert_eq!(
        target_state(&other, SERVER, WT).unwrap(),
        Target::Settled(Registration::Active(REG1.into()))
    );
    for empty in [with(vec![], ids(&[])), with(vec![], None)] {
        assert_eq!(
            target_state(&empty, SERVER, WT).unwrap(),
            Target::Settled(Registration::Absent)
        );
    }
}

#[test]
fn malformed_intents_fail_closed_for_a_stop_only() {
    let many: Vec<String> = (0..=crate::socket::MAX_INTENTS)
        .map(|i| format!("{i:016x}"))
        .collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    for bad in [
        Some(Value::Null),
        Some(Value::from(WT)),
        Some(object! { "x" => WT }),
        Some(Value::Array(vec![Value::from(1_i64)])),
        ids(&["nothex"]),
        ids(&["0123456789abcde"]),
        ids(&[WT, WT]),
        ids(&many),
    ] {
        let stats = with(vec![active(WT)], bad);
        assert_eq!(
            target_state(&stats, SERVER, WT).unwrap_err().kind(),
            io::ErrorKind::InvalidData,
            "{stats:?}"
        );
        // A strict reader never looks at it.
        assert_eq!(registration(&stats, SERVER, WT).unwrap(), Some(REG1.into()));
    }
    // The bound itself is fine.
    let full = with(vec![], ids(&many[..crate::socket::MAX_INTENTS]));
    assert!(target_state(&full, SERVER, WT).is_ok());
}

/// A pending intent never masks a malformed or quarantined row.
#[test]
fn pending_never_masks_a_bad_row() {
    for row in [
        object! { "worktree" => WT, "phase" => "quarantined", "registration" => REG1 },
        object! { "worktree" => WT, "phase" => "starting", "registration" => REG1 },
        object! { "worktree" => "nothex", "phase" => "active", "registration" => REG1 },
    ] {
        let stats = with(vec![row], ids(&[WT]));
        assert_eq!(
            target_state(&stats, SERVER, WT).unwrap_err().kind(),
            io::ErrorKind::InvalidData,
            "{stats:?}"
        );
    }
    let wrong_server = with(vec![], ids(&[WT]));
    assert!(target_state(&wrong_server, "ffffffffffffffffffffffffffffffff", WT).is_err());
}
