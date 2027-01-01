//! Probe 1268: what a listing that changes nothing reads inside the lock.
use super::{super::super::own, *};
use squeal_engine::keying::Imports;
use squeal_engine::revision::Ledger;

fn read() -> u64 {
    let io = std::fs::read_to_string("/proc/thread-self/io").unwrap();
    io.lines().next().unwrap()[7..].trim().parse().unwrap()
}
fn tree(name: &str, n: usize, modules: usize, other: usize) -> Inventory {
    let mut inv = listing(name, n);
    let mut ledger = Ledger::default();
    let pad = |i: usize, m: usize| {
        let sum = squeal_keys::digest::sha256_hex(&[&i.to_be_bytes(), &m.to_be_bytes()]);
        format!("packages/app/src/{}/{}.ts", &sum[..8], &sum[8..24])
    };
    for i in 0..n {
        let names: Vec<_> = (0..modules).map(|m| pad(i % 50, m)).collect();
        let ids: Vec<_> = names
            .iter()
            .map(|n| ledger.intern(n.as_bytes()).unwrap())
            .collect();
        let imports: Vec<_> = ids
            .iter()
            .enumerate()
            .map(|(at, &path)| {
                let next = (1..4).map(|d| ids[(at * 7 + d) % ids.len()]).collect();
                Imports {
                    path,
                    static_paths: next,
                    dynamic: vec![],
                }
                .into()
            })
            .collect();
        let row = inv.files.get_mut(&file(i)).unwrap();
        row.walk = Some(capture::pack(&ledger, &imports).unwrap().into());
        if other > 0 {
            row.key = Some(format!("{name}{i}"));
        }
        let first = if i < other { name } else { "same" };
        let list: Vec<_> = [first.to_string()].into_iter().chain(names).collect();
        row.paths = to_string(&Value::from(list)).into();
    }
    inv
}

#[test]
#[ignore = "probe"]
fn what_a_listing_without_a_change_reads() {
    const N: usize = 2600;
    for (what, trees, other, foreign, edits) in [
        ("one worktree", 1, 0, false, false),
        ("five at one commit", 5, 0, false, false),
        ("five at five commits", 5, 50, false, false),
        ("five at five commits, each listing has one new key", 5, 50, false, true),
        ("five at five commits, another process commits", 5, 50, true, false),
    ] {
        let mut store = Store::new();
        store
            .db
            .execute_batch(
                "PRAGMA synchronous=NORMAL; PRAGMA cache_size=-16384; PRAGMA temp_store=MEMORY",
            )
            .unwrap();
        own::LIMITS.set(HOOKS_READ);
        let mut trees: Vec<_> = (0..trees)
            .map(|t| tree(&format!("w{t}"), N, 570, other))
            .collect();
        let (bytes, walks) = trees[0].files.values().fold((0, 0), |a, f| {
            (
                a.0 + f.paths.size().0,
                a.1 + f.walk.as_ref().unwrap().bytes.len(),
            )
        });
        for tree in &trees {
            store.publish(tree);
        }
        println!(
            "== {what}: {N} files, lists {} MB, walks {} MB for each worktree",
            bytes >> 20,
            walks >> 20
        );
        for round in 0..3 {
            for tree in &mut trees {
                tree.at += 1;
                if edits {
                    rekey(tree, 1000 + round, &format!("{} edit {round}", tree.worktree.clone()));
                }
                if foreign {
                    store
                        .other
                        .execute("INSERT OR REPLACE INTO meta VALUES ('x',?)", [tree.at])
                        .unwrap();
                }
                let (from, began, rows) = (read(), Instant::now(), store.db.total_changes());
                let tx = store.db.transaction().unwrap();
                let next = tree
                    .prepare(
                        &tx,
                        0,
                        Instant::now() + std::time::Duration::from_millis(100),
                    )
                    .unwrap();
                let (ahead, mid) = (began.elapsed(), read());
                let (removed, dirty) = tree.replace_tracked(&tx).unwrap();
                let last = began.elapsed() - ahead;
                results::reclassify_files(&tx, &tree.worktree, &removed, &dirty).unwrap();
                tx.commit().unwrap();
                let (whole, rows) = (began.elapsed(), store.db.total_changes() - rows);
                println!(
                    "{round} {}: {} ms, {} rows written, {} MB read; ahead {} ms ({} MB{}), last {} ms",
                    tree.worktree,
                    whole.as_millis(),
                    rows,
                    (read() - from) >> 20,
                    ahead.as_millis(),
                    (mid - from) >> 20,
                    if next.is_some() { ", cut" } else { "" },
                    last.as_millis()
                );
            }
        }
    }
}
