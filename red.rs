//! 032-1221. One list per test file for all worktrees: who writes it when they
//! are at different commits.
use super::{
    writers::{changes, prepare, trusted},
    *,
};

/// A worktree at a commit of its own: other keys, and another list for `other`
/// of its files.
fn at_commit(name: &str, n: usize, other: usize) -> Inventory {
    let mut inv = listing(name, n);
    for i in 0..n {
        let row = inv.files.get_mut(&file(i)).unwrap();
        row.key = Some(format!("{name}{i}"));
        if i < other {
            row.paths = format!(r#"["{name}","t{i}"]"#).into();
        }
    }
    inv
}
#[test]
fn listings_without_a_change_write_no_list() {
    let mut store = Store::new();
    let mut trees = ["a", "b", "c"].map(|name| at_commit(name, 40, 15));
    for tree in &trees {
        store.publish(tree);
    }
    let (mut rows, mut texts) = (0, 0);
    for round in 0..10 {
        for tree in &mut trees {
            tree.at += 1;
            if round % 3 == 2 {
                // A hook of another process: the mirror is lost.
                let sql = "INSERT OR REPLACE INTO meta VALUES ('x',?)";
                store.other.execute(sql, [tree.at]).unwrap();
            }
            TEXTS.take();
            prepare(&mut store, tree);
            texts += if tree.worktree == "c" { 0 } else { TEXTS.take() };
            rows += changes(&mut store, tree)[0];
        }
    }
    assert_eq!((rows, texts), (0, 0), "of 30 listings of 40 files");
    assert_eq!(trusted(&store, "c"), 40);
}

