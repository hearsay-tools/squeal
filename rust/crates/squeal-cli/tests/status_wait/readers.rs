//! A source path's readers past the edit tier wait in the clone's memory,
//! not as a stored pending phase. A named wait must hold and move them up.
use super::Repo;
use squeal_json::Value;
use std::fs;

// The edit cut needs a runner that answers `affected`: Vitest, as in the
// engine's `discovery/edit.rs`. node:test reaches every reader uncut.
fn readers(r: &Repo, direct: usize, through: usize) {
    fs::remove_file(r.root.join("x.test.mjs")).unwrap();
    fs::write(r.root.join(".gitignore"), "node_modules/\n").unwrap();
    std::os::unix::fs::symlink(
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest"),
        r.root.join("node_modules/vitest"),
    )
    .unwrap();
    fs::write(r.root.join("package.json"), r#"{"type":"module"}"#).unwrap();
    fs::write(
        r.root.join("squeal.config.json"),
        r#"{"coverage":{"enabled":false}}"#,
    )
    .unwrap();
    fs::write(
        r.root.join("vitest.config.mjs"),
        "export default {test:{cache:false,isolate:false,include:['*.test.mjs']}};",
    )
    .unwrap();
    fs::write(r.root.join("lib.mjs"), "export const x = 1;\n").unwrap();
    fs::write(r.root.join("mid.mjs"), "export {x} from './lib.mjs';\n").unwrap();
    let body = |from: &str| {
        format!(
            "import {{it}} from 'vitest';import {{x}} from './{from}';it('x',()=>{{if(x!==1)throw Error('x')}});\n"
        )
    };
    fs::write(r.root.join("lib.test.mjs"), body("lib.mjs")).unwrap();
    for i in 0..direct {
        fs::write(r.root.join(format!("d{i}.test.mjs")), body("lib.mjs")).unwrap();
    }
    for i in 0..through {
        fs::write(r.root.join(format!("t{i}.test.mjs")), body("mid.mjs")).unwrap();
    }
    r.run(&["warmup"], 0);
}

fn assert_all_current(v: &Value, files: usize) {
    let sel = &v["selection"];
    assert_eq!(sel["outcome"], "settled", "{sel}");
    assert_eq!(sel["result"], "pass", "{sel}");
    assert_eq!(
        sel["verdict"]["testFiles"].as_i64(),
        Some(files as i64),
        "{sel}"
    );
    assert_eq!(
        sel["verdict"]["byClass"]["current"].as_i64(),
        Some(files as i64),
        "{sel}"
    );
    for f in sel["testFiles"].as_array().unwrap() {
        assert_eq!(f["state"], "current", "{f}");
        assert_eq!(f["verdict"], "pass", "{f}");
    }
}

// Benchmark beta.5 benign steps: tierSize 4 runs the namesake and four
// readers; the rest went to catch-up and the wait settled stale at once.
#[test]
#[ignore = "requires pnpm install"]
fn a_source_wait_holds_and_promotes_readers_past_the_edit_tier() {
    let r = Repo::new();
    readers(&r, 8, 0);
    fs::write(r.root.join("lib.mjs"), "export const x = 1; // edited\n").unwrap();
    let v = r.status(&["--wait=60000", "lib.mjs"], 0);
    assert_all_current(&v, 9);
}

// Benchmark beta.5 broad step: past the promotion cap the wait moves up the
// direct importers and releases the rest from catch-up's 120 s quiet wait.
#[test]
#[ignore = "requires pnpm install"]
fn a_broad_source_wait_releases_catch_up_past_the_promotion_cap() {
    let r = Repo::new();
    readers(&r, 30, 31);
    fs::write(r.root.join("lib.mjs"), "export const x = 1; // edited\n").unwrap();
    let v = r.status(&["--wait=90000", "lib.mjs"], 0);
    assert_all_current(&v, 62);
}
