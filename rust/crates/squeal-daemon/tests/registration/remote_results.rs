use super::*;
use remote_fixture::{PEER, fixture};
use squeal_store::StoreKind;

const LOCAL: &str = if cfg!(target_os = "macos") {
    "darwin"
} else {
    "linux"
};
fn exercise(always: bool, loss: &str, coverage: &str) {
    let (repo, s) = fixture(loss, always, coverage);
    let (owners, capacity) = single_slot(&repo);
    let h = owners.start(s).unwrap();
    let states = || {
        repo.read(|tx|tx.prepare("SELECT test_path, outcome, validity,coalesce(summary,'') FROM known_states JOIN checks ON check_id=checks.id WHERE kind='file' ORDER BY test_path")?.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?)))?.collect::<rusqlite::Result<Vec<_>>>())
    };
    wait(|| {
        assert!(!h.finished(), "{:?}", states());
        states().len() == 2
            || read(&repo, &format!("notes.{}", id(&repo)))
                .is_some_and(|s| s.contains("executed machine"))
    });
    let rows = states();
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert_eq!(rows[0].2, "current", "{rows:?}");
    assert_eq!(rows[1].1, "unknown", "{rows:?}");
    let keys=repo.read(|tx|tx.prepare("SELECT path,r.key,k.key,r.run_id FROM results r JOIN checks c ON c.id=r.check_id JOIN test_file_keys k ON k.path=c.test_path AND k.project=c.project WHERE c.kind='file' ORDER BY path")?.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?)))?.collect::<rusqlite::Result<Vec<_>>>());
    assert_eq!(keys[0].1, keys[0].2);
    if loss == "local" {
        assert_eq!(keys.len(), 2, "{keys:?}");
        assert_ne!(keys[1].1, keys[1].2);
        assert!(
            rows[1].3.contains(&format!("ran on {LOCAL}/"))
                && rows[1].3.contains(&format!("{PEER}/")),
            "{rows:?}"
        );
        if !always {
            // The file came back and was planned again here, as a run of its own (032-551).
            assert_ne!(keys[0].3, keys[1].3, "{keys:?}");
        }
    } else {
        assert_eq!(keys.len(), 1);
    }
    if coverage == "remote" {
        // This fresh owner has one proven result. Main visibility alone does
        // not mean the owner has even submitted its optional Code write.
        wait(|| {
            let stats = h.last().unwrap().coverage;
            assert_eq!(stats.drops, 0, "{stats:?}");
            assert!(stats.commits <= 1, "{stats:?}");
            stats.commits == 1
        });
        let saved: bool = squeal_daemon::writer::snapshot(&repo.scratch, StoreKind::Code, |tx| {
            tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM coverage WHERE provider_version=4 AND result_key=?)",
                [&keys[0].1],
                |r| r.get(0),
            )
        })
        .unwrap();
        assert!(saved, "no coverage for {}", keys[0].1);
    }
    assert!(!h.retire(end()).unwrap().failed);
    assert_eq!(capacity.usage().local, 0);
    let code = squeal_daemon::writer::snapshot(&repo.scratch, StoreKind::Code, |tx| {
        tx.prepare("SELECT result_key,record FROM coverage WHERE provider_version=4")?
            .query_map([], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()
    })
    .unwrap();
    if coverage == "remote" {
        assert_eq!(code.len(), 1);
        assert_eq!(code[0].0, keys[0].1);
        let manifest = miniz_oxide::inflate::decompress_to_vec(&code[0].1).unwrap();
        let record = squeal_json::parse(std::str::from_utf8(&manifest).unwrap()).unwrap();
        assert_eq!(record["unread"][0], "repo.mjs");
        let part = record["parts"][1].as_i64().unwrap();
        let n: i64 = squeal_daemon::writer::snapshot(&repo.scratch, StoreKind::Code, |tx| {
            tx.query_row(
                "SELECT length(part) FROM coverage_parts WHERE id=?",
                [part],
                |r| r.get(0),
            )
        })
        .unwrap();
        assert!(n > 0);
    } else {
        assert!(code.is_empty());
    }
}
#[test]
#[ignore = "requires paired Node executables"]
fn mixed_file_cores() {
    exercise(false, "local", "off")
}
#[test]
#[ignore = "requires paired Node executables"]
fn always_local() {
    exercise(true, "local", "off")
}
/// Stable measures no node:test file on another machine. Here the record is
/// kept on purpose (032-726): it is true, and says more. It is stored before
/// its result is acknowledged, so never after that of a later run here.
#[test]
#[ignore = "requires paired Node executables"]
fn proven_coverage() {
    exercise(false, "not-run", "remote");
    exercise(false, "not-run", "off")
}
