//! 032-1380. A test that clears an old ignored folder before it writes
//! into it. What Node looks at while it removes the folder is no look of the test.
use super::*;

const ALL: &str = "{recursive:true,force:true}";
const WRITE: &str = "fs.writeFileSync(d+'/s',''+Date.now());fs.readFileSync(d+'/s');";

/// Each form of `rm`, and then a file that is written and read again.
fn bodies() -> Vec<String> {
    let call = |d: &str, options: &str| {
        format!("await new Promise((r,x)=>fs.rm({d},{options},e=>e?x(e):r()));")
    };
    let folders = [
        format!("fs.rmSync(d,{ALL});"),
        "fs.rmSync(d,{recursive:true});".into(),
        call("d", ALL),
        format!("await fs.promises.rm(d,{ALL});"),
        "await fs.promises.rm(d,{recursive:true,maxRetries:3});".into(),
    ];
    let mut all: Vec<_> = folders
        .iter()
        .map(|rm| format!("const d='out/a';{rm}fs.mkdirSync(d);{WRITE}"))
        .collect();
    // By the name of each entry, and a folder that is new each time.
    let entry = call("d+'/'+n", ALL);
    all.push(format!(
        "const d='out/a';for(const n of ['old','s']){entry}{WRITE}"
    ));
    all.push(format!(
        "const d=fs.mkdtempSync('out/a/t-');{WRITE}await fs.promises.rm(d,{{recursive:true}});"
    ));
    all
}

/// One result, and it stands while nothing is edited.
fn saved(mut e: WorktreeEngine) {
    saves(&mut e);
    e.reconcile();
    for _ in 0..50 {
        assert!(pump(&mut e, 0).is_none());
        std::thread::sleep(Duration::from_millis(4));
    }
    assert!(e.status().files[0].current);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_vitest_clears_keeps_the_result() {
    for body in bodies() {
        println!("{body}");
        let t = Scratch::new("cleared");
        let e = start(&t, "out/\n", &[], &["out/a/old"], &body);
        saved(e);
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_folder_that_node_test_clears_keeps_the_result() {
    for body in bodies() {
        println!("{body}");
        let t = Scratch::new("cleared-node");
        t.write(".gitignore", "out/\n");
        put(&t, "out/a/old");
        let text = format!(
            "import test from 'node:test';import fs from 'node:fs';test('works',async()=>{{{body}}});"
        );
        t.write("a.test.mjs", &text);
        let e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        saved(e);
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_jest_clears_keeps_the_result() {
    let (_home, kit) = jest_looks::kit();
    for body in bodies() {
        println!("{body}");
        let t = Scratch::new("cleared-jest");
        cancel::link(&t, "jest", kit.clone());
        fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
        t.write("package.json", r#"{"name":"kit","private":true}"#);
        t.write("squeal.config.json", r#"{"jest":[{"name":"kit","config":"jest.config.js"}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
        t.write(
            "jest.config.js",
            "module.exports={testEnvironment:'node',testMatch:['<rootDir>/a.test.js']};",
        );
        t.write(".gitignore", "node_modules/\nout/\n");
        put(&t, "out/a/old");
        t.write(
            "a.test.js",
            &format!("const fs=require('fs');test('works',async()=>{{{body}}});"),
        );
        let e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        saved(e);
    }
}
