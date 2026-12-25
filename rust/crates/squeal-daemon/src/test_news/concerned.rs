//! The files that can have news for one consumer (032-577). Every check of any
//! other file is told as it is recorded: a passing one by the mark, a skipped
//! or unknown one by its row. The planner says and writes nothing about those,
//! so a read without them decides the same.
use super::*;
use rusqlite::params;

/// `?5`: a told failure that has not changed is no news either. A message
/// needs its file all the same, to say what still fails there. The planner
/// sees only the steps after `told_at`, from the newest back.
const FILES_SQL: &str = "WITH news(id) AS (
    SELECT s.check_id FROM known_states s INDEXED BY known_states_non_pass
    LEFT JOIN consumer_views v ON v.worktree_id=?1 AND v.session_id=?2 AND v.agent_id=?3 AND v.check_id=s.check_id
    WHERE s.worktree_id=?1 AND s.outcome!='pass' AND NOT (v.outcome IS s.outcome AND (s.outcome!='fail'
        OR ?5 AND v.fingerprint IS s.fingerprint AND coalesce((SELECT t.at FROM transitions t
            WHERE t.worktree_id=?1 AND t.check_id=s.check_id ORDER BY t.id DESC LIMIT 1),0)<=v.told_at))
    UNION SELECT v.check_id FROM consumer_views v
    LEFT JOIN known_states s ON s.worktree_id=?1 AND s.check_id=v.check_id
    WHERE v.worktree_id=?1 AND v.session_id=?2 AND v.agent_id=?3 AND s.outcome IS NOT v.outcome
    UNION SELECT check_id FROM state_born WHERE worktree_id=?1 AND id>?4)
SELECT DISTINCT c.project,c.test_path FROM news LEFT JOIN checks c USING(id)";

/// Each failure that is not told yet, then each told one that passes now. A
/// lapsed mark or a first pass is no entry of a message.
const UNTOLD_SQL: &str = "WITH news(id,fixed,print) AS (
    SELECT s.check_id,0,s.fingerprint FROM known_states s INDEXED BY known_states_non_pass
    LEFT JOIN consumer_views v ON v.worktree_id=?1 AND v.session_id=?2 AND v.agent_id=?3 AND v.check_id=s.check_id
    WHERE s.worktree_id=?1 AND s.outcome!='pass' AND s.outcome='fail' AND NOT (v.outcome IS 'fail' AND v.fingerprint IS s.fingerprint
        AND coalesce((SELECT t.at FROM transitions t
            WHERE t.worktree_id=?1 AND t.check_id=s.check_id ORDER BY t.id DESC LIMIT 1),0)<=v.told_at)
    UNION ALL SELECT v.check_id,1,s.fingerprint FROM consumer_views v
    JOIN known_states s ON s.worktree_id=?1 AND s.check_id=v.check_id
    WHERE v.worktree_id=?1 AND v.session_id=?2 AND v.agent_id=?3 AND v.outcome='fail' AND s.outcome='pass')
SELECT c.project,c.test_path,id,fixed,print FROM news JOIN checks c USING(id) ORDER BY fixed,1,2,id";

/// The files, and their news, that one hook can read, prove and tell in its
/// time, also on a slow machine (032-662). It reads whole files, and one always.
const MOST: (usize, usize) = (250, 1500);

pub(super) fn most() -> (usize, usize) {
    #[cfg(test)]
    if let n @ 1.. = super::cache::PART.get() {
        return (n, n);
    }
    MOST
}

/// The news of the files that a hook has no time to read. Its message counts
/// them, as it counts the failures of a read file that have no room in it, and
/// so they are told: their fix or another failure is news again.
#[derive(Default)]
pub(crate) struct Rest {
    pub files: HashSet<TestFileRef>,
    pub checks: Vec<(i64, Entry)>,
    /// All known failures of the files that were not read, told ones too.
    pub failing: news::Unread,
}

impl Rest {
    pub fn count(&self, outcome: Outcome) -> usize {
        let same = |c: &&(i64, Entry)| c.1.outcome == outcome;
        self.checks.iter().filter(same).count()
    }
}

