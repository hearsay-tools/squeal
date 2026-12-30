//! 032-1221. One test file in two projects. The engine names the readers of a
//! path by their paths, and the stored lists say which of the projects is meant.
//! Another worktree with other content can have written the list of one of them:
//! then nothing says that this one does not read the path.
use super::*;

const PROJECTS: &str = "import {fileURLToPath} from 'node:url';
const at=(name)=>fileURLToPath(new URL(`./${name}.mjs`,import.meta.url));
export default {test:{cache:false,projects:['left','right'].map(name=>(
{resolve:{alias:{'#who':at(name)}},test:{name,include:['t.test.mjs']}}))}};";

const BOTH: &str =
    "const {test}=process.env.VITEST?await import('vitest'):await import('node:test');
test('works',()=>{if(!process.env.VITEST)throw Error('bad')});";

/// The file passes in one project and fails in `red`.
fn repo(vitest: &str, test: &str, more: &str) -> Repo {
    let r = Repo::new();
    let put = |name: &str, text: &str| fs::write(r.root.join(name), text).unwrap();
    fs::remove_file(r.root.join("x.test.mjs")).unwrap();
    std::os::unix::fs::symlink(
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest"),
        r.root.join("node_modules/vitest"),
    )
    .unwrap();
    put(".gitignore", "node_modules/\n");
    put("package.json", r#"{"type":"module"}"#);
    let inputs = r#""inputs":{"t.test.mjs":["signal.txt"]}"#;
    let config = format!(r#"{{{more}{inputs},"coverage":{{"enabled":false}}}}"#);
    put("squeal.config.json", &config);
    put("vitest.config.mjs", vitest);
    put("t.test.mjs", test);
    put("left.mjs", "export default 'good';");
    put("right.mjs", "export default 'bad';");
    put("signal.txt", "ok");
    r.run(&["warmup"], 1);
    r
}

/// The list of this project is from a worktree with another key now.
fn taken(r: &Repo, project: &str) {
    let db = rusqlite::Connection::open(r.root.join(".git/squeal/store.sqlite")).unwrap();
    db.execute_batch(&format!(
        "BEGIN IMMEDIATE;
        INSERT INTO worktrees SELECT 'second',root||'-second',common_dir,0,registered_at,
            'socket',0,unixepoch()*1000,60000,'1' FROM worktrees LIMIT 1;
        INSERT INTO test_file_keys SELECT 'second',project,path,'other',revision,NULL
            FROM test_file_keys WHERE project='{project}';
        UPDATE test_files SET updated_by='second' WHERE project='{project}';
        COMMIT;"
    ))
    .unwrap();
    assert_eq!(db.changes(), 1, "{project}");
}

fn projects(v: &Value) -> Vec<String> {
    let files = v["selection"]["testFiles"].as_array().unwrap();
    let project = |f: &Value| f["project"].as_str().unwrap().to_owned();
    let mut all: Vec<_> = files.iter().map(project).collect();
    all.sort();
    all
}

#[test]
#[ignore = "requires pnpm install"]
fn a_project_whose_list_a_peer_wrote_is_not_left_out() {
    let test = "import {test} from 'vitest';import who from '#who';
        test('works',()=>{if(who!=='good')throw Error('bad')});";
    let r = repo(PROJECTS, test, "");
    let wait = |path: &str, code: i32| projects(&r.status(&["--wait=20000", path], code));
    assert_eq!(wait("signal.txt", 1), ["left", "right"]);
    // Both lists are there, and only one has this file.
    assert_eq!(wait("left.mjs", 0), ["left"]);
    taken(&r, "right");
    assert_eq!(wait("signal.txt", 1), ["left", "right"]);
    assert_eq!(wait("left.mjs", 1), ["left", "right"]);
    assert_eq!(wait("right.mjs", 1), ["right"]);
}

#[test]
#[ignore = "requires pnpm install"]
fn nor_is_the_file_of_another_runner() {
    let vitest = "export default {test:{cache:false,include:['t.test.mjs']}};";
    let more = r#""nodeTest":[{"name":"red","include":["t.test.mjs"]}],"#;
    let r = repo(vitest, BOTH, more);
    let wait = || projects(&r.status(&["--wait=20000", "signal.txt"], 1));
    let both = wait();
    assert!(both.len() == 2 && both.contains(&"red".into()), "{both:?}");
    taken(&r, "red");
    assert_eq!(wait(), both);
}
