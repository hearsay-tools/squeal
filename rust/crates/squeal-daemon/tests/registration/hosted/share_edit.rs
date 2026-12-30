//! 032-1230: worktrees with the same content after a change share what the
//! change reaches, but for the first tests of the edit (011 C4 step 4).
use super::*;
use crate::engine::wait;
use std::collections::HashMap;

/// As `runner.tierSize`: what an edit without a namesake runs itself.
const OWN: usize = 4;
/// Two worktrees can still pick the last files at once.
const LATE: usize = 2;

struct Trees {
    h: Hosted,
    roots: Vec<PathBuf>,
    handles: HashMap<PathBuf, Handle>,
    files: usize,
}

/// `count` worktrees with a result of each file. Every test loads `dep.mjs`,
/// by way of `from`. `body` has `here`, the name of its worktree, `file`,
/// `dep` and `nth`: how many tests this worktree has started at this `dep`.
fn trees(label: &str, (count, files): (usize, usize), from: &str, body: &str) -> Trees {
    trees_with("{}", label, (count, files), from, body)
}

fn trees_with(
    runner: &str,
    label: &str,
    (count, files): (usize, usize),
    from: &str,
    body: &str,
) -> Trees {
    let repo = Store::live();
    let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
    let config = format!(
        r#"{{"baseline":{{"onStart":"lookup-then-run-missing"}},"runner":{runner},
        "nodeTest":[{{"name":"app","node":"{node}","include":["**/*.test.mjs"]}}],
        "coverage":{{"enabled":false}}}}"#
    );
    let test = format!(
        r#"import test from 'node:test';
import {{appendFileSync,existsSync,readFileSync}} from 'node:fs';
import {{setTimeout}} from 'node:timers/promises';
import {{dep}} from './{from}.mjs';
test('works',async()=>{{
 const here = import.meta.dirname.split('/').pop();
 const file = import.meta.url.split('/').pop();
 if (!dep) return;
 appendFileSync('../starts',[here,file,dep].join(' ')+'\n');
 const mine = l => l.startsWith(here+' ') && l.endsWith(' '+dep);
 const nth = readFileSync('../starts','utf8').split('\n').filter(mine).length;
 {body}
}});"#
    );
    let write = |name: &str, text: &str| fs::write(repo.root.join(name), text).unwrap();
    write("squeal.config.json", &config);
    write(".gitignore", "node_modules/\n");
    write("dep.mjs", "export const dep = 0;\n");
    write("index.mjs", "export {dep} from './dep.mjs';\n");
    for n in 0..files {
        write(&format!("{n}.test.mjs"), &test);
    }
    crate::common::git(&repo.root, &["add", "."]);
    crate::common::git(&repo.root, &["commit", "-qm", "files"]);
    let mut roots = vec![repo.root.clone()];
    for n in 1..count {
        let to = format!("../w{n}");
        crate::common::git(&repo.root, &["worktree", "add", "-q", "--detach", &to]);
        roots.push(repo.root.parent().unwrap().join(format!("w{n}")));
    }
    let h = Hosted::new(repo, label, 4);
    let mut t = Trees {
        h,
        roots,
        handles: HashMap::new(),
        files,
    };
    for root in t.roots.clone() {
        fs::create_dir(root.join("node_modules")).unwrap();
        let handle = t.h.start(&root).unwrap();
        t.handles.insert(root.clone(), handle);
        wait(|| t.current(&root));
    }
    t
}