/// More news than one hook can read: the files that it reads, failures first,
/// and the rest, which has no fix where `fixes` cannot be told. None where one
/// hook can read them all.
pub(super) fn part(
    tx: &Transaction<'_>,
    pin: &Pin,
    at: i64,
    fixes: bool,
) -> Result<Option<(HashSet<TestFileRef>, Rest)>> {
    let c = pin.key().identity();
    let mut q = tx.prepare(UNTOLD_SQL)?;
    let mut rows = q.query(params![c.worktree_id, c.session_id, c.agent_id])?;
    let (mut read, mut rest, mut more) = (HashSet::new(), Rest::default(), false);
    let ((files, checks), mut news) = (most(), 0);
    while let Some(r) = rows.next()? {
        let text = |i| r.get_ref(i)?.as_str().map_err(Error::from);
        let (file, fixed) = (TestFileRef::new(text(0)?, text(1)?), r.get(3)?);
        if read.contains(&file) || read.len() < files && news < checks {
            news += 1;
            read.insert(file);
            continue;
        }
        more = true;
        if fixed && !fixes {
            continue;
        }
        let entry = Entry {
            outcome: if fixed { Outcome::Pass } else { Outcome::Fail },
            fingerprint: r.get(4)?,
            told_at: at,
        };
        rest.checks.push((r.get(2)?, entry));
        rest.files.insert(file);
    }
    Ok(more.then_some((read, rest)))
}

/// The known failures of the files that `read` leaves out.
pub(super) fn unread(tx: &Transaction<'_>, pin: &Pin, read: &Read) -> Result<news::Unread> {
    let sql = "SELECT count(*),count(DISTINCT c.project||char(0)||c.test_path) FROM known_states s
        JOIN checks c ON c.id=s.check_id WHERE s.worktree_id=? AND s.outcome='fail'";
    let wt = &pin.key().identity().worktree_id;
    let count = |r: &rusqlite::Row<'_>| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?));
    let (checks, files) = tx.query_row(sql, [wt], count)?;
    let states = read.rows.states.iter();
    let failing = states.filter(|s| s.seen.outcome == news::Outcome::Fail);
    let names: Vec<_> = failing.map(|s| identity(&s.check)).collect();
    let own: HashSet<_> = names
        .iter()
        .map(|(_, project, path, _)| (project, path))
        .collect();
    Ok(news::Unread {
        files: (files as usize).saturating_sub(own.len()),
        checks: (checks as usize).saturating_sub(names.len()),
    })
}

/// None where the store cannot say: without the marks every check is one.
pub(super) fn files(
    tx: &Transaction<'_>,
    pin: &Pin,
    changed_only: bool,
) -> Result<Option<HashSet<TestFileRef>>> {
    let Some(mark) = pin.told_up_to(tx)? else {
        return Ok(None);
    };
    let c = pin.key().identity();
    let mut q = tx.prepare(FILES_SQL)?;
    let rows = q.query_map(
        params![c.worktree_id, c.session_id, c.agent_id, mark, changed_only],
        |r| {
            Ok(TestFileRef::new(
                r.get_ref(0)?.as_str()?,
                r.get_ref(1)?.as_str()?,
            ))
        },
    )?;
    rows.collect::<Result<_>>().map(Some)
}

/// What a hook that tells nothing leaves of the tests.
pub(crate) enum Silence {
    Nothing,
    /// First passes, which are told by the mark alone (032-623). Only the
    /// writer that finds the same rows may set it.
    Passes(Box<Prepared>),
}

/// None where the whole read would plan an entry or any other mark, and on any
/// doubt.
pub(crate) fn silence(
    tx: &Transaction<'_>,
    pin: &Pin,
    at: i64,
    roots: &news::TempRoots,
) -> Result<Option<Silence>> {
    let Some(files) = files(tx, pin, true)? else {
        return Ok(None);
    };
    if files.is_empty() {
        return Ok(Some(Silence::Nothing));
    }
    if part(tx, pin, at, true)?.is_some() {
        return Ok(None);
    }
    // An unproved result, a withheld one or a fingerprint of older rules: the
    // planner decides.
    let read = cache::limited(tx, pin, at, files, None, false)?;
    let plan = news::plan(&read.snapshot(roots), None);
    let news::Patch {
        writes,
        removals,
        advance,
    } = &plan.patch;
    if !plan.entries.is_empty() || !writes.is_empty() || !removals.is_empty() {
        return Ok(None);
    }
    if advance.is_none() {
        return Ok(Some(Silence::Nothing));
    }
    let patch = plan.patch;
    Ok(Some(Silence::Passes(Box::new(read.prepare(patch)?))))
}
