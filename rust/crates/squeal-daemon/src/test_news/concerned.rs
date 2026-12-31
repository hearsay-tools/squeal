//! The files that can have news for one consumer (032-577). Every check of any
//! other file is told as it is recorded: a passing one by the mark, a skipped
//! or unknown one by its row. The planner says and writes nothing about those,
//! so a read without them decides the same. First passes are not read either:
//! the store can say that there are some, and the mark tells them all (032-685).
use super::*;
use crate::context::Doubt;
use rusqlite::params;

/// `?4`: a told failure that has not changed is no news either. A message
/// needs its file all the same, to say what still fails there. The planner
/// sees only the steps after `told_at`, from the newest back.
const FILES_SQL: &str = "WITH news(id) AS (
    SELECT s.check_id FROM main.known_states s INDEXED BY known_states_non_pass
    LEFT JOIN consumer_views v ON v.worktree_id=?1 AND v.session_id=?2 AND v.agent_id=?3 AND v.check_id=s.check_id
    WHERE s.worktree_id=?1 AND s.outcome!='pass' AND NOT (v.outcome IS s.outcome AND (s.outcome!='fail'
        OR ?4 AND v.fingerprint IS s.fingerprint AND coalesce((SELECT t.at FROM transitions t
            WHERE t.worktree_id=?1 AND t.check_id=s.check_id ORDER BY t.id DESC LIMIT 1),0)<=v.told_at))
    UNION SELECT v.check_id FROM consumer_views v
    LEFT JOIN known_states s ON s.worktree_id=?1 AND s.check_id=v.check_id
    WHERE v.worktree_id=?1 AND v.session_id=?2 AND v.agent_id=?3 AND s.outcome IS NOT v.outcome)
SELECT DISTINCT c.project,c.test_path FROM news LEFT JOIN checks c USING(id)";

/// Each failure that is not told yet, then each told one that passes now. A
/// lapsed mark or a first pass is no entry of a message.
const UNTOLD_SQL: &str = "WITH news(id,fixed,print) AS (
    SELECT s.check_id,0,s.fingerprint FROM main.known_states s INDEXED BY known_states_non_pass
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
    let sql =
        "SELECT count(*),count(DISTINCT c.project||char(0)||c.test_path) FROM main.known_states s
        INDEXED BY known_states_non_pass JOIN checks c ON c.id=s.check_id
        WHERE s.worktree_id=? AND s.outcome!='pass' AND s.outcome='fail'";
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
    if pin.told_up_to(tx)?.is_none() {
        return Ok(None);
    }
    let c = pin.key().identity();
    let mut q = tx.prepare(FILES_SQL)?;
    let rows = q.query_map(
        params![c.worktree_id, c.session_id, c.agent_id, changed_only],
        |r| {
            Ok(TestFileRef::new(
                r.get_ref(0)?.as_str()?,
                r.get_ref(1)?.as_str()?,
            ))
        },
    )?;
    rows.collect::<Result<_>>().map(Some)
}

/// Results that are new since the mark `(from, up to]`, by the order of their
/// births. `+` keeps SQLite from a walk over all births of the worktree.
const FIRST_SQL: &str = "SELECT EXISTS(SELECT 1 FROM state_born b
    JOIN known_states s ON s.worktree_id=?1 AND s.check_id=b.check_id AND s.outcome='pass'
    WHERE b.id>?4 AND b.id<=?5 AND +b.worktree_id=?1 AND NOT EXISTS (SELECT 1 FROM consumer_views v
        WHERE v.worktree_id=?1 AND v.session_id=?2 AND v.agent_id=?3 AND v.check_id=b.check_id))";

/// A mark up to `?5` would tell such a one as passed.
const OTHER_SQL: &str =
    "SELECT s.check_id FROM main.known_states s INDEXED BY known_states_non_pass
    JOIN state_born b ON b.worktree_id=?1 AND b.check_id=s.check_id AND b.id>?4 AND b.id<=?5
    WHERE s.worktree_id=?1 AND s.outcome!='pass' AND NOT EXISTS (SELECT 1 FROM consumer_views v
        WHERE v.worktree_id=?1 AND v.session_id=?2 AND v.agent_id=?3 AND v.check_id=s.check_id)";

/// Births after the mark of a consumer, up to the newest that its read saw.
#[derive(Clone, Copy)]
pub(super) struct Births(i64, i64);

impl Births {
    /// Those that hold a first pass which this consumer has no row of.
    pub fn of(tx: &Transaction<'_>, view: &View) -> Result<Option<Self>> {
        let (pin, mark, _) = view.retained();
        let mark = mark.and_then(|m| m["mark"].as_i64());
        let Some(births) = mark.zip(view.high()).map(|(m, high)| Self(m, high)) else {
            return Ok(None);
        };
        let c = pin.key().identity();
        let born = params![c.worktree_id, c.session_id, c.agent_id, births.0, births.1];
        let first: bool = tx.query_row(FIRST_SQL, born, |r| r.get(0))?;
        Ok(first.then_some(births))
    }

