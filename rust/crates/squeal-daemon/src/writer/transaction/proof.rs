//! Test builds hold each job to what it says of the keys and states of files.
//! The store's own triggers give a worktree a new marker with every write to
//! them, whoever writes. Another process's write ends the proof before.
use super::*;
use std::collections::BTreeMap;

type Markers = BTreeMap<String, String>;

thread_local! {
    /// At the end of the last job. This thread is the store's only writer.
    static LAST: RefCell<Option<Markers>> = const { RefCell::new(None) };
}

fn read(tx: &Transaction<'_>) -> rusqlite::Result<Markers> {
    tx.prepare("SELECT substr(key,15),value FROM meta WHERE key GLOB 'states-marker.*'")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect()
}

/// `None`: no worktree is proven, so there is nothing to keep.
pub fn before(tx: &Transaction<'_>, epoch: Option<&Epoch>) -> rusqlite::Result<Option<Markers>> {
    let last = LAST.take();
    let Some(epoch) = epoch.filter(|e| !e.verified.is_empty()) else {
        return Ok(None);
    };
    let now = read(tx)?;
    for wt in last.iter().flat_map(|_| &epoch.verified) {
        let was = last.as_ref().and_then(|l| l.get(&**wt));
        assert!(
            was == now.get(&**wt),
            "a write outside the writer's jobs left the proof of {wt}"
        );
    }
    Ok(Some(now))
}

pub fn after(
    tx: &Transaction<'_>,
    before: Option<Markers>,
    root: &str,
    effect: &Effect,
) -> rusqlite::Result<()> {
    let Some(before) = before.filter(|_| !matches!(effect, Effect::Unknown)) else {
        return Ok(());
    };
    let now = read(tx)?;
    for wt in before.keys().chain(now.keys()) {
        assert!(
            before.get(wt) == now.get(wt) || effect.classifies(root, wt),
            "writer job changed keys or states of {wt} and does not say so"
        );
    }
    LAST.set(Some(now));
    Ok(())
}

#[test]
#[should_panic(expected = "left the proof of w")]
fn a_write_outside_the_jobs_is_seen_by_the_next_job() {
    let (_tmp, _scratch, store) = store();
    let mut db = store.writer(true).unwrap();
    let tx = db.transaction().unwrap();
    let mut epoch = Epoch::default();
    epoch.verified.insert("w".into());
    for _ in 0..2 {
        let held = before(&tx, Some(&epoch)).unwrap();
        assert!(held.is_some());
        after(&tx, held, "w", &Effect::Settlement).unwrap();
    }
    let sql = "INSERT INTO main.test_file_keys VALUES('w','p','x.js','A',1,NULL)";
    tx.execute(sql, []).unwrap();
    let _ = before(&tx, Some(&epoch));
}
