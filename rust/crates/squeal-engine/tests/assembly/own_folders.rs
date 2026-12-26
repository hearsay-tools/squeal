//! 032-886. A test makes a folder in the project, loads it and removes it. Node
//! looks for its `package.json` and for `box.js` beside `box/` too, and finds
//! none. These names refuse no run, and no pass hides one that appears later.
//! Nothing here is ignored by git.
use super::later_names::follows;
use super::own_names::stores;
use super::scratch::{git, paused, project, saves, spec, start};
use super::*;

/// `load(d)` gives what the folder `d` is, as `require` does.
pub(super) const LOAD: &str = "const {createRequire}=await import('node:module');\
const load=d=>createRequire(process.cwd()+'/a.test.mjs')(process.cwd()+'/'+d);";
const JEST: &str = "const load=d=>require(process.cwd()+'/'+d);";

/// How the test names its folder, and how many inputs a run may teach at most.
const NAMES: [(&str, usize); 4] = [
    ("fs.mkdtempSync('tmp/x-')", 0),
    ("(d=>(fs.mkdirSync(d),d))('tmp/x-'+crypto.randomUUID())", 0),
    ("(d=>(fs.mkdirSync(d),d))('tmp/x-'+Date.now())", 4),
    ("fs.mkdtempSync('x-')", 0),
];

const SHAPES: [&str; 3] = [
    // The folder itself: the names that Node looks for stand beside it.
    "fs.writeFileSync(d+'/index.json','1');const v=load(d);",
    "fs.mkdirSync(d+'/plug');fs.writeFileSync(d+'/plug/index.json','1');const v=load(d+'/plug');",
    "fs.mkdirSync(d+'/plug');fs.writeFileSync(d+'/plug/package.json','{\"main\":\"m.json\"}');\
fs.writeFileSync(d+'/plug/m.json','1');const v=load(d+'/plug');",
];

fn body(load: &str, name: &str, shape: &str) -> String {
    format!(
        "{load}const d={name};try{{{shape}if(v!==1)throw Error('v')}}finally{{fs.rmSync(d,{{recursive:true}})}}"
    )
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_vitest_loads_and_removes_refuses_no_run() {
    for (name, inputs) in NAMES {
        for shape in SHAPES {
            println!("{name} {shape}");
            let t = Scratch::new("own-folders");
            let mut e = start(&t, "", &["tmp/keep"], &[], &body(LOAD, name, shape));
            stores(&t, &mut e, inputs);
            e.shutdown().unwrap();
        }
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_jest_loads_and_removes_refuses_no_run() {
    let home = Scratch::new("own-folders-kit");
    let install =
        "import {installJest} from './test/helpers/jest-env.ts'; console.log(installJest(30));";
    let kit = PathBuf::from(cancel::fixture(&home, install)).join("node_modules/jest");
    for (name, inputs) in NAMES {
        for shape in SHAPES {
            println!("{name} {shape}");
            let t = Scratch::new("own-folders-jest");
            project(&t, "", &["tmp/keep"], &[], "");
            std::os::unix::fs::symlink(
                kit.canonicalize().unwrap(),
                t.0.join("repo/node_modules/jest"),
            )
            .unwrap();
            t.write("squeal.config.json", r#"{"jest":[{"name":"kit","config":"jest.config.cjs"}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
            t.write(
                "jest.config.cjs",
                "module.exports={testEnvironment:'node',testMatch:['<rootDir>/a.test.cjs']};",
            );
            fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
            spec(&t, "a.test.cjs", &body(JEST, name, shape));
            git(&t, &["add", "-A"]);
            let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
            stores(&t, &mut e, inputs);
            e.shutdown().unwrap();
        }
    }
}

/// Each time the name comes the test runs again and fails, and when it leaves the
/// old result is back.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_that_a_load_missed_is_an_input() {
    let make = "fs.mkdirSync('tmp/gen');fs.writeFileSync('tmp/gen/index.json','1');";
    let plug = "fs.mkdirSync('tmp/gen/plug',{recursive:true});fs.writeFileSync('tmp/gen/plug/index.json','1');";
    let random = "const r=fs.mkdtempSync('tmp/x-');fs.writeFileSync(r+'/index.json','1');load(r);fs.rmSync(r,{recursive:true});";
    let gone = "fs.rmSync('tmp/gen',{recursive:true});";
    let most = "fs.rmSync('tmp/gen/plug',{recursive:true});try{fs.rmdirSync('tmp/gen')}catch{}";
    let one = "if(v!==1)throw Error('found');";
    for (body, name, text) in [
        // Beside the folder that the run made, and in its place.
        (
            format!("{make}const v=load('tmp/gen');{gone}{one}"),
            "tmp/gen.json",
            "2",
        ),
        // In the folder that the run made: it stands before the next run.
        (
            format!("{plug}const v=load('tmp/gen/plug');{most}{one}"),
            "tmp/gen/plug.json",
            "2",
        ),
        // In and beside a folder that stood before, while the run moves the names there.
        (
            format!("{random}const v=load('lib/box');{one}"),
            "lib/box/package.json",
            r#"{"main":"other.json"}"#,
        ),
        (
            format!(
                "fs.mkdirSync('lib/own');const v=load('lib/box');fs.rmdirSync('lib/own');{one}"
            ),
            "lib/box.json",
            "2",
        ),
    ] {
        println!("{name} {body}");
        let t = Scratch::new("own-folders-later");
        project(&t, "", &["tmp/keep"], &[], &format!("{LOAD}{body}"));
        fs::create_dir_all(t.0.join("repo/lib/box")).unwrap();
        t.write("lib/box/index.json", "1");
        t.write("lib/box/other.json", "2");
        git(&t, &["add", "-A"]);
        let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        saves(&mut e);
        let at = t.0.join("repo").join(name);
        follows(
            &mut e,
            false,
            || {
                fs::create_dir_all(at.parent().unwrap()).unwrap();
                fs::write(&at, text).unwrap();
            },
            || {
                let _ = fs::remove_file(&at);
                let _ = fs::remove_dir(t.0.join("repo/tmp/gen"));
            },
        );
        e.shutdown().unwrap();
    }
}

/// Somebody else makes the folder again, or the name beside it, while the run
/// lasts, and it stays.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_that_stands_after_the_run_leaves_no_result() {
    for name in ["tmp/gen/plug.json", "tmp/gen.json"] {
        let t = Scratch::new("own-folders-other");
        fs::write(t.0.join("gate"), "").unwrap();
        let body = format!(
            "{LOAD}for(const d of ['tmp/gen','tmp/gen/plug']){{fs.mkdirSync('tmp/gen/plug',{{recursive:true}});\
fs.writeFileSync(d+'/index.json','1');load(d)}}fs.rmSync('tmp/gen',{{recursive:true}});await pause();"
        );
        let mut e = start(&t, "", &["tmp/keep"], &[], &body);
        paused(&t, &mut e);
        let at = t.0.join("repo").join(name);
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        fs::write(&at, "2").unwrap();
        fs::remove_file(t.0.join("gate")).unwrap();
        let batch = result(&mut e, 0);
        assert_ne!(batch.files[0].decision, Decision::Accepted, "{batch:?}");
        e.shutdown().unwrap();
    }
}
