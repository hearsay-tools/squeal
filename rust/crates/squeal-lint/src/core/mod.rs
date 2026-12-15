//! Findings, identity and evidence (spec 017 D2). Positions never decide a transition.
use squeal_keys::text_hash;
pub use squeal_keys::text_hash::line_hash;
use std::collections::{HashMap, VecDeque};

mod types;
pub use types::*;

/// The fields from ESLint 9 and 10 used to make a finding.
#[derive(Clone, Debug)]
pub struct EslintMessage {
    pub rule_id: Option<String>,
    pub severity: u8,
    pub message: String,
    pub line: Option<u32>,
    pub column: Option<u32>,
}

/// Messages stay in report order. A missing or out-of-range line hashes as empty.
pub fn eslint_findings(messages: &[EslintMessage], text: &str) -> Vec<LintFinding> {
    if messages.is_empty() {
        return vec![];
    }
    let lines: Vec<_> = text.split('\n').collect();
    messages
        .iter()
        .map(|m| {
            let line = m.line.unwrap_or_default();
            let source = line.checked_sub(1).and_then(|i| lines.get(i as usize));
            LintFinding {
                rule: m.rule_id.clone(),
                message: m.message.clone(),
                severity: if m.severity == 2 {
                    LintSeverity::Error
                } else {
                    LintSeverity::Warning
                },
                line,
                column: m.column.unwrap_or_default(),
                line_hash: line_hash(source.unwrap_or(&"")),
            }
        })
        .collect()
}

pub fn finding_message(f: &LintFinding) -> String {
    text_hash::finding_message(f.rule.as_deref(), &f.message)
}

/// The keys crate applies `finding_message` itself, exactly once per finding.
pub fn lint_fingerprint(findings: &[LintFinding]) -> Option<String> {
    let pairs: Vec<_> = findings
        .iter()
        .map(|f| text_hash::Finding {
            rule: f.rule.as_deref(),
            message: &f.message,
        })
        .collect();
    text_hash::lint_fingerprint(&pairs)
}

/// Match by position within each anchor, keeping the original order of the leftovers.
fn unmatched<'a>(
    before: Vec<&'a LintFinding>,
    after: Vec<&'a LintFinding>,
    exact: bool,
) -> (Vec<&'a LintFinding>, Vec<&'a LintFinding>) {
    let anchor = |f: &'a LintFinding| (&f.rule, finding_message(f), exact.then_some(&f.line_hash));
    let mut left = HashMap::new();
    for (index, f) in before.iter().enumerate() {
        left.entry(anchor(f))
            .or_insert_with(VecDeque::new)
            .push_back(index);
    }
    let mut matched = vec![false; before.len()];
    let added = after
        .into_iter()
        .filter(|f| {
            if let Some(i) = left.get_mut(&anchor(f)).and_then(VecDeque::pop_front) {
                matched[i] = true;
                return false;
            }
            true
        })
        .collect();
    let removed = before
        .into_iter()
        .zip(matched)
        .filter_map(|(f, paired)| (!paired).then_some(f))
        .collect();
    (removed, added)
}

/// Prefer the same line text, then accept a changed line with the same diagnostic.
pub fn match_findings(before: &[LintFinding], after: &[LintFinding]) -> FindingDelta {
    let (left, right) = unmatched(before.iter().collect(), after.iter().collect(), true);
    let (removed, added) = unmatched(left, right, false);
    FindingDelta {
        added: added.into_iter().cloned().collect(),
        removed: removed.into_iter().cloned().collect(),
    }
}

/// `None` is unjudged or excluded, `Some(&[])` is a pass. Config changes are summary-only.
pub fn lint_transition(
    before: Option<&[LintFinding]>,
    after: Option<&[LintFinding]>,
    cause: LintCause,
) -> Option<LintChange> {
    use LintChangeKind::*;
    if cause == LintCause::Config {
        return None;
    }
    let kind = match (before, after) {
        (None | Some([]), None | Some([])) => return None,
        (None, _) => FirstSeenFail,
        (Some([]), _) => PassToFail,
        (_, None) => Removed,
        (_, Some([])) => FailToPass,
        (Some(a), Some(b)) => {
            if lint_fingerprint(a) == lint_fingerprint(b) {
                return None;
            }
            let FindingDelta { added, removed } = match_findings(a, b);
            return Some(LintChange {
                kind: FailChanged,
                added,
                removed,
            });
        }
    };
    Some(LintChange {
        kind,
        added: after.unwrap_or_default().to_vec(),
        removed: before.unwrap_or_default().to_vec(),
    })
}
