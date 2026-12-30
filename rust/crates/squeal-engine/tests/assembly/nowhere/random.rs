//! News, edits, folders and links in any order. In the end each key is the one
//! that a start gives which knows all reads, whichever way the news went.
use super::*;

const NAMES: [&str; 14] = [
    "src/one",
    "src/n",
    "src/m",
    "src/x.js",
    "src/x.mjs",
    "n.log",
    "later/n",
    "later/deep/n",
    "made/n",
    "made/new/n",
    ".tmp/a/n",
    ".tmp/link/n",
    "out/n",
    "node_modules/none/n",
];
const ROUNDS: usize = 24;

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }
    fn name(&mut self) -> &'static str {
        NAMES[self.below(NAMES.len())]
    }
}

fn remove(path: &std::path::Path) {
    match fs::symlink_metadata(path) {
        Ok(at) if at.is_dir() => fs::remove_dir_all(path).unwrap(),
        Ok(_) => fs::remove_file(path).unwrap(),
        Err(_) => (),
    }
}

/// What a person can do. It says so, for a failure.
fn edit(r: &mut Rng, t: &Scratch, round: usize) -> String {
    let repo = t.0.join("repo");
    let name = r.name();
    let at = repo.join(name);
    match r.below(8) {
        0 => {
            remove(&at);
            format!("remove {name}")
        }
        1 => {
            let dir = ["later", "made", "later/deep"][r.below(3)];
            remove(&repo.join(dir));
            format!("remove {dir}")
        }
        2 => {
            let (link, to) = (
                [".tmp/link", "out", "src/x.js"][r.below(3)],
                [".tmp/a", ".tmp/b", "src", "src/one", "none", ""][r.below(6)],
            );
            remove(&repo.join(link));
            if !to.is_empty() {
                symlink(repo.join(to), repo.join(link)).unwrap();
            }
            format!("{link} -> {to}")
        }
        3 if fs::create_dir_all(at.parent().unwrap()).is_ok() => {
            remove(&at);
            fs::create_dir(&at).unwrap();
            format!("folder {name}")
        }
        _ if fs::create_dir_all(at.parent().unwrap()).is_ok() => {
            remove(&at);
            fs::write(&at, round.to_string()).unwrap();
            format!("write {name}")
        }
        // Its folder is a link to nothing.
        _ => "nothing".into(),
    }
}

/// How many of the news moved nothing.
fn rounds(seed: u64, node: bool) -> usize {
    let name = format!("random-{seed}");
    let t = match node {
        true => loads(&name),
        false => worktree(&name, ""),
    };
    let (mut e, _) = started(&t);
    let mut r = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    let (mut paths, mut now, mut kept) = (BTreeSet::new(), 0, 0);
    let mut log = vec![];
    for round in 0..ROUNDS {
        for _ in 0..1 + r.below(3) {
            if r.below(2) == 0 {
                log.push(edit(&mut r, &t, round));
            } else {
                let new: Vec<_> = (0..1 + r.below(3)).map(|_| r.name()).collect();
                paths.extend(&new);
                log.push(format!("news {new:?}"));
                // Not while a write is out, as in the daemon.
                while e.pending().is_some() {
                    assert!(pump(&mut e, now).is_none());
                }
                let told = evidence(&e, &new, &[]);
                news(&mut e, &told);
                if matches!(e.pending(), Some((_, Write::Kept(..)))) {
                    kept += 1;
                    // The daemon asks this in its transaction.
                    let stands = e.kept_absence()();
                    let (token, _) = e.pending().unwrap();
                    e.ack(token).unwrap();
                    assert!(stands);
                }
            }
            // The next one comes while this one is under way, or after it.
            for _ in 0..[0, 1, 3, 40][r.below(4)] {
                now += 25;
                assert!(pump(&mut e, now).is_none());
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        let paths: Vec<_> = paths.iter().copied().collect();
        let whole = fresh(&t, evidence(&e, &paths, &[])).0;
        let end = Instant::now() + Duration::from_secs(10);
        while !(e.control().ready && key(&e) == whole) {
            assert!(Instant::now() < end, "seed {seed}: {log:#?}");
            now += 25;
            assert!(pump(&mut e, now).is_none());
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    e.shutdown().unwrap();
    kept
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn no_order_of_news_and_edits_leaves_another_key_than_a_start_gives() {
    let kept: usize = (1..=4).map(|seed| rounds(seed, false)).sum();
    assert!(kept > 10, "{kept} moved nothing");
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn nor_where_each_read_is_a_load() {
    let kept: usize = (5..=8).map(|seed| rounds(seed, true)).sum();
    assert!(kept > 5, "{kept} moved nothing");
}
