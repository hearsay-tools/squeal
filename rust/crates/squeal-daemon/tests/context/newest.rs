//! 032-679: a start names the failures that began last first. A session that was
//! idle for an hour is registered anew, and this message is all it hears of a
//! failure that began meanwhile.
use super::*;

/// `known` failures of revision 1, then one of revision 2 in the last file.
fn start(known: i64, more: &str) -> (Vec<String>, String) {
    let (tmp, s, _guard) = fixture();
    let e = env(tmp.path());
    let w = Writers::open(&s).unwrap();
    let ext = inputs(&s, &e, 10);
    let root = e.root().to_str().unwrap().to_string();
    let more = more.to_owned();
    let out = write(&w, move |tx| {
        let id = ledger::register(tx, &root, &format!("{root}/.git"), true, 1)?;
        tx.execute_batch(&format!(
            "INSERT INTO revisions VALUES('{id}',1,1,NULL,0,'watch','[]'),('{id}',2,2,NULL,0,'watch','[]');
            WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<={known})
            INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at)
            SELECT i,'test','app',printf('t%05d.test.mjs',i),'works',0,1 FROM n;
            INSERT INTO main.known_states(worktree_id,check_id,outcome,validity,observed_at,summary,origin_kind)
            SELECT '{id}',id,'fail','current',2,'broken','own' FROM checks;
            INSERT INTO transitions(worktree_id,check_id,kind,from_outcome,to_outcome,revision,at)
            SELECT '{id}',id,'first-seen-fail',NULL,'fail',iif(id>{known},2,1),1 FROM checks ORDER BY id DESC;
            {}",
            more.replace("WT", &id)
        ))?;
        let key = Key::new(&id, "after the pause", "main")?;
        let (facts, seed) = ext.read(tx, &key, Harness::ClaudeCode)?;
        let opened = open(tx, &key, &Origin::Start { source: None }, &facts)?;
        seed.save(tx, &opened)?;
        let saved = owed(tx, &opened.consumer)?.unwrap().seed;
        assert_eq!(saved.known.len() + saved.more.total(), known as usize + 1);
        let recorded = saved.recorded().unwrap();
        assert_eq!(recorded.origins.len(), recorded.known.len());
        let max = squeal_hooks::header::MESSAGE_CAP;
        let display = Display {
            zone: &UTC,
            command: &"sq".into(),
        };
        let text = saved.render_complete(&display, None, None, max).unwrap();
        let text = text.as_str().unwrap().to_owned();
        let named = text.lines().filter_map(|l| l.strip_prefix("FAIL  [app] "));
        Ok((
            named.map(|l| l.replace(".test.mjs > works", "")).collect(),
            text,
        ))
    });
    w.close().unwrap();
    out
}

#[test]
fn a_start_names_a_failure_that_began_in_the_pause_beside_any_number_of_known_ones() {
    // More than its text names, and more than its record keeps.
    for known in [60, 3_000] {
        let (named, text) = start(known, "");
        let new = format!("t{:05}", known + 1);
        assert_eq!(named[..3], [new.as_str(), "t00001", "t00002"], "{text}");
        assert!(text.contains(&format!("{} stale", known + 1)), "{text}");
        let left = format!("Not shown: {} more", known as usize + 1 - named.len());
        assert!(text.contains(&left), "{left}: {text}");
    }
}

/// Another text of the same failure is no new one, a second failure is. What no
/// step tells of, such as a check from an older store, comes last.
#[test]
fn a_failure_begins_where_it_last_stopped_passing() {
    let steps =
        "INSERT INTO transitions(worktree_id,check_id,kind,from_outcome,to_outcome,revision,at)
        VALUES('WT',5,'fail-changed','fail','fail',3,1),('WT',9,'fail-to-pass','fail','pass',3,1),
            ('WT',9,'pass-to-fail','pass','fail',4,1);
        DELETE FROM transitions WHERE check_id=1;";
    let (named, text) = start(12, steps);
    assert_eq!(
        named[..4],
        ["t00009", "t00013", "t00002", "t00003"],
        "{text}"
    );
    assert_eq!(named.last().unwrap(), "t00001", "{text}");
}
