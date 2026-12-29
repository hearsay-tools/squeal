//! 032-1151: count what the edit withdraws before the next listing can
//! restore any key. The marker is present even with no package to resolve.
use super::fixture::*;
use std::fs;

const N: u32 = 24;

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn one_edit_beside_module_is_one_withdrawal() {
    let repo = Repo::live(PASS, true);
    for i in 1..N {
        let name = repo.root.join(format!("{i}.test.mjs"));
        fs::write(name, format!("import 'node:module'; {PASS}")).unwrap();
    }
    let mut j = repo.start("owner");
    drive(&mut j, |j| {
        j.engine().control().ready && j.engine().status().files.iter().all(|f| f.current)
    });
    let count = || -> (u32, u32) {
        repo.read(|tx| {
            tx.query_row(
                "SELECT count(key), (SELECT count(*) FROM known_states s JOIN checks c
             ON c.id=s.check_id WHERE validity='current' AND c.kind='file') FROM test_file_keys",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
        })
    };
    assert_eq!(count(), (N, N));
    fs::write(repo.root.join("x.test.mjs"), format!("{PASS}// edit")).unwrap();
    assert!(!j.engine_mut().confirm_inputs(1000).unwrap());
    let before = repo.writer.stats().committed_changes;
    commit(&mut j);
    let changed = repo.writer.stats().committed_changes - before;
    assert_eq!(count(), (N - 1, N - 1), "{changed} rows written");
    assert!(changed < u64::from(N), "{changed} rows written");
    ready(&mut j);
    assert_eq!(count(), (N, N - 1));
    j.retire().unwrap();
}
