//! A new file can stand before the one that an import without an extension
//! finds now: Vite takes `vx.mjs` before `vx.js`. Then the old pass is wrong.
use super::fixture::*;
use squeal_daemon::journal::Journal;
use std::{fs, os::unix::fs::symlink, path::Path};

const FILES: usize = 12;

/// `folder`: where the imported module is. `listed`: another test lists it.
fn repo(folder: &str, listed: bool) -> Repo {
    Repo::init(|root| {
        let put = |name: &str, text: &str| fs::write(root.join(name), text).unwrap();
        fs::create_dir_all(root.join(folder)).unwrap();
        fs::create_dir(root.join("node_modules")).unwrap();
        let vitest = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../node_modules/vitest")
            .canonicalize();
        symlink(vitest.unwrap(), root.join("node_modules/vitest")).unwrap();
        put("package.json", r#"{"type":"module"}"#);
        put(".gitignore", "node_modules/\n.build/\n");
        put(
            "vitest.config.mjs",
            "export default {test:{cache:false,include:['*.test.mjs']}};",
        );
        put(
            "squeal.config.json",
            r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#,
        );
        put(&format!("{folder}/vx.js"), "export default 2;");
        let import = format!(
            "import {{test}} from 'vitest';import v from './{folder}/vx';
test('t',()=>{{if(v!==2)throw Error('v')}});"
        );
        put("x.test.mjs", &import);
        let read = match listed {
            true => format!("fs.readdirSync('{folder}')"),
            false => String::new(),
        };
        for i in 1..FILES {
            let read = if i == 1 { read.as_str() } else { "" };
            put(
                &format!("{i}.test.mjs"),
                &format!(
                    "import {{test}} from 'vitest';import fs from 'node:fs';test('t',()=>{{{read}}});"
                ),
            );
        }
    })
}

fn current(j: &mut Journal) {
    drive(j, |j| {
        let files = j.engine().status().files;
        j.engine().control().ready && files.len() == FILES && files.iter().all(|f| f.current)
    });
}

/// What the store calls current of the test that imports.
fn says(repo: &Repo, j: &Journal) -> Option<String> {
    let id = j.engine().worktree().to_owned();
    repo.read(|tx| {
        use rusqlite::OptionalExtension;
        tx.query_row(
            "SELECT s.outcome FROM known_states s JOIN checks c ON c.id=s.check_id
            WHERE s.worktree_id=? AND s.validity='current' AND c.test_path='x.test.mjs'",
            [id],
            |r| r.get(0),
        )
        .optional()
    })
}

fn case(folder: &str, listed: bool) {
    let repo = repo(folder, listed);
    let mut j = repo.start("own");
    current(&mut j);
    assert_eq!(says(&repo, &j).as_deref(), Some("pass"));
    fs::write(repo.root.join(folder).join("vx.mjs"), "export default 1;").unwrap();
    j.engine_mut().reconcile();
    j.engine_mut().step(1, 1000).unwrap();
    let kept = j.engine().pending_withdrawal().map(|f| f.len());
    commit(&mut j);
    let first = says(&repo, &j);
    current(&mut j);
    let listing = says(&repo, &j);
    j.engine_mut().reconcile();
    j.engine_mut().step(1, 1000).unwrap();
    current(&mut j);
    let again = says(&repo, &j);
    j.retire().unwrap();
    let mut j = repo.start("again");
    current(&mut j);
    let restart = says(&repo, &j);
    j.retire().unwrap();
    eprintln!(
        "SHADOW {folder} listed {listed}: withdrawn {kept:?}; directly after {first:?}, after the next listing {listing:?}, after one more look {again:?}, after a restart {restart:?}"
    );
    assert_ne!(first.as_deref(), Some("pass"), "directly after");
    assert_eq!(listing.as_deref(), Some("fail"), "after the next listing");
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn in_an_ignored_folder_that_a_test_lists() {
    case(".build", true);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn in_an_ignored_folder_that_no_test_lists() {
    case(".build", false);
}
/// The control: Git tells of the new name.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn in_a_folder_of_the_project() {
    case("src", true);
}
