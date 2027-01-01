//! Random edits of the imports in two worktrees, against what the modules
//! themselves say that a run loads.
use super::*;

const MODULES: usize = 6;
const STEPS: usize = 28;

/// What each module of one worktree has. Only later ones, so none waits for itself.
type Graph = [Vec<(usize, By)>; MODULES];

fn loaded(graph: &Graph) -> BTreeSet<usize> {
    let mut all = BTreeSet::from([0]);
    for (n, others) in graph.iter().enumerate() {
        if all.contains(&n) {
            all.extend(others.iter().map(|(other, _)| *other));
        }
    }
    all
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn after_any_edits_an_edit_of_each_loaded_module_runs_the_test() {
    for seed in [1347, 2694, 4041] {
        edits(seed);
    }
}

fn edits(seed: u64) {
    let repo = chain();
    let peer = repo.linked();
    let mut trees = vec![
        tree(&repo, &repo.root, &format!("own-{seed}")),
        tree(&repo, &peer, &format!("other-{seed}")),
    ];
    let first: Graph = std::array::from_fn(|n| match n {
        0 | 1 => vec![(n + 1, Import)],
        _ => vec![],
    });
    let mut graphs = [first.clone(), first];
    let mut marks = [[0; MODULES]; 2];
    let mut r = Random::seeded(seed);
    let mut spared = 0;
    for step in 1..=STEPS {
        let at = r.below(2);
        let n = r.below(MODULES);
        let was = loaded(&graphs[at]);
        if r.below(3) != 0 {
            graphs[at][n] = (n + 1..MODULES)
                .filter_map(|other| match r.below(10) {
                    0 => Some((other, Run)),
                    1 => Some((other, Computed)),
                    2..5 => Some((other, Import)),
                    _ => None,
                })
                .collect();
        }
        marks[at][n] = step;
        let ran = touch(
            &mut trees[at],
            &format!("a{n}.mjs"),
            &module(&graphs[at][n], step),
        );
        // A name of a run may stay an input for longer, and never the other way.
        assert!(ran || !was.contains(&n), "{seed}, {step}: a{n} of {at}");
        spared += usize::from(!ran);
        if r.below(4) == 0 {
            trees[1 - at].current();
            trees[1 - at].proven();
        }
        if r.below(9) == 0 {
            let root = trees[at].root;
            let keys = trees[at].keys();
            let old = trees.remove(at);
            old.j.retire().unwrap();
            trees.insert(at, tree(&repo, root, &format!("{seed}-{step}")));
            assert_eq!(trees[at].keys(), keys, "{seed}, {step}: a restart");
            trees[at].proven();
        }
    }
    assert!(spared > 0);
    // Both know all of each other now. Each loaded module is an input.
    for at in 0..2 {
        trees[at].current();
        for n in loaded(&graphs[at]) {
            marks[at][n] += 100 * (at + 1);
            let text = module(&graphs[at][n], marks[at][n]);
            assert!(
                touch(&mut trees[at], &format!("a{n}.mjs"), &text),
                "{seed}: a{n}"
            );
        }
    }
    for t in trees {
        t.j.retire().unwrap();
    }
}
