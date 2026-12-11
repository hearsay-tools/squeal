//! The remote's line and `containers` (`remoteOf` in `src/core/status/remote-status.ts`,
//! `containersOf` in `container-status.ts`), and the dormant remote's not-run text that
//! `unknownTestFiles` reads (`dormantNotRun`).

use squeal_json::Object;
use squeal_keys::js::is_js_whitespace;
use squeal_store::{Snapshot, StoreError};

/// A `meta` value that is set and not empty.
fn line(s: &Snapshot<'_>, key: &str) -> Result<Option<String>, StoreError> {
    Ok(s.meta(key)?.filter(|text| !text.is_empty()))
}

/// The daemon's remote summary line of `worktree_id` (`readRemoteSummary`).
pub fn remote_summary(s: &Snapshot<'_>, worktree_id: &str) -> Result<Option<String>, StoreError> {
    line(s, &format!("remote-summary:{worktree_id}"))
}

/// `remoteOf`: `remote`, `remoteState` (`dormant`) and `remotePool`, read only beside a line.
pub fn remote_of(s: &Snapshot<'_>, worktree_id: &str) -> Result<Object, StoreError> {
    let mut out = Object::new();
    let Some(summary) = remote_summary(s, worktree_id)? else {
        return Ok(out);
    };
    let pool = line(s, &format!("remote-pool:{worktree_id}"))?;
    let dormant = is_dormant(&summary);
    out.insert("remote", summary);
    if dormant {
        out.insert("remoteState", "dormant");
    }
    if let Some(pool) = pool {
        out.insert("remotePool", pool);
    }
    Ok(out)
}

/// `containersOf`: the daemon's container summary line, when it has one.
pub fn containers_of(s: &Snapshot<'_>, worktree_id: &str) -> Result<Object, StoreError> {
    let mut out = Object::new();
    if let Some(text) = line(s, &format!("container-summary:{worktree_id}"))? {
        out.insert("containers", text);
    }
    Ok(out)
}

/// `summaryFacts(line).dormant`: `DORMANT_LINE`, `/^\S+ (?:dormant|\([^()]*, dormant\)): /`.
/// `\S+` takes the whole leading run of non-space characters, since a space must follow it.
pub fn is_dormant(line: &str) -> bool {
    let word = line.find(is_js_whitespace).unwrap_or(line.len());
    if word == 0 {
        return false;
    }
    let Some(rest) = line[word..].strip_prefix(' ') else {
        return false;
    };
    if rest.starts_with("dormant: ") {
        return true;
    }
    let Some(inside) = rest.strip_prefix('(') else {
        return false;
    };
    let Some(close) = inside.find(['(', ')']) else {
        return false;
    };
    inside[close..].starts_with("): ") && inside[..close].ends_with(", dormant")
}

/// `leaseWaitOf`: the pools a dormant stack waits on (`LEASE_WAIT`,
/// `/^\S+ dormant: waiting for lease: (.*)$/`).
fn lease_wait(line: &str) -> Option<&str> {
    let rest = after_word(line)?.strip_prefix("dormant: waiting for lease: ")?;
    // `.` stops at a line terminator, and `$` without `m` is the end of the input.
    (!rest.contains(['\n', '\r', '\u{2028}', '\u{2029}'])).then_some(rest)
}

/// `noPoolFree`: `/^\S+ dormant: no pool free \((.*)\); not run until the next code edit or
/// squeal run/`, greedy: the last `); not run until ...` on the first line.
fn no_pool_free(line: &str) -> Option<&str> {
    let rest = after_word(line)?.strip_prefix("dormant: no pool free (")?;
    let first = rest
        .find(['\n', '\r', '\u{2028}', '\u{2029}'])
        .map_or(rest, |end| &rest[..end]);
    let tail = "); not run until the next code edit or squeal run";
    let end = first.rfind(tail)?;
    Some(&rest[..end])
}

/// The rest of `line` after `^\S+ `.
fn after_word(line: &str) -> Option<&str> {
    let word = line.find(is_js_whitespace).unwrap_or(line.len());
    if word == 0 {
        return None;
    }
    line[word..].strip_prefix(' ')
}

/// `dormantNotRun(readRemoteFacts(...))`: why a keyed file of a dormant worktree is not run;
/// `None` while the remote is not dormant.
pub fn dormant_not_run(summary: Option<&str>) -> Option<String> {
    let line = summary?;
    if !is_dormant(line) {
        return None;
    }
    // `unboundNotRun`: a lease wait first, then no pool free.
    let unbound = match (lease_wait(line), no_pool_free(line)) {
        (Some(pools), _) => Some(format!(
            "the remote is dormant, waiting for a lease ({pools}); it runs once a lease is claimed"
        )),
        (None, Some(pools)) => Some(format!(
            "no pool is free ({pools}); it is not run until the next code edit or squeal run"
        )),
        (None, None) => None,
    };
    Some(match unbound {
        None => "not run: the remote is dormant; a code edit or `squeal run` starts it".to_owned(),
        Some(text) => format!("not run: {text}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dormant_lines_as_the_pattern_reads_them() {
        assert!(is_dormant("agent37 dormant: starts on first code edit"));
        assert!(is_dormant("stack (local, lan-1, dormant): x"));
        assert!(!is_dormant(" dormant: x"));
        assert!(!is_dormant("a  dormant: x"));
        assert!(!is_dormant("stack (a(b), dormant): x"));
        assert!(!is_dormant("stack (a, dormant) : x"));
        assert!(
            is_dormant("a\u{85}b dormant: x"),
            "U+0085 is no JavaScript space"
        );
        assert!(!is_dormant("a\u{feff}b dormant: x"), "U+FEFF is one");
        assert_eq!(
            no_pool_free(
                "stack dormant: no pool free (a (x); b); not run until the next code edit or squeal run (whenFull \"not-run\")"
            ),
            Some("a (x); b")
        );
        assert_eq!(
            lease_wait("stack dormant: waiting for lease: local 2/2"),
            Some("local 2/2")
        );
        assert_eq!(lease_wait("stack dormant: waiting for lease: a\nb"), None);
    }
}
