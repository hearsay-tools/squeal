//! 032-870. A long test that reaches the edited source only through another
//! module: its rest of an edit waits 120 s for quiet. How long is its failure
//! known after the source is right again?
use super::fixture::*;
use squeal_daemon::registration::Handle;
use squeal_engine::outcomes::Outcome;
use squeal_store::repos::TestFileRef;
use std::{fs, os::unix::fs::symlink, path::Path};

const QUICK: usize = 3;
const FAR: &str = "far.test.mjs";

/// Every test reads `n.mjs` through a module of its own. With one place for an
/// edit's others the quick ones have it, never `far`.
fn vitest() -> Repo {
    Repo::init(|root| {
        let put = |name: &str, text: &str| fs::write(root.join(name), text).unwrap();
        put("package.json", r#"{"type":"module"}"#);
        put(".gitignore", "node_modules/\n");
        fs::create_dir(root.join("node_modules")).unwrap();
        let vitest = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest");
        let vitest = Path::new(vitest).canonicalize().unwrap();
        symlink(vitest, root.join("node_modules/vitest")).unwrap();
        put(
            "vitest.config.mjs",
            "export default {test:{cache:false,include:['*.test.mjs']}};",
        );
        put(
            "squeal.config.json",
            r#"{"baseline":{"onStart":"lookup-then-run-missing"},"runner":{"tierSize":1},
              "coverage":{"enabled":false},"lint":{"enabled":false}}"#,
        );
        put("n.mjs", "export default 1;");
        for n in 0..QUICK {
            put(&format!("m{n}.mjs"), "export {default} from './n.mjs';");
            let test = format!("import {{it}} from 'vitest';import './m{n}.mjs';it('q',()=>{{}});");
            put(&format!("q{n}.test.mjs"), &test);
        }
        put("mid.mjs", "export {default} from './n.mjs';");
        put(
            FAR,
            "import {it} from 'vitest';import n from './mid.mjs';
it('far',async()=>{await new Promise(r=>setTimeout(r,1200));if(!n)throw Error('zero')});",
        );
    })
}

/// Whether each file has a result at its present key, and which ones fail.
fn state(h: &Handle) -> (bool, Vec<String>) {
    let Ok(seen) = h.refresh(true, end()) else {
        return (false, vec![]); // It lists the files.
    };
    let files = seen.detail.unwrap().files;
    let all = files.len() == QUICK + 1 && files.iter().all(|f| f.current);
    let fails = files.into_iter().filter(|f| {
        let known = f.known.iter().flat_map(|k| &k.states);
        known.into_iter().any(|s| s.outcome == Outcome::Fail)
    });
    (all, fails.map(|f| f.file.path).collect())
}
fn runs(repo: &Repo) -> i64 {
    repo.read(|tx| tx.query_row("SELECT count(*) FROM runs", [], |r| r.get(0)))
}
fn write(repo: &Repo, text: &str) {
    fs::write(repo.root.join("n.mjs"), text).unwrap();
}
/// Breaks the source. Somebody waits for all tests, so none waits for quiet.
fn broken(repo: &Repo, h: &Handle) {
    write(repo, "export default 0;");
    wait(|| !state(h).0);
    let quick = (0..QUICK).map(|n| format!("q{n}.test.mjs"));
    let all = quick.chain([FAR.to_owned()]);
    let all: Vec<_> = all.map(|path| TestFileRef::new("", path)).collect();
    crate::late::beside_edit(|| h.request(all.clone(), 60_000, end()));
    wait(|| state(h) == (true, vec![FAR.into()]));
}

/// The result that this worktree has for the old text stands at once, during
/// the quiet and also right after a restart.
#[test]
#[ignore = "requires paired Node executables"]
fn the_old_text_ends_a_far_failure_without_a_run() {
    let repo = vitest();
    let (pool, _) = single_slot(&repo);
    let mut h = pool.start(settings(&repo.root)).unwrap();
    wait(|| state(&h) == (true, vec![]));
    broken(&repo, &h);
    let ran = runs(&repo);
    for restart in [false, true] {
        if restart {
            assert!(!h.retire(end()).unwrap().failed);
            h = pool.start(settings(&repo.root)).unwrap();
        }
        write(&repo, "export default 1;");
        wait(|| state(&h) == (true, vec![]));
        // The state that fails has a result of its own too.
        write(&repo, "export default 0;");
        wait(|| state(&h) == (true, vec![FAR.into()]));
        assert_eq!(runs(&repo), ran, "restart {restart}");
    }
    assert!(!h.retire(end()).unwrap().failed);
}