impl Trees {
    fn change(&self, root: &Path, dep: u32) {
        let text = format!("export const dep = {dep};\n");
        fs::write(root.join("dep.mjs"), text).unwrap();
    }
    fn keys(&self, root: &Path) -> Vec<Option<String>> {
        self.h.repo.read(|tx| {
            tx.prepare("SELECT key FROM test_file_keys WHERE worktree_id=? ORDER BY path")?
                .query_map([id(root)], |r| r.get(0))?
                .collect()
        })
    }
    fn current(&self, root: &Path) -> bool {
        let status = self.handles[root].status(true, end()).unwrap();
        let files = status.detail.unwrap().files;
        files.len() == self.files && files.iter().all(|f| f.current)
    }
    /// Every file has a result at a key that it did not have in `old`.
    fn moved_on(&self, root: &Path, old: &[Option<String>]) -> bool {
        let new = self.keys(root);
        new.len() == old.len()
            && (new.iter().zip(old)).all(|(new, old)| new.is_some() && new != old)
            && self.current(root)
    }
    /// The files that each worktree started since the first change.
    fn starts(&self) -> Vec<(String, String, u32)> {
        let path = self.h.repo.root.parent().unwrap().join("starts");
        let text = fs::read_to_string(path).unwrap_or_default();
        let line = |line: &str| {
            let mut words = line.split(' ');
            let mut word = || words.next().unwrap().to_owned();
            (word(), word(), word().parse().unwrap())
        };
        text.lines().map(line).collect()
    }
    fn started(&self, root: &Path, dep: u32) -> usize {
        let here = root.file_name().unwrap().to_str().unwrap();
        let starts = self.starts();
        starts.iter().filter(|s| s.0 == here && s.2 == dep).count()
    }
    fn go(&self) {
        fs::write(self.h.repo.root.parent().unwrap().join("go"), "").unwrap();
    }
    fn finish(self) {
        for handle in self.handles.into_values() {
            assert!(!retire(&handle).failed);
        }
        assert_eq!(self.h.finish(), Health::Ended);
    }
}

/// The edit's own tests of the main worktree end, its batch does after `go`.
const BLOCK: &str = "while (here==='repo' && dep===1 && nth>4 && file!=='0.test.mjs'
 && !existsSync('../go')) await setTimeout(20);";

#[test]
#[ignore = "requires paired Node executables"]
fn three_roots_share_what_a_source_reaches_through_others() {
    let t = trees("edit-three", (3, 12), "index", "await setTimeout(200);");
    // No test reads it, so it is in no key and keeps nobody from a result.
    fs::write(t.roots[2].join("notes.txt"), "of this worktree").unwrap();
    let old = t.keys(&t.roots[0]);
    for root in &t.roots {
        t.change(root, 1);
    }
    for root in &t.roots {
        wait(|| t.moved_on(root, &old));
    }
    let keys = t.keys(&t.roots[0]);
    assert!(t.roots.iter().all(|root| t.keys(root) == keys));
    let starts = t.starts();
    let files: std::collections::HashSet<_> = starts.iter().map(|s| &s.1).collect();
    assert_eq!(files.len(), 12);
    assert!(starts.len() <= 3 * OWN + 12 - OWN + LATE, "{starts:?}");
    t.finish();
}

/// They are the edit's own tests, as in stable.
#[test]
#[ignore = "requires paired Node executables"]
fn direct_importers_of_a_source_without_a_namesake_do_not_wait() {
    let t = trees("edit-direct", (2, 8), "dep", BLOCK);
    let old = t.keys(&t.roots[0]);
    t.change(&t.roots[0], 1);
    wait(|| t.started(&t.roots[0], 1) > OWN);
    t.change(&t.roots[1], 1);
    wait(|| t.moved_on(&t.roots[1], &old));
    assert_eq!(t.started(&t.roots[1], 1), 8);
    t.go();
    wait(|| t.moved_on(&t.roots[0], &old));
    t.finish();
}

