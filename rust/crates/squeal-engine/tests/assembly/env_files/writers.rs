//! A test writing a file does not prove that the reader of the file saw
//! the intended bytes. It also says nothing about a sibling which never read it.
use super::*;

const SAME: &str = "fs.writeFileSync('.env.local','GENERATED=1\\n')";
const PULL: &str = "run(process.execPath,['generate.cjs'])";
const TEMP: &str = "fs.writeFileSync('.env','TMP=1');fs.unlinkSync('.env')";
const READ: &str =
    "fs.writeFileSync('.env','TMP=1');try{fs.readFileSync('.env');WAIT}finally{CLEAN}";

fn fixture(name: &str, body: &str, setup: bool) -> Scratch {
    let t = project(name, "vitest", FORMS[0]);
    for file in ["b.spec.mjs", "c.spec.mjs", "d.spec.mjs"] {
        t.write(file, &spec(FORMS[0].2));
    }
    if body == SAME || body == PULL {
        t.write(".env.local", "GENERATED=1\n");
    }
    if setup {
        t.write(
            "vitest.config.mjs",
            "export default {test:{include:['*.spec.mjs'],globalSetup:'./setup.mjs'}}",
        );
        t.write(
            "generate.cjs",
            &format!("const fs=require('node:fs');{SAME}"),
        );
        t.write("setup.mjs", &format!("import fs from 'node:fs';import {{execFileSync as run}} from 'node:child_process';export default function(){{{body}}}"));
    } else {
        t.write("a.spec.mjs", &format!("import fs from 'node:fs';import {{it}} from 'vitest';it('writer',async()=>{{{body}}})"));
    }
    t
}

fn check(t: Scratch, reader: bool) {
    let mut live = Live::start(&t);
    until_in(30, || {
        live.step();
        let c = live.0.control();
        let files = live.0.status().files;
        c.ready
            && !c.running
            && files.len() == 4
            && files
                .iter()
                .all(|f| f.current || f.phase == Some(Phase::Unknown) && f.known.is_some())
    });
    let status = live.0.status();
    for f in &status.files {
        if reader && f.file.path == "a.spec.mjs" {
            if t.0.join("repo/.env").exists() {
                assert!(!f.current, "reader of intermediate bytes counted");
            }
            continue;
        }
        assert!(
            f.current && f.known.as_ref().unwrap().states[0].outcome == Outcome::Pass,
            "{} {:?}",
            f.file.path,
            f.known
        );
    }
    if !reader {
        // A restart is not a request for another run, even past backoff.
        live.1 -= Duration::from_secs(120);
        assert_eq!(live.rest(), 0);
        assert!(live.0.status().files.iter().all(|f| f.current));
    }
    live.0.shutdown().unwrap();
}

macro_rules! writer {
    ($name:ident, $body:expr, $setup:expr) => {
        #[test]
        #[ignore = "requires SQUEAL_NODE and pnpm install"]
        fn $name() {
            check(fixture(stringify!($name), $body, $setup), false);
        }
    };
}
writer!(identical, SAME, false);
writer!(setup, SAME, true);
writer!(pull, PULL, true);
writer!(temporary, TEMP, false);

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn reads_own_temporary_file() {
    for wait in ["", "await new Promise(r=>setTimeout(r,200))"] {
        let body = READ
            .replace("WAIT", wait)
            .replace("CLEAN", "fs.unlinkSync('.env')");
        check(fixture("temp-read", &body, false), true);
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn restores() {
    let body = READ
        .replace("WAIT", "")
        .replace("CLEAN", "fs.writeFileSync('.env','TMP=0')");
    let t = fixture("restore", &body, false);
    t.write(".env", "TMP=0");
    check(t, true);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn changes_each_time() {
    for name in [".env", ".env.local"] {
        let body = format!("fs.writeFileSync('{name}','A='+Date.now())");
        let t = fixture("change", &body, false);
        let mut live = Live::start(&t);
        until_in(30, || {
            live.step();
            live.0.status().files.iter().any(|f| {
                f.known
                    .as_ref()
                    .and_then(|k| k.states[0].summary.as_ref())
                    .is_some_and(|s| s.to_string_lossy().contains("3 runs in a row"))
            })
        });
        live.step(); // Let a timed rest, if any, set its deadline.
        live.1 -= Duration::from_secs(120);
        assert_eq!(live.rest(), 0, "{body}");
        let status = live.0.status();
        for file in status.files {
            assert_eq!(file.phase, Some(Phase::Unknown));
            let why = file.known.unwrap().states[0].summary.clone().unwrap();
            let why = why.to_string_lossy();
            assert!(
                why.contains(name) && why.contains("writes") && why.contains("when you ask"),
                "{why}"
            );
        }
        // An edit to the writer wakes that file. Editing the shared
        // input wakes the others too, even without an explicit request.
        t.write("a.spec.mjs", &spec(FORMS[0].2));
        until(|| {
            live.step();
            live.0
                .status()
                .files
                .iter()
                .any(|f| f.file.path == "a.spec.mjs" && f.current)
        });
        t.write(name, "A=stable");
        live.ends(&Outcome::Pass);
        live.0.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn setup_reads() {
    for kind in ["globalSetup", "setupFiles"] {
        let t = fixture("setup-reader", SAME, true);
        t.write(
            "vitest.config.mjs",
            &format!("export default {{test:{{include:['*.spec.mjs'],{kind}:'./setup.mjs'}}}}"),
        );
        t.write("setup.mjs", &format!("import fs from 'node:fs';fs.readFileSync('.env.local');{SAME};export default function(){{}}"));
        let mut live = Live::start(&t);
        let mut batch = None;
        until(|| {
            batch = live.step();
            batch.is_some()
        });
        for file in batch.unwrap().files {
            assert_ne!(file.decision, Decision::Accepted, "{kind}");
        }
        live.0.shutdown().unwrap();
    }
}
