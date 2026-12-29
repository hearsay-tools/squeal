//! Independent daemon+engine+real node:test check, at the inventory boundary.
use super::*;
use std::{process::Command, fs::{File, FileTimes}};
const FAIL: &str = "import test from 'node:test'; test('works',()=>{throw Error('review1117')});";
fn padded(s: &str) -> String { format!("{s: <160}") }

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn review_wrong_pass_200() {
    let rounds = std::env::var("REVIEW_ROUNDS").ok().and_then(|v| v.parse().ok()).unwrap_or(200);
    let mut cases = [0usize; 5];
    let mut partials = 0;
    for round in 0..rounds {
        let repo = repo();
        fs::write(repo.root.join("1.test.mjs"), padded(PASS)).unwrap();
        let mut reg = repo.registration(&repo.root, "review");
        reg.whole_listing = 2;
        reg.long_listing = 0;
        let mut tree = Tree { repo: &repo, root: &repo.root, j: Journal::start(&repo.scratch, &repo.writer, reg, 0, 100).unwrap() };
        tree.current();
        tree.edit("x.test.mjs", &reads(1));
        drive(&mut tree.j, |j| matches!(j.engine().pending(), Some((_, Write::Inventory(_)))));
        assert!(tree.j.engine().partial_inventory(), "not a first part in round {round}");
        partials += 1;
        commit(&mut tree.j);
        let case = round % 5;
        cases[case] += 1;
        let mut path = "1.test.mjs";
        match case {
            0 => fs::write(repo.root.join(path), padded(FAIL)).unwrap(),
            1 => {
                fs::write(repo.root.join(path), padded(FAIL)).unwrap();
                fs::write(repo.root.join(path), padded(PASS)).unwrap();
            },
            2 => {
                let file = repo.root.join(path);
                let metadata = fs::metadata(&file).unwrap();
                fs::write(&file, padded(FAIL)).unwrap();
                File::options().write(true).open(&file).unwrap().set_times(FileTimes::new().set_modified(metadata.modified().unwrap())).unwrap();
                assert_eq!(fs::metadata(&file).unwrap().len(), metadata.len());
                assert_eq!(fs::metadata(&file).unwrap().modified().unwrap(), metadata.modified().unwrap());
            },
            3 => {
                let file = repo.root.join("squeal.config.json");
                let text = fs::read_to_string(&file).unwrap();
                let text = text.replacen('{', "{\"inputs\":{\"*.test.mjs\":[\"tracked\"]},", 1);
                fs::write(file, text).unwrap();
                fs::write(repo.root.join(path), padded(FAIL)).unwrap();
            },
            4 => {
                fs::rename(repo.root.join(path), repo.root.join("renamed.test.mjs")).unwrap();
                path = "renamed.test.mjs";
                fs::write(repo.root.join(path), padded(FAIL)).unwrap();
            },
            _ => unreachable!(),
        }
        tree.j.engine_mut().reconcile();
        let plain = Command::new(std::env::var_os("SQUEAL_PEER_NODE").unwrap()).args(["--test", path]).current_dir(&repo.root).output().unwrap();
        assert_eq!(plain.status.success(), case == 1, "plain oracle setup");
        // Observe and drive through daemon journal commits, checking each fresh state.
        let now = 1_000_000;
        let start = Instant::now();
        loop {
            assert!(start.elapsed() < Duration::from_secs(30), "round {round}: {:?}", tree.j.engine().status());
            if tree.j.engine().pending().is_none() {
                tree.j.sync_shared().unwrap();
                tree.j.engine_mut().step(now, 1000).unwrap();
            }
            // Explicit freshness check. Status alone can still be the prior observed revision.
            if tree.j.engine().pending().is_none() {
                let proven = tree.j.engine_mut().confirm_inputs(1000).unwrap();
                if proven {
                    let files = tree.j.engine().status().files;
                    if tree.j.engine().control().ready && files.len() == FILES && files.iter().all(|f| f.current) {
                        let (state, validity): (String, String) = repo.read(|tx| tx.query_row(
                            "SELECT s.outcome,s.validity FROM known_states s JOIN checks c ON c.id=s.check_id WHERE s.worktree_id=?1 AND c.test_path=?2 LIMIT 1",
                            [tree.id(), path.to_owned()], |r| Ok((r.get(0)?, r.get(1)?))));
                        assert_eq!(validity, "current");
                        assert_eq!(state == "pass", plain.status.success(), "wrong saved pass round={round} case={case} state={state}");
                        break;
                    }
                }
            }
            if tree.j.engine().pending().is_some() { commit(&mut tree.j); }
            thread::sleep(Duration::from_millis(2));
        }
        tree.proven();
        tree.j.retire().unwrap();
        if round % 10 == 9 { eprintln!("ROW e2e rounds={} first_parts={partials} cases={cases:?} wrong_passes=0", round+1); }
    }
}
