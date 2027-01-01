//! 032-1360. Another process writes what the configuration reads, as it is
//! loaded. Who wrote a file says nothing: a load is true while the files that it
//! read say what it read. Then nothing starts again.
use super::*;

const HEAD: &str = "import fs from 'node:fs';import {execFileSync,spawn} from 'node:child_process';fs.appendFileSync('../loads',process.pid+' ');const node=(...a)=>execFileSync(process.execPath,['-e',...a]);";
const TIMED: &str = "require('fs').writeFileSync('data/made.json',String(process.hrtime.bigint()))";
const SAME: &str = "require('fs').writeFileSync('data/made.json','x')";
const READ: &str = "const made=fs.readFileSync('data/made.json','utf8');";

fn config(code: &str) -> String {
    format!("{HEAD}{code}export default {{test:{{include:['*.spec.mjs']}}}};")
}
fn fixture(name: &str, config: &str) -> Scratch {
    let t = project(name, "vitest", ("", config, "process.env.WORD_1360"));
    fs::create_dir_all(t.0.join("repo/data")).unwrap();
    t
}
fn loads(t: &Scratch) -> usize {
    let text = fs::read_to_string(t.0.join("loads")).unwrap_or_default();
    text.split_whitespace().count()
}
/// A result within the time, and then rest: so many loads at most.
fn settles(name: &str, t: &Scratch, most: usize) {
    let before = loads(t);
    let mut live = Live::start(t);
    live.ends(&Outcome::Pass);
    let (start, mut runs) = (Instant::now(), 0);
    while start.elapsed() < Duration::from_secs(4) {
        runs += usize::from(live.step().is_some());
        std::thread::sleep(Duration::from_millis(4));
    }
    let made = loads(t) - before;
    eprintln!("{name}: {made} loads, {runs} runs after the first result");
    live.ends(&Outcome::Pass);
    assert!(made <= most, "{name}: {made} loads");
    assert_eq!((live.rest(), loads(t) - before), (0, made), "{name}");
    live.0.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_generator_in_another_process() {
    for (name, code) in [
        ("child, time", format!("node(\"{TIMED}\");{READ}")),
        ("child, same", format!("node(\"{SAME}\");{READ}")),
        (
            "grandchild",
            format!(
                "node(\"require('child_process').execFileSync(process.execPath,['-e',process.argv[1]])\",\"{TIMED}\");{READ}"
            ),
        ),
        (
            "rename",
            format!(
                "node(\"const f=require('fs');f.writeFileSync('data/tmp',String(process.hrtime.bigint()));f.renameSync('data/tmp','data/made.json')\");{READ}"
            ),
        ),
        (
            "gone before",
            format!(
                "node(\"require('fs').rmSync('data/made.json',{{force:true}});{TIMED}\");{READ}"
            ),
        ),
        (
            "only if it is not there",
            format!("if(!fs.existsSync('data/made.json'))node(\"{TIMED}\");{READ}"),
        ),
        (
            "same bytes after the read",
            format!("try{{fs.readFileSync('data/made.json')}}catch{{}}node(\"{SAME}\");"),
        ),
        (
            "a listed folder",
            format!("node(\"{TIMED}\");fs.readdirSync('data');{READ}"),
        ),
    ] {
        let t = fixture("made", &config(&code));
        // It comes, and then it is as it was: another look each.
        settles(name, &t, 4);
        settles(&format!("{name}, listed before"), &t, 2);
    }
}

/// Each project makes the file for itself, so the first one read other bytes
/// than there are at the end, in every load.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn two_projects_make_the_same_file() {
    for (name, code) in [("time", TIMED), ("same", SAME)] {
        let t = fixture(
            "made-projects",
            "export default {test:{projects:['packages/*']}};",
        );
        fs::remove_file(t.0.join("repo/a.spec.mjs")).unwrap();
        for project in ["one", "two"] {
            let dir = format!("packages/{project}");
            fs::create_dir_all(t.0.join("repo").join(&dir)).unwrap();
            let config = config(&format!("node(\"{code}\");{READ}"));
            let config = config.replace("include:", &format!("name:'{project}',include:"));
            t.write(&format!("{dir}/vitest.config.mjs"), &config);
            t.write(&format!("{dir}/a.spec.mjs"), &spec("process.env.WORD_1360"));
        }
        settles(name, &t, 2 * 4);
        settles(&format!("{name}, listed before"), &t, 2 * 4);
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_global_setup_with_a_generator() {
    for (name, code) in [("time", TIMED), ("same", SAME)] {
        let t = fixture(
            "made-setup",
            "export default {test:{include:['*.spec.mjs'],globalSetup:'./setup.mjs'}};",
        );
        let setup = format!("{HEAD}export default()=>{{node(\"{code}\");{READ}}};");
        t.write("setup.mjs", &setup.replace("'../loads'", "'../setups'"));
        t.write(
            "vitest.config.mjs",
            &format!(
                "{}export default {{test:{{include:['*.spec.mjs'],globalSetup:'./setup.mjs'}}}};",
                HEAD
            ),
        );
        settles(name, &t, 3);
        settles(&format!("{name}, listed before"), &t, 2);
        // And the configuration makes what the setup reads.
        t.write("vitest.config.mjs", &format!("{HEAD}node(\"{code}\");export default {{test:{{include:['*.spec.mjs'],globalSetup:'./setup.mjs'}}}};"));
        t.write(
            "setup.mjs",
            &format!("import fs from 'node:fs';export default()=>{{{READ}}};"),
        );
        settles(&format!("{name}, of the configuration"), &t, 4);
    }
}

/// It never says what the configuration read. No result can hold, and the status
/// names the file; the loads get rarer.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_generator_that_writes_after_the_read() {
    let first = "try{fs.readFileSync('data/made.json')}catch{}";
    for (name, code) in [
        ("at once", format!("{first}node(\"{TIMED}\");")),
        (
            "later",
            format!(
                "{first}spawn(process.execPath,['-e',\"setTimeout(()=>{{{TIMED}}},400)\"],{{detached:true,stdio:'ignore'}}).unref();"
            ),
        ),
    ] {
        let t = fixture("made-after", &config(&code));
        let mut live = Live::start(&t);
        let start = Instant::now();
        let mut at = vec![];
        while start.elapsed() < Duration::from_secs(25) {
            live.step();
            if loads(&t) > at.len() {
                at.push(start.elapsed().as_millis());
            }
            std::thread::sleep(Duration::from_millis(4));
        }
        let file = live.0.status().files.remove(0);
        eprintln!("{name}: loads at {at:?}; {} {:?}", file.current, file.known);
        // What moves after the load can be an edit too, so it has more at once.
        let most = if name == "at once" { 8 } else { 13 };
        assert!(at.len() <= most, "{name}: {at:?}");
        if name == "at once" {
            assert!(!file.current);
            assert!(format!("{:?}", file.known).contains("data/made.json"));
        }
        live.0.shutdown().unwrap();
    }
}

/// Somebody saves it while the configuration is being loaded, after it was read,
/// and right after the load. Neither may be lost.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_beside_the_load() {
    let wait = |ms: u32| format!("await new Promise(r=>setTimeout(r,{ms}));");
    for (name, before, after) in [
        ("during", 0, 700),
        ("right after", 0, 0),
        ("with a variable that stays", 0, 700),
    ] {
        let set = match name {
            "with a variable that stays" => "process.env.WORD_1360??=word;",
            _ => "process.env.WORD_1360=word;",
        };
        let code = format!(
            "{}const word=fs.readFileSync('data/word.txt','utf8').trim();{set}fs.appendFileSync('../read','x');{}",
            wait(before),
            wait(after)
        );
        let t = fixture("made-edit", &config(&code));
        t.write("data/word.txt", "none");
        let mut live = Live::start(&t);
        until_in(30, || {
            live.step();
            t.0.join("read").exists()
        });
        t.write("data/word.txt", "bad");
        live.ends(&Outcome::Fail);
        // And in a used worktree.
        t.write("data/word.txt", "none");
        live.ends(&Outcome::Pass);
        fs::remove_file(t.0.join("read")).unwrap();
        t.write("data/word.txt", "none ");
        until_in(30, || {
            live.step();
            t.0.join("read").exists()
        });
        t.write("data/word.txt", "bad");
        live.ends(&Outcome::Fail);
        assert_eq!(live.rest(), 0, "{name}");
        live.0.shutdown().unwrap();
    }
}

/// Somebody works at it: each edit has its result, and none waits for a pause.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn edits_one_after_another() {
    let code = "const word=fs.readFileSync('data/word.txt','utf8');process.env.WORD_1360=word;";
    let t = fixture("made-edits", &config(code));
    t.write("data/word.txt", "none");
    let mut live = Live::start(&t);
    live.ends(&Outcome::Pass);
    for n in 0..7 {
        let (word, wanted) = match n % 2 {
            0 => ("bad", Outcome::Fail),
            _ => ("none", Outcome::Pass),
        };
        let (before, start) = (loads(&t), Instant::now());
        t.write("data/word.txt", word);
        live.ends(&wanted);
        let (took, made) = (start.elapsed(), loads(&t) - before);
        eprintln!("edit {n}: {took:?}, {made} loads");
        assert_eq!(made, 1, "edit {n}");
        // The first pause would be 2 s, beside about one for the start.
        assert!(took < Duration::from_secs(10), "edit {n}: {took:?}");
    }
    live.0.shutdown().unwrap();
}
