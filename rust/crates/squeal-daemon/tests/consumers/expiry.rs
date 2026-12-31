use super::*;
use squeal_json::{Value, array, object};

const DAY_HALF: i64 = 43_200_000;

#[test]
fn exact_idle_thresholds_distinguish_park_from_backstop() {
    let (_tmp, scratch, _guard) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    write(&writers, |tx| {
        tx.execute(
            "INSERT INTO main.test_file_keys VALUES('root','app','x','K',1,NULL)",
            [],
        )?;
        let c = open(tx, &main_key(), &start("startup"), &facts(10))?.consumer;
        let p = open(tx, &peer(), &start("startup"), &facts(10))?.consumer;
        let free = Cleanup {
            free_lock: true,
            gone: None,
        };
        let missing = Cleanup::default();
        assert!(!c.expire(tx, 600_010, &free)?);
        assert!(!c.expire(tx, 600_011, &missing)?);
        assert!(c.touch(tx, 600_011, true)?);
        assert!(!c.expire(tx, 600_012, &free)?);
        assert!(p.expire(tx, 600_011, &free)?);
        assert!(peer().registration(tx)?.is_none());
        tx.execute("UPDATE main.test_file_keys SET key='K2'", [])?;
        let back = open(tx, &peer(), &start("resume"), &facts(600_011 + DAY_HALF))?.consumer;
        assert_eq!(back.keys(tx)?["app\0x"], "K");
        assert_eq!(
            peer().registration(tx)?,
            Some(object! {"since"=>0,"gaps"=>array![array![0,0]]})
        );
        assert!(!c.expire(tx, 600_011 + DAY_HALF, &missing)?);
        assert!(c.expire(tx, 600_012 + DAY_HALF, &missing)?);
        assert!(main_key().resolve(tx)?.is_none());
        assert_eq!(main_key().registration(tx)?, Some(Value::Int(0)));
        let keys: String = tx.query_row(
            "SELECT value FROM meta WHERE key='registered-keys:root'",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(
            keys,
            r#"{"snapshots":[{"app\u0000x":"K"}],"slots":{"other\nmain":0}}"#
        );
        assert!(back.end(tx, 600_013 + DAY_HALF)?);
        let fresh = open(
            tx,
            &peer(),
            &start("startup"),
            &facts(600_014 + 2 * DAY_HALF),
        )?
        .consumer;
        assert_eq!(fresh.keys(tx)?["app\0x"], "K2");
        assert_eq!(peer().registration(tx)?, Some(Value::Int(0)));
        Ok(())
    });
    writers.close().unwrap();
}

#[test]
fn gone_and_leaving_probe_recheck_process_generation_and_latest_mark() {
    let (_tmp, scratch, _guard) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    let probe = write(&writers, |tx| {
        let mut f = facts(5);
        f.process = Some(ProcessId {
            pid: 42,
            start_time: 1,
            namespace: "pid:[10]".into(),
        });
        open(tx, &main_key(), &start("startup"), &f)?;
        Ok(candidates(tx, "root")?.pop().unwrap())
    });
    write(&writers, move |tx| {
        let process = probe.process.clone().unwrap();
        let mut f = facts(5);
        f.process = Some(process.clone());
        let c = open(tx, &main_key(), &start("resume"), &f)?.consumer;
        let gone = Cleanup {
            gone: Some(process.clone()),
            free_lock: false,
        };
        assert!(!probe.pin.expire(tx, 6, &gone)?);
        let wrong = Cleanup {
            gone: Some(ProcessId {
                start_time: 2,
                ..process
            }),
            free_lock: false,
        };
        assert!(!c.expire(tx, 6, &wrong)?);
        let child = open(
            tx,
            &Key::new("root", "session", "child")?,
            &start("startup"),
            &f,
        )?
        .consumer;
        assert!(apply(tx, &[child.patch(tx, Change::Leaving(20))?])?);
        assert!(!child.expire(tx, 10_020, &Cleanup::default())?);
        assert!(apply(tx, &[child.read(tx, Slot::Leaving)?.clear()])?);
        assert!(!child.expire(tx, 10_021, &Cleanup::default())?);
        assert!(apply(tx, &[child.patch(tx, Change::Leaving(10_022))?])?);
        assert!(child.expire(tx, 20_023, &Cleanup::default())?);
        assert!(c.expire(tx, 20_024, &gone)?);
        assert!(candidates(tx, "root")?.is_empty());
        Ok(())
    });
    writers.close().unwrap();
}

#[test]
fn parked_edits_protect_resolved_rekeys_while_open_entries_are_never_pruned() {
    let (_tmp, scratch, _guard) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    write(&writers, |tx| {
        let c = open(tx, &main_key(), &start("startup"), &facts(1))?.consumer;
        let p = open(tx, &peer(), &start("startup"), &facts(2))?.consumer;
        tx.execute(
            "INSERT INTO meta VALUES('rekeyed.root',?)",
            [r#"{"old":[null,0],"live":[null,1],"owed":[1,1]}"#],
        )?;
        c.end(tx, 3)?;
        assert!(apply(
            tx,
            &[p.patch(
                tx,
                Change::Edits {
                    since: 1,
                    said: true
                }
            )?]
        )?);
        let read = || {
            tx.query_row("SELECT value FROM meta WHERE key='rekeyed.root'", [], |r| {
                r.get::<_, String>(0)
            })
        };
        assert_eq!(read()?, r#"{"live":[null,1],"owed":[1,1]}"#);
        let back = open(tx, &main_key(), &start("resume"), &facts(4))?.consumer;
        assert!(back.expire(tx, DAY_HALF + 5, &Cleanup::default())?);
        assert_eq!(read()?, r#"{"owed":[1,1]}"#);
        Ok(())
    });
    writers.close().unwrap();
}
