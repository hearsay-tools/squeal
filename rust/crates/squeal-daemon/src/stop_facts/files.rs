use super::*;
use news::{CheckId, Outcome, Validity};
use squeal_scheduler::Phase;
use squeal_states::{model::Validity as Stored, states::class_of};
use squeal_store::repos::PendingPhase;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Default)]
struct File {
    key: Option<Option<J>>,
    pending: bool,
    queued: bool,
    undelivered: bool,
}
struct Delta {
    file: J,
    first: bool,
    retired: bool,
    observed: u64,
}
#[derive(Default)]
pub(super) struct Files<'a> {
    rows: BTreeMap<J, File>,
    delta: Vec<Delta>,
    pub open: Vec<&'a str>,
    pub open_files: Vec<J>,
    pub untold: Vec<&'a str>,
    pub indices: Vec<usize>,
    pub current_failure: bool,
    pub undelivered_failure: bool,
    pub refining: bool,
    pub fast_pending: bool,
    pub lane_pending: bool,
    running: HashSet<&'a str>,
    pending: HashMap<&'a str, u64>,
}
fn identity(c: &CheckId) -> (u8, &J, &J, Option<&J>) {
    match c {
        CheckId::Test {
            project,
            test_path,
            full_name,
        } => (0, project, test_path, Some(full_name)),
        CheckId::File { project, test_path } => (1, project, test_path, None),
        CheckId::Setup { project, test_path } => (2, project, test_path, None),
    }
}
fn id(c: &CheckId) -> J {
    let (_, project, path, _) = identity(c);
    squeal_text::js![project, "\0", path]
}