/// The main worktree is in its batch, and the other one waits for all of it.
fn waiting(label: &str, body: &str) -> (Trees, Vec<Option<String>>) {
    let t = trees(label, (2, 12), "index", &format!("{BLOCK} {body}"));
    let old = t.keys(&t.roots[0]);
    t.change(&t.roots[0], 1);
    wait(|| t.started(&t.roots[0], 1) > OWN);
    t.change(&t.roots[1], 1);
    let peer = format!("claim-wait:{}", id(&t.roots[1]));
    let row = Some(format!("{}:{}", 12 - OWN, id(&t.roots[0])));
    wait(|| {
        let said: Option<String> = t.h.repo.read(|tx| {
            tx.query_row("SELECT value FROM meta WHERE key=?", [&peer], |r| r.get(0))
                .optional()
        });
        said == row
    });
    assert_eq!(t.started(&t.roots[1], 1), OWN);
    (t, old)
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_later_root_takes_the_results_of_a_batch_that_runs_elsewhere() {
    let (t, old) = waiting("edit-later", "");
    t.go();
    wait(|| t.moved_on(&t.roots[1], &old));
    assert_eq!(t.started(&t.roots[1], 1), OWN);
    t.finish();
}

/// What it waits for never comes: the owner has other keys now.
#[test]
#[ignore = "requires paired Node executables"]
fn a_change_of_the_owner_ends_the_wait() {
    let (t, old) = waiting("edit-moved", "");
    let at = Instant::now();
    t.change(&t.roots[0], 2);
    wait(|| t.started(&t.roots[1], 1) > OWN);
    eprintln!("runs {} ms after the change", at.elapsed().as_millis());
    wait(|| t.moved_on(&t.roots[1], &old));
    assert_eq!(t.started(&t.roots[1], 1), 12);
    t.finish();
}

/// The owner edits one test again and again, which cuts its batch each time.
/// The other keys stay, so the owner could claim them anew after every cut.
#[test]
#[ignore = "requires paired Node executables"]
fn an_owner_that_is_cut_again_and_again_starves_nobody() {
    let (t, old) = waiting("edit-cuts", "");
    let file = t.roots[0].join("0.test.mjs");
    let text = fs::read_to_string(&file).unwrap();
    let (mut edits, mut next) = (0, Instant::now());
    wait(|| {
        if Instant::now() >= next {
            edits += 1;
            fs::write(&file, format!("{text}// {edits}\n")).unwrap();
            next = Instant::now() + Duration::from_millis(400);
        }
        t.moved_on(&t.roots[1], &old)
    });
    eprintln!("{edits} edits until the other root had all results");
    t.go();
    wait(|| t.moved_on(&t.roots[0], &old));
    t.finish();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_stopped_owner_leaves_its_batch_to_the_other_root() {
    let (mut t, old) = waiting("edit-stops", "");
    let owner = t.handles.remove(&t.roots[0]).unwrap();
    assert!(!retire(&owner).failed);
    drop(owner);
    wait(|| t.moved_on(&t.roots[1], &old));
    assert_eq!(t.started(&t.roots[1], 1), 12);
    t.finish();
}

/// 001-170: a failure elsewhere is run here before it counts.
#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_in_the_batch_of_another_root_is_run_here() {
    let fails = "if (here==='repo' && nth>4 && file!=='0.test.mjs') throw Error('there');";
    let (t, old) = waiting("edit-fails", fails);
    t.go();
    wait(|| t.moved_on(&t.roots[1], &old));
    let status = t.handles[&t.roots[1]].status(true, end()).unwrap();
    let files = status.detail.unwrap().files;
    let states = files.iter().map(|f| &f.known.as_ref().unwrap().outcome);
    let states: Vec<_> = states.map(|o| format!("{o:?}")).collect();
    assert!(states.iter().all(|s| s == "Pass"), "{states:?}");
    assert!(t.started(&t.roots[1], 1) > OWN);
    t.finish();
}

/// Each runs a part and waits for the part of the other.
#[test]
#[ignore = "requires paired Node executables"]
fn two_roots_with_small_batches_wait_for_each_other_and_end() {
    let small = r#"{"backlogTierSize":2}"#;
    let body = "await setTimeout(150);";
    let t = trees_with(small, "edit-crossed", (2, 16), "index", body);
    let old = t.keys(&t.roots[0]);
    for root in &t.roots {
        t.change(root, 1);
    }
    for root in &t.roots {
        wait(|| t.moved_on(root, &old));
    }
    let ran = [0, 1].map(|n| t.started(&t.roots[n], 1));
    assert!(ran.iter().all(|&n| n > OWN), "{ran:?}");
    // Each end of a small batch is another moment at which both can pick.
    assert!(ran[0] + ran[1] <= 2 * OWN + 16 - OWN + 2 * LATE, "{ran:?}");
    t.finish();
}
