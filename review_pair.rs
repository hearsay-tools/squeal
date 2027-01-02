#[test]
#[ignore]
fn review_pair() {
    let mut h=Hunt::new(1356);
    for i in 0..12 {
        for at in 0..2 {
            let name=if (i+at)%2==0 {"shared"} else {"m1"};
            let n=if i==2 || i==5 {3} else {2};
            world::put(&h.root(at),&format!("src/{name}.mjs"),&format!("export default {n}; // root {at} edit {i}\n"));
            h.log.push(format!("{i}: {name} worktree {at}"));h.cold=None;
            h.trees[at].look();h.check(at,DIRECTLY,false);
        }
        let start=Instant::now();let mut partial=[false;2];
        while start.elapsed()<Duration::from_secs(2) {
            for at in 0..2 {h.trees[at].turn();partial[at]|=h.trees[at].engine().partial_inventory();}
        }
        eprintln!("REVIEW pair {i} has parts {partial:?}");
        for at in 0..2 {h.check(at,"after pair",false);}
    }
    for at in 0..2 {
        h.trees[at].look();assert!(h.settle(at));let root=h.root(at);
        assert_eq!(world::plain(&root),world::truth(&root));
    }
    eprintln!("REVIEW pair settled {:?}",h.counts);
    h.trees.into_iter().for_each(Life::end);
}