pub(super) fn read<'a>(
    policy: &'a Policy,
    i: &Inputs<'_>,
    snapshot: &news::Snapshot<'_>,
    mut recorded: Option<(&[RecordedClass], &mut Recorded)>,
) -> Result<Files<'a>> {
    let mut files = Files {
        refining: i.status.header.pending || i.engine.is_some_and(|e| e.refining),
        ..Default::default()
    };
    let prior: HashMap<_, _> = snapshot
        .view
        .iter()
        .filter(|v| v.seen.outcome == Outcome::Fail)
        .map(|v| (identity(&v.check), v.seen.fingerprint.as_ref()))
        .collect();
    // test_news demotes all checks of a queued file to Pending. end_turn
    // distinguishes a real pending check from just a key waiting for a run.
    for (name, f) in &i.status.states.files {
        if f.all.has(Stored::Pending) {
            files
                .rows
                .entry(J::from(name.as_str()))
                .or_default()
                .pending = true;
        }
    }
    // The failures that the policy's text calls known. One of a file that runs
    // again is among them up to the new result, and is not current for a
    // required group (032-1057).
    let known = i.status.known.iter();
    let known: HashSet<_> = known
        .filter(|f| snapshot.fresh && f.validity == Validity::Current)
        .map(|f| identity(&f.check))
        .collect();
    let mut matched = HashMap::<J, i64>::new();
    let untold = if recorded.is_some() {
        recorded::untold
    } else {
        stop::untold
    };
    for (index, state) in snapshot.states.iter().enumerate() {
        let valid = if let Some((stored, facts)) = &mut recorded {
            facts.check(index, state, stored[index]);
            stored[index] == RecordedClass::Matched
        } else {
            snapshot.fresh && state.validity == Validity::Current
        };
        if !valid {
            files.current_failure |= recorded.is_none()
                && state.seen.outcome == Outcome::Fail
                && known.contains(&identity(&state.check));
            continue;
        }
        *matched.entry(id(&state.check)).or_default() += 1;
        if state.seen.outcome != Outcome::Fail {
            continue;
        }
        files.current_failure = true;
        let check = identity(&state.check);
        let owner = policy.groups.group_of(
            check.1.as_str().ok_or(Error::InvalidQuery)?,
            &check.2.units().collect::<Vec<_>>(),
        );
        if owner.stop_requires
            && untold(
                snapshot.roots,
                state.seen.fingerprint.as_ref(),
                prior.get(&check).copied(),
            )
        {
            files
                .untold
                .push(owner.name.as_str().ok_or(Error::InvalidQuery)?);
            files.indices.push(index);
        }
    }
    if snapshot.fresh
        && i.engine
            .is_none_or(|e| e.files.len() != i.status.keys.len())
    {
        return Err(Error::InvalidQuery);
    }
    for (index, key) in i.status.keys.iter().enumerate() {
        let id = key.id();
        let own = i.status.states.file(&id).map(|s| &s.all);
        let class = class_of(Some(key), own);
        let name = J::from(id);
        let closed = if let Some((_, facts)) = &mut recorded {
            // classifySlowFiles uses *all* stored checks, even setup. A retry
            // at K keeps its idle obligation but does not reopen a matched file.
            let all = own.is_some_and(|t| t.count > 0 && matched.get(&name) == Some(&t.count));
            facts.files.add(match class {
                Stored::Pending => RecordedClass::Pending,
                Stored::Unknown => RecordedClass::Unknown,
                _ if all => RecordedClass::Matched,
                _ => RecordedClass::Stale,
            });
            all
        } else {
            if (class == Stored::Current) != matched.contains_key(&name) {
                return Err(Error::InvalidQuery);
            }
            class == Stored::Current
        };
        let row = files.rows.entry(name.clone()).or_default();
        row.key = Some(key.key.as_deref().map(J::from));
        row.queued = key.pending.is_some();
        let f = &key.test_file;
        let group = policy
            .groups
            .group_of(&f.project, &f.path.encode_utf16().collect::<Vec<_>>());
        let owner = group.name.as_str().ok_or(Error::InvalidQuery)?;
        let mut running = key.pending == Some(PendingPhase::Running);
        if let Some(engine) = i.engine {
            let live = if snapshot.fresh {
                engine.files.get(index)
            } else {
                engine
                    .files
                    .binary_search_by(|l| (&l.project, &l.path).cmp(&(&f.project, &f.path)))
                    .ok()
                    .map(|n| &engine.files[n])
            };
            if let Some(l) = live {
                if snapshot.fresh
                    && (l.project != f.project
                        || l.path != f.path
                        || l.owner.as_deref() != Some(owner)
                        || l.required != group.stop_requires
                        || key.key.as_deref() != l.keyed.then_some(l.key.as_str())
                        || l.current != closed)
                {
                    return Err(Error::InvalidQuery);
                }
                running |= matches!(l.phase, Some(Phase::Running(_)));
                row.queued |= running || l.phase == Some(Phase::Queued);
            }
        }
        if class == Stored::Pending || (row.queued && key.key.is_some()) {
            *files.pending.entry(owner).or_default() += 1;
            if owner == squeal_policy::TESTS_GROUP {
                files.fast_pending = true;
            } else {
                files.lane_pending = true;
            }
        }
        if group.stop_requires && !closed {
            if running {
                files.running.insert(owner);
            }
            files.open.push(owner);
            files.open_files.push(name);
        }
    }
    for e in news::plan(snapshot, None).entries {
        let file = id(e.check);
        files.rows.entry(file.clone()).or_default().undelivered = true;
        files.undelivered_failure |= e.state.is_some_and(|s| s.seen.outcome == Outcome::Fail);
        files.delta.push(Delta {
            file,
            first: e.from.is_none(),
            retired: e.kind == news::Kind::FailRetired,
            observed: unsigned(e.observed_at)?,
        });
    }
    Ok(files)
}
impl Files<'_> {
    pub fn borrow(&self) -> stop::Files<'_> {
        self.rows
            .iter()
            .map(|(id, f)| {
                (
                    id,
                    stop::File {
                        key: f.key.as_ref().map(Option::as_ref),
                        pending_check: f.pending,
                        queued: f.queued,
                        undelivered: f.undelivered,
                    },
                )
            })
            .collect()
    }
    pub fn entries(&self) -> Vec<stop::Delta<'_>> {
        self.delta
            .iter()
            .map(|e| stop::Delta {
                file: &e.file,
                first: e.first,
                retired: e.retired,
                observed_at: e.observed,
            })
            .collect()
    }
    pub fn pending_before<'a>(
        &self,
        policy: &'a Policy,
        group: &str,
    ) -> (bool, Vec<(&'a str, u64)>) {
        let after = policy
            .groups
            .groups()
            .iter()
            .find(|g| g.name == group)
            .into_iter()
            .flat_map(|g| &g.after)
            .filter_map(J::as_str)
            .map(|name| (name, self.pending.get(name).copied().unwrap_or(0)))
            .collect();
        (self.running.contains(group), after)
    }
}
