//! File detail crossing the owner mailbox for service calls. No check names,
//! diagnostics, listing proofs or per-check state survive projection.
use super::Snapshot;
use crate::socket::Refusal;
use squeal_engine::{
    assembly::{FileView, StatusView},
    outcomes::{Known, Outcome},
};
use squeal_scheduler::Phase;

const HOSTS: usize = 2048;

// Internal hook evidence is not serialized. Do not apply the socket's page
// limit to a proof that must include every file or fail closed.
pub(super) fn hook_inventory(files: usize, hosts: usize) -> std::io::Result<()> {
    if files > crate::test_news::FILES || hosts > HOSTS {
        return Err(std::io::ErrorKind::FileTooLarge.into());
    }
    Ok(())
}

fn budget(files: usize, hosts: usize) -> Result<usize, Refusal> {
    if files > 2048 || hosts > HOSTS {
        return Err(Refusal::TooLarge);
    }
    Ok(1024 * 1024)
}

pub type Projected = Snapshot<Result<Detail, Refusal>>;

#[derive(Debug)]
pub struct Detail {
    pub files: Vec<File>,
    pub hosts: Vec<i64>,
    pub withdrawals: u64,
}
#[derive(Debug)]
pub struct File {
    pub edit: Option<(squeal_engine::assembly::EditMove, bool, Option<String>)>,
    pub project: String,
    pub path: String,
    pub key: String,
    pub current: bool,
    pub phase: Option<Phase>,
    /// A wait must never request this file, even while the moment is pending.
    pub awaits_moment: bool,
    pub moment_pending: bool,
    /// Its runs were refused again and again, so its next one waits (032-585).
    pub rests: bool,
    /// Its new failure stands, and it runs once more by itself (032-904).
    pub looks_again: bool,
    /// Somebody writes in this folder, which it lists. A request waits for it (032-1394).
    pub awaits_folder: Option<String>,
    /// Its walk is one of another worktree still (032-1082).
    pub unconfirmed: bool,
    pub known: Option<Counts>,
}
#[derive(Debug, Eq, PartialEq)]
pub struct Counts {
    pub run_id: String,
    pub revision: i64,
    pub recorded_at: i64,
    pub pass: i64,
    pub fail: i64,
    pub skip: i64,
    pub unknown: i64,
    /// Seen in a run, and current at no key: no result of it is saved (032-875).
    pub unsaved: bool,
    /// And it failed, and nothing has changed since (032-1333).
    pub stands: bool,
}

fn counts(k: &Known, key: &str) -> Counts {
    let mut c = Counts {
        run_id: k.run.run_id.clone(),
        revision: k.run.revision,
        recorded_at: k.recorded_at,
        pass: 0,
        fail: 0,
        skip: 0,
        unknown: 0,
        unsaved: false,
        stands: k.stands(key),
    };
    for state in &k.states {
        match state.outcome {
            Outcome::Pass => c.pass += 1,
            Outcome::Fail => c.fail += 1,
            Outcome::Skip => c.skip += 1,
            Outcome::Unknown => c.unknown += 1,
        }
    }
    // Of a run in doubt the failures alone are known (032-1318).
    c.unsaved = k.key.is_none() && (c.unknown == 0 || c.fail > 0);
    c
}

pub(super) fn detail(view: &StatusView<'_>) -> Result<Detail, Refusal> {
    let c = view.control();
    let mut detail = project(c.files, c.hosts, || view.files(), || view.hosts())?;
    detail.withdrawals = view.withdrawals();
    Ok(detail)
}

/// The test files at these paths, in every project that lists one.
pub(super) fn named(view: &StatusView<'_>, names: &[String]) -> Result<Detail, Refusal> {
    let own = |f: &FileView<'_>| names.iter().any(|n| f.path == n);
    told(view, view.files().filter(own).collect())
}

/// These files of the view.
pub(super) fn told(view: &StatusView<'_>, rows: Vec<FileView<'_>>) -> Result<Detail, Refusal> {
    let mut detail = project(rows.len(), 0, || rows.into_iter(), std::iter::empty)?;
    detail.withdrawals = view.withdrawals();
    Ok(detail)
}

fn bytes(f: &FileView<'_>) -> usize {
    f.project.len()
        + f.path.len()
        + f.key.len()
        + f.known.map_or(0, |k| k.run.run_id.len())
        + f.edit.as_ref().map_or(0, |(m, g)| {
            // Three decimal counters and separators per retained stretch.
            g.name.to_string_lossy().len() + m.prior.as_ref().map_or(0, |p| 24 + 64 * p.spans.len())
        })
}

