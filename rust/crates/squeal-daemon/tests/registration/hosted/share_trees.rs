//! Worktrees of one clone with a result of each file, whose tests tell where
//! they ran (032-1230).
use super::*;
use crate::engine::wait;
use std::collections::HashMap;

pub struct Trees {
    pub h: Hosted,
    pub roots: Vec<PathBuf>,
    pub handles: HashMap<PathBuf, Handle>,
    pub files: usize,
}

/// Node runs each file on its own, and a batch of Vitest is one run.
#[derive(Clone, Copy, PartialEq)]
pub enum Runner {
    Node,
    Vitest,
}

/// `count` worktrees with a result of each file. Every test loads `dep.mjs`,
/// by way of `from`. `body` has `here`, the name of its worktree, `file`, `dep`
/// and `last`, the file that takes longest and so is no first test of an edit.
/// `policy` has more settings.
pub fn trees(
    (runner, policy): (Runner, &str),
    label: &str,
    (count, files): (usize, usize),
    from: &str,
    body: &str,
) -> Trees {
    let repo = Store::live();
    let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
    let group = match runner {
        Runner::Vitest => String::new(),
        Runner::Node => {
            format!(r#""nodeTest":[{{"name":"app","node":"{node}","include":["*.test.mjs"]}}],"#)
        }
    };
    let config = format!(
        r#"{{"baseline":{{"onStart":"lookup-then-run-missing"}},{group}
        {policy}"coverage":{{"enabled":false}},"lint":{{"enabled":false}}}}"#
    );
    let library = match runner {
        Runner::Node => "import test from 'node:test';",
        Runner::Vitest => "import {test} from 'vitest';",
    };
    let test = format!(
        r#"{library}
import {{appendFileSync,existsSync}} from 'node:fs';
import {{setTimeout}} from 'node:timers/promises';
import {{dep}} from './{from}.mjs';
test('works',async()=>{{
 const [here,file] = import.meta.url.split('/').slice(-2);
 const last = '{}.test.mjs';
 if (file === last) await setTimeout(400);
 if (!dep) return;
 appendFileSync('../starts',[here,file,dep].join(' ')+'\n');
 {body}
}});"#,
        files - 1
    );
    let write = |name: &str, text: &str| fs::write(repo.root.join(name), text).unwrap();
    write("squeal.config.json", &config);
    write(".gitignore", "node_modules/\n");
    if runner == Runner::Vitest {
        let config =
            "export default {test:{cache:false,testTimeout:60000,include:['*.test.mjs']}};";
        write("vitest.config.mjs", config);
        write("package.json", r#"{"type":"module"}"#);
    }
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
    // A batch of Vitest keeps a slot for each of its files until it ends.
    let h = Hosted::new(repo, label, if runner == Runner::Node { 4 } else { 32 });
    let mut t = Trees {
        h,
        roots,
        handles: HashMap::new(),
        files,
    };
    for root in t.roots.clone() {
        let modules = root.join("node_modules");
        fs::create_dir(&modules).unwrap();
        if runner == Runner::Vitest {
            let vitest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/vitest");
            let vitest = vitest.canonicalize().unwrap();
            std::os::unix::fs::symlink(vitest, modules.join("vitest")).unwrap();
        }
        let handle = t.h.start(&root).unwrap();
        t.handles.insert(root.clone(), handle);
        wait(|| t.current(&root));
    }
    t
}

impl Trees {
    pub fn change(&self, root: &Path, dep: u32) {
        let text = format!("export const dep = {dep};\n");
        fs::write(root.join("dep.mjs"), text).unwrap();
    }
    /// What an edit leaves to a batch waits for a quiet time or a commit.
    pub fn commit(&self, root: &Path) {
        crate::common::git(root, &["commit", "-qam", "change"]);
        self.handles[root].refresh(false, end()).unwrap();
    }
    pub fn keys(&self, root: &Path) -> Vec<Option<String>> {
        self.h.repo.read(|tx| {
            tx.prepare("SELECT key FROM test_file_keys WHERE worktree_id=? ORDER BY path")?
                .query_map([id(root)], |r| r.get(0))?
                .collect()
        })
    }
    /// How many files are current.
    pub fn done(&self, root: &Path) -> usize {
        let status = self.handles[root].status(true, end()).unwrap();
        let files = status.detail.unwrap().files;
        files.iter().filter(|f| f.current).count()
    }
    pub fn current(&self, root: &Path) -> bool {
        self.done(root) == self.files
    }
    /// Every file has a result at a key that it did not have in `old`.
    pub fn moved_on(&self, root: &Path, old: &[Option<String>]) -> bool {
        let new = self.keys(root);
        new.len() == old.len()
            && (new.iter().zip(old)).all(|(new, old)| new.is_some() && new != old)
            && self.current(root)
    }
    /// The files that each worktree started since the first change.
    pub fn starts(&self) -> Vec<(String, String, u32)> {
        let path = self.h.repo.root.parent().unwrap().join("starts");
        let text = fs::read_to_string(path).unwrap_or_default();
        let line = |line: &str| {
            let mut words = line.split(' ');
            let mut word = || words.next().unwrap().to_owned();
            (word(), word(), word().parse().unwrap())
        };
        text.lines().map(line).collect()
    }
    pub fn started(&self, root: &Path, dep: u32) -> usize {
        let here = root.file_name().unwrap().to_str().unwrap();
        let starts = self.starts();
        starts.iter().filter(|s| s.0 == here && s.2 == dep).count()
    }
    pub fn go(&self) {
        fs::write(self.h.repo.root.parent().unwrap().join("go"), "").unwrap();
    }
    pub fn finish(self) {
        for handle in self.handles.into_values() {
            assert!(!retire(&handle).failed);
        }
        assert_eq!(self.h.finish(), Health::Ended);
    }
}
