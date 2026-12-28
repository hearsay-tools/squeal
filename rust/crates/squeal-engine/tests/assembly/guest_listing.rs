//! 032-1106. A second reader of a directory whose view we already held.
use super::lanes::{FAIL, PASS, Watched};
use super::missed_there::there;
use super::scratch::{git, project, spec};
use super::*;

fn run(t: &Scratch, setup: &str) -> Watched {
    let body = "if(globalThis.bad)throw Error('new');";
    project(t, "", &["data/seed"], &[], body);
    spec(t, "b.test.mjs", body);
    t.write("squeal.config.json",r#"{"runner":{"tierSize":1,"backlogTierSize":1},"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    t.write(
        "vitest.config.mjs",
        "export default {test:{cache:false,include:['*.test.mjs'],setupFiles:['./setup.mjs']}};",
    );
    t.write("setup.mjs", setup);
    git(t, &["add", "-A"]);
    let mut w = Watched::new(there(t));
    w.settled();
    w
}

fn readers(t: &Scratch, setup: &str) -> Watched {
    let w = run(t, setup);
    // Cold A, then its keyed retry and B at its grown key, in either order.
    let a = &w.batches[0].files[0].file.path;
    assert_eq!(w.said(a), [(Decision::Stale, None), PASS]);
    assert_eq!(w.batches.len(), 3, "{:?}", w.batches);
    for s in w.e.status().files {
        let f = w
            .batches
            .iter()
            .skip(1)
            .flat_map(|b| &b.files)
            .find(|f| f.file == s.file)
            .unwrap();
        assert_eq!(f.remote.as_deref(), Some("fake"));
        assert_eq!(f.key, s.key);
        assert_eq!(f.states[0].outcome, Outcome::Pass);
    }
    w
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn only_the_first_guest_reader_repeats() {
    let t = Scratch::new("guest-list");
    let mut w = readers(
        &t,
        r#"import fs from 'node:fs';
const names=fs.readdirSync('data');
globalThis.bad=fs.readFileSync('data/seed','utf8')!=='old'||fs.existsSync('data/none')||names.includes('extra');"#,
    );
    for want in [FAIL, PASS] {
        w.batches.clear();
        if want == FAIL {
            t.write("data/extra", "new");
        } else {
            fs::remove_file(t.0.join("repo/data/extra")).unwrap();
        }
        let before = w.e.status().revision;
        w.e.reconcile();
        w.until("edit", |w| {
            w.e.control().ready && w.e.status().revision > before
        });
        // Release the two-minute quiet wait. This enqueues no work.
        w.e.commit_moment();
        w.until("both readers ran", |w| {
            ["a.test.mjs", "b.test.mjs"]
                .iter()
                .all(|p| w.said(p).contains(&want))
        });
        w.settled();
    }
    w.e.shutdown().unwrap();
}

/// The guest proves file blobs, not the names a neighbour put on its disk.
/// Both the keyed retry and the first run at the grown key saw that name.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_guest_neighbours_write_is_the_same_for_keyed_and_grown() {
    let t = Scratch::new("guest-neighbour");
    let w = readers(
        &t,
        r#"import fs from 'node:fs';import {execFileSync as sh} from 'node:child_process';
sh('/bin/sh',['-c',': > data/guest']);
try { globalThis.bad=!fs.readdirSync('data').includes('guest') }
finally { sh('/bin/sh',['-c','rm data/guest']) }"#,
    );
    w.e.shutdown().unwrap();
}

/// Absent files are not key segments. Adding just a listing must not give
/// them the exception for keys grown by a new present file.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn listing_alone_does_not_excuse_an_absent_file() {
    let t = Scratch::new("guest-absent");
    let w = run(
        &t,
        "import fs from 'node:fs';fs.readdirSync('data');globalThis.bad=fs.existsSync('data/none');",
    );
    for path in ["a.test.mjs", "b.test.mjs"] {
        assert_eq!(w.said(path), [(Decision::Stale, None), PASS]);
    }
    w.e.shutdown().unwrap();
}
