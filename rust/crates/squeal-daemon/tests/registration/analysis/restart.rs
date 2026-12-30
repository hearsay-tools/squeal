//! 032-1218: a daemon that starts, or a worktree registered again, writes the
//! complexity rows of the files that changed meanwhile, not those of all.
use super::*;
use squeal_daemon::registration::Handle;

const FILES: i64 = 40;

fn settled(h: &Handle) -> i64 {
    let mut revision = 0;
    wait(|| {
        h.last().is_ok_and(|o| {
            let p = o.analysis[0];
            assert!(!p.problem, "{p:?}");
            revision = o.revision;
            p.revision == Some(revision) && !p.pending
        })
    });
    revision
}
/// Files and functions whose rows are of this revision.
fn written(repo: &Repo, revision: i64) -> (i64, i64) {
    writer::snapshot(&repo.scratch, StoreKind::Code, |tx| {
        tx.query_row(
            "SELECT (SELECT count(*) FROM files WHERE revision=?1),
                    (SELECT count(*) FROM states WHERE counted_at=?1)",
            [revision],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
    })
    .unwrap()
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_start_after_an_edit_writes_only_the_edited_file() {
    let repo = Repo::live("import test from 'node:test';test('works',()=>{});", false);
    let config = repo.root.join("squeal.config.json");
    let text = fs::read_to_string(&config).unwrap();
    let on = r#""coverage":{"enabled":false},"complexity":{"enabled":true}"#;
    let text = text.replace(r#""coverage":{"enabled":false}"#, on);
    assert!(text.contains(on));
    fs::write(&config, text).unwrap();
    for i in 0..FILES {
        let text = format!("export function f(){{return {i}}}");
        fs::write(repo.root.join(format!("f{i}.ts")), text).unwrap();
    }
    let edit = |n: i64| {
        let text = format!("export function f(){{return -{n}}}");
        fs::write(repo.root.join("f7.ts"), text).unwrap();
    };
    let (pool, _) = single_slot(&repo);
    let h = pool.start(settings(&repo.root)).unwrap();
    let first = settled(&h);
    assert!(written(&repo, first).0 >= FILES);
    assert!(!h.retire(end()).unwrap().failed);
    // The same daemon registers the worktree again.
    edit(1);
    let h = pool.start(settings(&repo.root)).unwrap();
    let again = settled(&h);
    assert!(again > first);
    assert_eq!(written(&repo, again), (1, 1));
    assert!(!h.retire(end()).unwrap().failed);
    drop(pool);
    // Another daemon, with the temporary folder of the first gone.
    fs::remove_dir_all(repo.root.with_file_name("owners")).unwrap();
    edit(2);
    let (pool, _) = single_slot(&repo);
    let h = pool.start(settings(&repo.root)).unwrap();
    let last = settled(&h);
    assert!(last > again);
    assert_eq!(written(&repo, last), (1, 1));
    assert!(!h.retire(end()).unwrap().failed);
}