    /// Whether the mark may pass them all: each that is no pass has its row, or
    /// is `given` one with the mark.
    pub fn plain(self, tx: &Transaction<'_>, pin: &Pin, given: &[i64]) -> Result<bool> {
        let c = pin.key().identity();
        let born = params![c.worktree_id, c.session_id, c.agent_id, self.0, self.1];
        let mut q = tx.prepare(OTHER_SQL)?;
        let mut rows = q.query(born)?;
        while let Some(r) = rows.next()? {
            if given.binary_search(&r.get(0)?).is_err() {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

/// What the whole read would find.
pub(crate) enum Owed {
    /// No entry and no mark.
    Nothing,
    /// What counts as told though no message says it: first passes (032-623),
    /// and a skip, an UNKNOWN or an end of a check that is no news (032-625).
    /// Only the writer that finds the same rows may store it.
    Marks(Box<Prepared>),
    /// Entries, all of tests that pass now (032-640).
    Fixes,
    /// Entries, all of tests that became UNKNOWN. Nothing is marked beside it.
    Unknown,
    /// Anything else, and any doubt.
    Other(Doubt),
}

pub(crate) fn owed(
    tx: &Transaction<'_>,
    pin: &Pin,
    at: i64,
    roots: &news::TempRoots,
) -> Result<Owed> {
    let Some(files) = files(tx, pin, true)? else {
        return Ok(Owed::Other("a session without a mark"));
    };
    if files.is_empty() {
        // Its marks speak of no check by name.
        return passes(tx, pin.view_of(tx, Some(HashSet::new()))?, at);
    }
    if part(tx, pin, at, true)?.is_some() {
        return Ok(Owed::Other("more news of tests than one hook reads"));
    }
    // An unproved result, a withheld one or a fingerprint of older rules: the
    // planner decides.
    let read = cache::limited(tx, pin, at, files, None, false)?;
    let news::Plan { entries, patch, .. } = news::plan(&read.snapshot(roots), None);
    if !entries.is_empty() {
        let passes = |e: &news::Entry<'_>| {
            let state = e.state;
            state.is_some_and(|s| s.seen.outcome == news::Outcome::Pass)
        };
        return Ok(if entries.iter().all(passes) {
            Owed::Fixes
        } else if entries.iter().all(|e| e.kind == news::Kind::ToUnknown) {
            Owed::Unknown
        } else {
            Owed::Other("news of tests")
        });
    }
    marks(tx, read, patch)
}

/// The rows that a patch without an entry writes, and the first passes.
fn marks(tx: &Transaction<'_>, read: Read, mut patch: news::Patch) -> Result<Owed> {
    // The store says it for the files too that the read leaves out.
    patch.advance = None;
    if patch == news::Patch::default() {
        return passes(tx, read.prior, read.at);
    }
    let (births, at) = (Births::of(tx, &read.prior)?, read.at);
    let mut marks = read.prepare(patch)?;
    marks.advance = births.map(|_| at);
    marks.guard.births = births;
    marks.guard.given = marks.updates.iter().map(|(id, _)| *id).collect();
    marks.guard.given.sort_unstable();
    Ok(Owed::Marks(Box::new(marks)))
}

/// No result is read for it, here or in the writer. With 47,000 of them a hook
/// had no time for that, and each next hook began anew (032-685).
fn passes(tx: &Transaction<'_>, view: View, at: i64) -> Result<Owed> {
    let Some(births) = Births::of(tx, &view)? else {
        return Ok(Owed::Nothing);
    };
    let mut guard = Guard::new(view.retained().0, false);
    guard.births = Some(births);
    guard.epoch = crate::writer::epoch(tx).map_or_else(Weak::new, |e| Arc::downgrade(&e));
    Ok(Owed::Marks(Box::new(Prepared {
        view,
        updates: vec![],
        advance: Some(at),
        guard,
    })))
}

/// The only news before an edit: a test that passed and now fails.
pub(crate) fn regression(entry: &news::Entry<'_>) -> bool {
    entry.kind == news::Kind::PassToFail
}

/// Whether the whole read would find no regression. False on any doubt.
pub(crate) fn no_regression(
    tx: &Transaction<'_>,
    pin: &Pin,
    at: i64,
    roots: &news::TempRoots,
) -> Result<bool> {
    let Some(files) = files(tx, pin, true)? else {
        return Ok(false);
    };
    if files.is_empty() {
        return Ok(true);
    }
    // The whole read tells them, and has no time for a second one (032-662).
    if part(tx, pin, at, true)?.is_some() {
        return Ok(false);
    }
    let read = cache::limited(tx, pin, at, files, None, false)?;
    let plan = news::plan(&read.snapshot(roots), Some(&regression));
    Ok(plan.entries.is_empty() && plan.patch == news::Patch::default())
}
