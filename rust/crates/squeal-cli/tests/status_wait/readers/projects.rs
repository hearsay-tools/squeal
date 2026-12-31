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
        INSERT INTO main.test_file_keys SELECT 'second',project,path,'other',revision,NULL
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

/// The same with two worktrees. The peer has written the list of `right` at
/// another key. An edit of `u.test.mjs` leaves other lists there, but not one of
/// a file with two projects: only its own list tells that `right` does not read
/// `left.mjs`. A worktree takes all its lists back as long as they are few, so
/// these two are long.
#[test]
#[ignore = "requires pnpm install"]
fn two_projects_are_told_apart_after_a_peer_wrote_their_lists() {
    let test = "import {test} from 'vitest';import who from '#who';
        test('works',()=>{if(who!=='good')throw Error('bad')});";
    let vitest = PROJECTS.replace("'t.test.mjs'", "name[0]==='l'?'*.test.mjs':'t.test.mjs'");
    let r = repo(&vitest, test, "");
    // No path here may have over 1,024 bytes, or macOS refuses it.
    let deep = vec!["d".repeat(240); 2].join("/");
    fs::create_dir_all(r.root.join("data").join(&deep)).unwrap();
    for n in 0..4500 {
        fs::write(r.root.join(format!("data/{deep}/{n}")), "").unwrap();
    }
    let inputs =
        r#"{"inputs":{"t.test.mjs":["signal.txt","data/**"]},"coverage":{"enabled":false}}"#;
    fs::write(r.root.join("squeal.config.json"), inputs).unwrap();
    let other = "import {test} from 'vitest';test('works',()=>{});";
    fs::write(r.root.join("u.test.mjs"), other).unwrap();
    let git = |args: &[&str]| {
        let user = ["-c", "user.name=T", "-c", "user.email=t@example.org"];
        let status = r.cmd("git").args(user).args(args).status().unwrap();
        assert!(status.success(), "{args:?}");
    };
    git(&["add", "."]);
    git(&["commit", "-qm", "two"]);
    r.run(&["warmup"], 1);
    let peer = r.home.join("peer");
    git(&["worktree", "add", "-q", "--detach", "../peer"]);
    let modules = r.root.join("node_modules");
    std::os::unix::fs::symlink(modules, peer.join("node_modules")).unwrap();
    fs::write(peer.join("right.mjs"), "export default 'bad';// peer").unwrap();
    let there = |args: &[&str], code: i32| {
        let mut squeal = r.cmd(env!("CARGO_BIN_EXE_squeal"));
        let out = squeal.current_dir(&peer).args(args).output().unwrap();
        assert_eq!(out.status.code(), Some(code), "{args:?} {out:?}");
    };
    // Who wrote the list of `right`, and when that of `u.test.mjs` was written.
    let lists = || {
        let db = rusqlite::Connection::open(r.root.join(".git/squeal/store.sqlite")).unwrap();
        let sql = "SELECT (SELECT root FROM worktrees WHERE id=t.updated_by),
            length(t.closure_paths),u.updated_at,u.updated_by FROM test_files t, test_files u
            WHERE t.project='right' AND u.path='u.test.mjs'";
        db.query_row(sql, [], |row| {
            let by = row.get::<_, Option<String>>(0)?.unwrap_or_default();
            let u: (i64, String) = (row.get(2)?, row.get(3)?);
            Ok((std::path::PathBuf::from(by), row.get::<_, i64>(1)?, u))
        })
        .unwrap()
    };
    there(&["start"], 0);
    there(&["status", "--wait=20000", "t.test.mjs"], 1);
    let (by, length, before) = lists();
    assert_eq!(by, peer);
    assert!(length * 2 > 4 << 20, "{length}");
    fs::write(r.root.join("u.test.mjs"), format!("{other}// new")).unwrap();
    let wait = |path: &str, code: i32| projects(&r.status(&["--wait=20000", path], code));
    assert_eq!(wait("u.test.mjs", 0), ["left"]);
    let (by, _, after) = lists();
    assert_ne!(before, after, "no listing was stored");
    let told = |path: &str, code: i32| projects(&r.status(&[path], code));
    for (path, code, names) in [
        ("left.mjs", 0, &["left"][..]),
        ("right.mjs", 1, &["right"]),
        // Both read these.
        ("signal.txt", 1, &["left", "right"]),
        ("t.test.mjs", 1, &["left", "right"]),
    ] {
        assert_eq!(wait(path, code), names, "a wait on {path}");
        assert_eq!(told(path, code), names, "{path}");
    }
    assert_eq!(by, r.root);
}