/// Even worst-case JSON escaping (six bytes per input byte) leaves room
/// for the per-row fields and envelope inside the 2 MiB response frame.
pub(super) fn page(
    view: &StatusView<'_>,
    offset: usize,
    selecting: bool,
    paused: impl FnMut() -> bool,
) -> Result<Detail, Refusal> {
    let mut remaining = 192 * 1024usize;
    let rows = view
        .edit_files(selecting, paused)
        .skip(offset)
        .take(1024)
        .take_while(|f| {
            let Some(left) = remaining.checked_sub(bytes(f)) else {
                return false;
            };
            remaining = left;
            true
        });
    let mut detail = project(1024, 0, || rows, std::iter::empty)?;
    if detail.files.is_empty() && offset < view.control().files {
        return Err(Refusal::TooLarge);
    }
    detail.withdrawals = view.withdrawals();
    Ok(detail)
}

pub(crate) fn project<'a, F, H>(
    files: usize,
    hosts: usize,
    rows: impl FnOnce() -> F,
    pids: impl FnOnce() -> H,
) -> Result<Detail, Refusal>
where
    F: Iterator<Item = FileView<'a>>,
    H: Iterator<Item = i64>,
{
    // Escapes and envelope overhead are subject to a separate socket frame limit.
    let mut budget = budget(files, hosts)?;
    let mut admitted = Vec::with_capacity(files);
    for f in rows() {
        budget = budget.checked_sub(bytes(&f)).ok_or(Refusal::TooLarge)?;
        admitted.push(f);
    }
    let files = admitted
        .into_iter()
        .map(|f| File {
            edit: f.edit.map(|(m, g)| {
                let requested = g.index.is_some() && (g.at == "commit" || g.at == "manual");
                (m, g.name != "tests", requested.then(|| g.name.to_string()))
            }),
            project: f.project.to_owned(),
            path: f.path.to_owned(),
            key: f.key.to_owned(),
            current: f.current,
            phase: f.phase,
            awaits_moment: f.awaits_moment,
            moment_pending: f.moment_pending,
            rests: f.rests,
            looks_again: f.looks_again,
            awaits_folder: f.awaits_folder.map(String::from),
            unconfirmed: f.unconfirmed,
            known: f.known.map(|k| counts(k, f.key)),
        })
        .collect();
    Ok(Detail {
        files,
        hosts: pids().collect(),
        withdrawals: 0,
    })
}

#[test]
fn projection_rejects_excess_counts_before_visiting_any_row() {
    for (files, hosts) in [(2049, 0), (1, 2049)] {
        let rows = || (0..files).map(|_| panic!("visited a file before admission"));
        let pids = || (0..hosts).map(|_| panic!("visited a host before admission"));
        assert_eq!(
            project(files, hosts, rows, pids).unwrap_err(),
            Refusal::TooLarge
        );
    }
}

#[test]
fn inclusive_row_and_host_limits() {
    for n in [0, 2048] {
        let rows = || {
            (0..n).map(|_| FileView {
                edit: None,
                project: "p",
                path: "test",
                key: "k",
                known: None,
                current: false,
                phase: None,
                queued: false,
                awaits_moment: false,
                moment_pending: false,
                rests: false,
                looks_again: false,
                awaits_folder: None,
                unconfirmed: false,
            })
        };
        let detail = project(n, n, rows, || 0..n as i64).unwrap();
        assert_eq!(detail.files.len(), n);
        assert!(detail.hosts.into_iter().eq(0..n as i64));
    }
}

#[test]
fn byte_budget_is_shared_across_files_and_counts_utf8_and_run_ids_only() {
    use squeal_engine::outcomes::{Check, Provenance, State};
    let history = Known {
        key: Some("stale".into()),
        run: Provenance {
            worktree: "wt".into(),
            run_id: "r".into(),
            revision: 1,
            commit: None,
            dirty: false,
        },
        recorded_at: 4,
        seen_at: None,
        remote: None,
        states: vec![State {
            check: Check::File,
            outcome: Outcome::Fail,
            duration_ms: None,
            location: None,
            summary: Some("not projected".into()),
            fingerprint: None,
        }],
    };
    // Each row costs 2 + (512 KiB - 4) + 1 + 1. History text costs nothing.
    let path = "x".repeat(512 * 1024 - 4);
    let render = |k: &Known| {
        project(
            2,
            0,
            || {
                (0..2).map(|i| FileView {
                    edit: None,
                    project: "é",
                    path: &path,
                    key: "k",
                    current: false,
                    phase: Some(Phase::Settled),
                    queued: false,
                    awaits_moment: false,
                    moment_pending: false,
                    rests: false,
                    looks_again: false,
                    awaits_folder: None,
                    unconfirmed: false,
                    known: Some(if i == 0 { &history } else { k }),
                })
            },
            std::iter::empty,
        )
    };
    let accepted = render(&history).unwrap();
    assert_eq!(accepted.files[1].known.as_ref().unwrap().fail, 1);
    let mut longer = history.clone();
    longer.run.run_id.push('2');
    assert_eq!(render(&longer).unwrap_err(), Refusal::TooLarge);
}
