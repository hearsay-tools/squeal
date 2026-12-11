//! The remote's dormancy as the header reads it (`dormantField`, `src/core/state/listing-facts.ts`),
//! from the remote summary line (`summaryFacts`, `src/core/runner-host/remote/summary.ts`).

use squeal_json::Object;
use squeal_store::{Snapshot, StoreError};

use crate::reads::meta_key;

/// JavaScript's `\s`.
fn js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

/// `^\S+ `: the line's first word and the one space after it; the rest of the line.
fn after_word(line: &str) -> Option<&str> {
    let end = line.find(js_space)?;
    if end == 0 || !line[end..].starts_with(' ') {
        return None;
    }
    Some(&line[end + 1..])
}

/// `DORMANT_LINE`: `^\S+ (?:dormant|\([^()]*, dormant\)): `.
fn dormant(line: &str) -> bool {
    let Some(rest) = after_word(line) else {
        return false;
    };
    if rest.starts_with("dormant: ") {
        return true;
    }
    let Some(inner) = rest.strip_prefix('(') else {
        return false;
    };
    let Some(close) = inner.find([')', '(']) else {
        return false;
    };
    inner[..close].ends_with(", dormant") && inner[close..].starts_with("): ")
}

/// `LEASE_WAIT`: `^\S+ dormant: waiting for lease: (.*)$`, the pools; `.` takes no line terminator.
fn lease_wait(line: &str) -> Option<&str> {
    let pools = after_word(line)?.strip_prefix("dormant: waiting for lease: ")?;
    let terminator = |c: char| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}');
    (!pools.contains(terminator)).then_some(pools)
}

/// The tail `NO_POOL_FREE` reads after the pools' state.
const NOT_RUN_UNTIL: &str = "); not run until the next code edit or squeal run";

/// `NO_POOL_FREE`: `^\S+ dormant: no pool free \((.*)\); not run until the next code edit or
/// squeal run`, the pools' state; `.*` is greedy and takes no line terminator.
fn no_pool_free(line: &str) -> Option<&str> {
    let rest = after_word(line)?.strip_prefix("dormant: no pool free (")?;
    let terminator = |c: char| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}');
    let first_line = rest.find(terminator).map_or(rest, |end| &rest[..end]);
    // The longest capture: the last tail that starts within the first line.
    let end = rest
        .match_indices(NOT_RUN_UNTIL)
        .map(|(at, _)| at)
        .filter(|at| *at <= first_line.len())
        .last()?;
    Some(&rest[..end])
}

/// `unboundNotRun(facts)`: why work of a stack bound to no pool is not started; `None` for any
/// other standing of the remote summary `line`.
pub fn unbound_not_run(line: &str) -> Option<String> {
    if let Some(pools) = lease_wait(line) {
        return Some(format!(
            "the remote is dormant, waiting for a lease ({pools}); it runs once a lease is claimed"
        ));
    }
    no_pool_free(line).map(|pools| {
        format!("no pool is free ({pools}); it is not run until the next code edit or squeal run")
    })
}

/// `dormantNotRun(facts)`: why a keyed file of a dormant worktree with no result is not run;
/// `None` while the remote is not dormant.
pub fn dormant_not_run(line: &str) -> Option<String> {
    if !dormant(line) {
        return None;
    }
    Some(match unbound_not_run(line) {
        None => "not run: the remote is dormant; a code edit or `squeal run` starts it".to_owned(),
        Some(unbound) => format!("not run: {unbound}"),
    })
}

/// `unboundNotRun(readRemoteSummary(store, worktreeId))`.
pub fn read_unbound_not_run(s: &Snapshot<'_>, wt: &str) -> Result<Option<String>, StoreError> {
    let line = s.meta(&meta_key("remote-summary:", wt))?;
    Ok(line
        .filter(|l| !l.is_empty())
        .and_then(|l| unbound_not_run(&l)))
}

/// `dormantField`: `remoteState` and `remoteLeaseWait` while the remote summary says it is dormant.
pub fn dormant_field(s: &Snapshot<'_>, wt: &str) -> Result<Object, StoreError> {
    let mut o = Object::new();
    let Some(line) = s
        .meta(&meta_key("remote-summary:", wt))?
        .filter(|l| !l.is_empty())
    else {
        return Ok(o);
    };
    if !dormant(&line) {
        return Ok(o);
    }
    o.insert("remoteState", "dormant");
    if let Some(pools) = lease_wait(&line) {
        o.insert("remoteLeaseWait", pools);
    }
    Ok(o)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_dormant_lines_as_the_patterns_do() {
        assert!(dormant("box dormant: no run yet"));
        assert!(dormant("box (pool a, dormant): waiting"));
        assert!(!dormant("box (pool (a), dormant): waiting"));
        assert!(!dormant("box ready: dormant: x"));
        assert!(!dormant(" box dormant: x"));
        assert_eq!(
            lease_wait("box dormant: waiting for lease: a, b"),
            Some("a, b")
        );
        assert_eq!(lease_wait("box dormant: waiting for lease: a\nb"), None);
    }
}
