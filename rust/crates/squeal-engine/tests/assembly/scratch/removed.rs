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
        call("d", ALL),
        format!("await fs.promises.rm(d,{ALL});"),
        "await fs.promises.rm(d,{recursive:true,force:true,maxRetries:3});".into(),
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
        let e = start_jest(&t, kit.clone(), "out/a/old", &body);
        saved(e);
    }
}

fn start_jest(t: &Scratch, kit: std::path::PathBuf, old: &str, body: &str) -> WorktreeEngine {
    cancel::link(t, "jest", kit);
    fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
    t.write("package.json", r#"{"name":"kit","private":true}"#);
    t.write("squeal.config.json", r#"{"jest":[{"name":"kit","config":"jest.config.js"}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    t.write(
        "jest.config.js",
        "module.exports={testEnvironment:'node',testMatch:['<rootDir>/a.test.js']};",
    );
    t.write(".gitignore", "node_modules/\nout/\n");
    put(t, old);
    t.write(
        "a.test.js",
        &format!("const fs=require('fs');test('works',async()=>{{{body}}});"),
    );
    WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap()
}

/// What the test asks of the folder before it removes it, and what somebody else changes
/// there after the run. Then a fresh run fails, so no result may stand.
const ASKED: [(&str, Change); 18] = [
    (
        "if(fs.readdirSync(d).includes('bad'))throw 1;RM",
        Change::Name,
    ),
    (
        "if(fs.readdirSync(d,{withFileTypes:true}).some(f=>f.name==='bad'))throw 1;RM",
        Change::Name,
    ),
    (
        "if(fs.readdirSync(d,{recursive:true}).includes('bad'))throw 1;RM",
        Change::Name,
    ),
    (
        "if((await fs.promises.readdir(d)).includes('bad'))throw 1;RM",
        Change::Name,
    ),
    (
        "for await(const f of await fs.promises.opendir(d))if(f.name==='bad')throw 1;RM",
        Change::Name,
    ),
    ("if(fs.existsSync(d+'/bad'))throw 1;RM", Change::Name),
    (
        "if(fs.statSync(d+'/bad',{throwIfNoEntry:false}))throw 1;RM",
        Change::Name,
    ),
    (
        "const gone=fs.promises.rm(d,ALL);const bad=fs.readdirSync(d).includes('bad');await gone;if(bad)throw 1;",
        Change::Name,
    ),
    (
        "const gone=new Promise(r=>fs.rm(d,ALL,r));const bad=fs.readdirSync(d).includes('bad');await gone;if(bad)throw 1;",
        Change::Name,
    ),
    ("if(!fs.statSync(d).isDirectory())throw 1;RM", Change::Kind),
    (
        "if(fs.readdirSync('out').includes('bad'))throw 1;RM",
        Change::Beside,
    ),
    // Not surely for whatever stands there.
    ("await fs.promises.rm(d+'/f',{force:true});", Change::File),
    (
        "await fs.promises.rm(d+'/f',{force:true,recursive:false});",
        Change::File,
    ),
    (
        "await new Promise((r,x)=>fs.rm(d+'/f',{force:true},e=>e?x(e):r()));",
        Change::File,
    ),
    // Node reads the first option by a call of the test, and does not see the second.
    (
        "let bad;const o={recursive:true,force:true,get maxRetries(){bad??=fs.readdirSync(d).includes('bad');return 0}};RMOif(bad)throw 1;",
        Change::Name,
    ),
    (
        "const o=Object.defineProperty({force:true},'recursive',{value:true});await fs.promises.rm(d+'/f',o);",
        Change::File,
    ),
    (
        "const o=Object.defineProperty({force:true},'recursive',{value:true});await new Promise((r,x)=>fs.rm(d+'/f',o,e=>e?x(e):r()));",
        Change::File,
    ),
    // It says whether the folder was there.
    ("await fs.promises.rm(d,{recursive:true});", Change::Gone),
];
#[derive(Clone, Copy)]
enum Change {
    /// A new name in the folder.
    Name,
    /// A file in its place.
    Kind,
    /// A new name beside it.
    Beside,
    /// A folder in the place of a file of it.
    File,
    /// No folder.
    Gone,
}
impl Change {
    fn by_somebody(self, t: &Scratch) {
        let at = |name: &str| t.0.join("repo/out").join(name);
        match self {
            Self::Name => fs::write(at("a/bad"), "1").unwrap(),
            Self::Beside => fs::write(at("bad"), "1").unwrap(),
            Self::Gone => fs::remove_dir_all(at("a")).unwrap(),
            Self::Kind => {
                fs::remove_dir_all(at("a")).unwrap();
                fs::write(at("a"), "1").unwrap();
            }
            Self::File => {
                let _ = fs::remove_file(at("a/f"));
                fs::create_dir(at("a/f")).unwrap();
            }
        }
    }
}

/// Each of them with each form of `rm`.
fn asked() -> Vec<(String, Change)> {
    let forms = [
        "fs.rmSync(d,ALL);",
        "await fs.promises.rm(d,ALL);",
        "await new Promise((r,x)=>fs.rm(d,ALL,e=>e?x(e):r()));",
    ];
    let mut all = vec![];
    for (body, change) in ASKED {
        let count = if body.contains("RM") { 3 } else { 1 };
        for form in &forms[..count] {
            let own = form.replace("ALL", "o");
            let body = body.replace("RMO", &own).replace("RM", form);
            let body = body.replace("ALL", ALL);
            let make = "fs.mkdirSync(d,{recursive:true});";
            all.push((format!("const d='out/a';{body}{make}"), change));
        }
    }
    all
}

/// The bodies whose saved pass outlives the change. `start` gives a test with this body.
fn outlived(start: impl Fn(&Scratch, &str) -> WorktreeEngine) -> Vec<String> {
    let mut wrong = vec![];
    for (body, change) in asked() {
        let t = Scratch::new("asked");
        let mut e = start(&t, &body);
        // The second run finds what the first one left.
        for _ in 0..2 {
            result(&mut e, 0);
            if e.status().files[0].current {
                break;
            }
        }
        let saved = e.status().files[0].current;
        change.by_somebody(&t);
        e.reconcile();
        for _ in 0..30 {
            pump(&mut e, 0);
            std::thread::sleep(Duration::from_millis(4));
        }
        if saved && e.status().files[0].current {
            wrong.push(body);
        }
        e.shutdown().unwrap();
    }
    wrong
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn what_a_vitest_test_asks_of_a_folder_that_it_removes_is_an_input() {
    let wrong = outlived(|t, body| start(t, "out/\n", &[], &["out/a/f"], body));
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn what_a_jest_test_asks_of_a_folder_that_it_removes_is_an_input() {
    let (_home, kit) = jest_looks::kit();
    let wrong = outlived(|t, body| start_jest(t, kit.clone(), "out/a/f", body));
    assert!(wrong.is_empty(), "{wrong:#?}");
}
