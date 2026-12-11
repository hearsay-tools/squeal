//! "Since this session started" and whose views `--told` reads (`src/core/delivery/code-since.ts`).

use squeal_store::repos::{self, Consumer, Registration, ShellSession, Trigger};
use squeal_store::{Snapshot, StoreError};

/// The revisions a consumer's changes count in: after `since`, the `(after, upTo]` gaps left out.
/// JavaScript numbers, as the registration row holds them.
#[derive(Debug, Clone, PartialEq)]
pub struct CodeBound {
    pub since: f64,
    pub gaps: Vec<(f64, f64)>,
}

/// Whose registration a bound is: the shell's session's, or the oldest in the worktree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SinceScope {
    Session,
    Oldest,
}

/// `CodeSince`: a bound and whose it is.
#[derive(Debug, Clone, PartialEq)]
pub struct CodeSince {
    pub bound: CodeBound,
    pub scope: SinceScope,
}

/// Whose views `--told` reads: the shell's session's consumers, or every registered one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToldScope {
    Session,
    Worktree,
}

/// `ToldTo`.
#[derive(Debug, Clone, PartialEq)]
pub struct ToldTo {
    pub consumers: Vec<Consumer>,
    pub scope: ToldScope,
}

/// `isOwn`: whether a change at `revision` is the bound's consumer's.
pub fn is_own(bound: &CodeBound, revision: f64) -> bool {
    revision > bound.since
        && !bound
            .gaps
            .iter()
            .any(|&(after, up_to)| revision > after && revision <= up_to)
}

/// `seenUpTo`: a registration made before the daemon's start scan takes in the scan's revision.
fn seen_up_to(
    main: &Snapshot<'_>,
    worktree_id: &str,
    r: Registration,
) -> Result<CodeBound, StoreError> {
    if r.scanned.is_some() {
        return Ok(CodeBound {
            since: r.since,
            gaps: r.gaps,
        });
    }
    let scan = |at: f64| -> Result<f64, StoreError> {
        let next = at + 1.0;
        // `revisions.get(worktreeId, at + 1)`: no stored number is fractional or that large.
        let is_start = next.fract() == 0.0
            && next.abs() < 9.0e15
            && repos::revision(main, worktree_id, next as i64)?
                .is_some_and(|r| r.trigger == Trigger::Start);
        Ok(if is_start { next } else { at })
    };
    let gaps = r
        .gaps
        .iter()
        .map(|&(after, up_to)| Ok((after, scan(up_to)?)))
        .collect::<Result<_, StoreError>>()?;
    Ok(CodeBound {
        since: scan(r.since)?,
        gaps,
    })
}

/// `codeSeenUpTo`: the revisions `consumer`'s changes count in; `None` without a registration.
pub fn code_seen_up_to(
    main: &Snapshot<'_>,
    consumer: &Consumer,
) -> Result<Option<CodeBound>, StoreError> {
    match repos::registration(main, consumer)? {
        None => Ok(None),
        Some(r) => seen_up_to(main, &consumer.worktree_id, r).map(Some),
    }
}

/// The earliest bound of `consumers`, the first on a tie.
fn earliest(main: &Snapshot<'_>, consumers: &[Consumer]) -> Result<Option<CodeBound>, StoreError> {
    let mut best: Option<CodeBound> = None;
    for consumer in consumers {
        if let Some(b) = code_seen_up_to(main, consumer)?
            && best.as_ref().is_none_or(|a| b.since < a.since)
        {
            best = Some(b);
        }
    }
    Ok(best)
}

/// The consumers registered in the worktree, and those of them that are the shell's session.
fn registered_of(
    main: &Snapshot<'_>,
    worktree_id: &str,
    shell: &ShellSession,
) -> Result<(Vec<Consumer>, Vec<Consumer>), StoreError> {
    let registered: Vec<Consumer> = repos::consumers(main, worktree_id)?
        .into_iter()
        .map(|r| r.consumer)
        .collect();
    let own = registered
        .iter()
        .filter(|c| {
            shell.session.as_deref() == Some(c.session_id.as_str())
                && shell
                    .agent
                    .as_ref()
                    .is_none_or(|agent| *agent == c.agent_id)
        })
        .cloned()
        .collect();
    Ok((registered, own))
}

/// `codeSince`: the shell's session's registration, else the oldest registered consumer's.
pub fn code_since(
    main: &Snapshot<'_>,
    worktree_id: &str,
    shell: &ShellSession,
) -> Result<Option<CodeSince>, StoreError> {
    let (registered, own) = registered_of(main, worktree_id, shell)?;
    if let Some(bound) = earliest(main, &own)? {
        return Ok(Some(CodeSince {
            bound,
            scope: SinceScope::Session,
        }));
    }
    Ok(earliest(main, &registered)?.map(|bound| CodeSince {
        bound,
        scope: SinceScope::Oldest,
    }))
}

/// `toldTo`: the shell's session's consumers, else every registered one; `None` when none is.
pub fn told_to(
    main: &Snapshot<'_>,
    worktree_id: &str,
    shell: &ShellSession,
) -> Result<Option<ToldTo>, StoreError> {
    let (registered, own) = registered_of(main, worktree_id, shell)?;
    if !own.is_empty() {
        return Ok(Some(ToldTo {
            consumers: own,
            scope: ToldScope::Session,
        }));
    }
    Ok((!registered.is_empty()).then_some(ToldTo {
        consumers: registered,
        scope: ToldScope::Worktree,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_revisions_are_after_since_and_outside_the_gaps() {
        let b = CodeBound {
            since: 2.0,
            gaps: vec![(4.0, 6.0)],
        };
        let own: Vec<bool> = (1..=8).map(|n| is_own(&b, n as f64)).collect();
        assert_eq!(own, [false, false, true, true, false, false, true, true]);
    }
}
