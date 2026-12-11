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
