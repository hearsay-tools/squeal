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
/// Somebody else saves each of `texts` right after the next load has read the
/// file. Not from the thread of the engine: a step can wait for a whole load.
fn saves(t: &Scratch, texts: &[&'static str]) -> std::thread::JoinHandle<()> {
    let (read, file) = (t.0.join("read"), t.0.join("repo/data/word.txt"));
    let count = move || fs::read_to_string(&read).unwrap_or_default().len();
    let (texts, before) = (texts.to_vec(), count());
    std::thread::spawn(move || {
        for (n, text) in texts.iter().enumerate() {
            let start = Instant::now();
            while count() <= before + n {
                assert!(start.elapsed() < Duration::from_secs(30), "no load {n}");
                std::thread::sleep(Duration::from_millis(2));
            }
            fs::write(&file, text).unwrap();
        }
    })
}
fn while_it_saves(live: &mut Live, saves: std::thread::JoinHandle<()>) {
    until_in(60, || {
        live.step();
        saves.is_finished()
    });
    saves.join().unwrap();
}
/// Two projects, and the code in the configuration of each.
fn two_projects(name: &str, code: &str) -> Scratch {
    let t = fixture(name, "export default {test:{projects:['packages/*']}};");
    fs::remove_file(t.0.join("repo/a.spec.mjs")).unwrap();
    for project in ["one", "two"] {
        let dir = format!("packages/{project}");
        fs::create_dir_all(t.0.join("repo").join(&dir)).unwrap();
        let config = config(code).replace("include:", &format!("name:'{project}',include:"));
        t.write(&format!("{dir}/vitest.config.mjs"), &config);
        t.write(&format!("{dir}/a.spec.mjs"), &spec("process.env.WORD_1360"));
    }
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
        let t = two_projects("made-projects", &format!("node(\"{code}\");{READ}"));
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

/// No load can be true, so after three of them the file is the product of the
/// configuration and no input, as if it had not been read.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_generator_that_writes_after_the_read() {
    let first = "try{fs.readFileSync('data/made.json')}catch{}";
    let beside = |wait: u32| {
        format!(
            "{first}spawn(process.execPath,['-e',\"setTimeout(()=>{{{TIMED}}},{wait})\"],{{detached:true,stdio:'ignore'}}).unref();"
        )
    };
    // The first process does not wait for one beside it.
    for (name, code, most) in [
        ("at once", format!("{first}node(\"{TIMED}\");"), 4),
        ("0.4 s later", beside(400), 5),
        // The engine hears of the file long before the load ends.
        (
            "at once, and the load goes on",
            format!("{first}node(\"{TIMED}\");await new Promise(r=>setTimeout(r,1500));"),
            4,
        ),
    ] {
        let t = fixture("made-after", &config(&code));
        settles(name, &t, most);
        settles(&format!("{name}, listed before"), &t, most);
    }
}

/// Each of two projects reads it and makes it anew: two loads in each process.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn two_projects_that_write_after_the_read() {
    let first = "try{fs.readFileSync('data/made.json')}catch{}";
    let t = two_projects("made-after-two", &format!("{first}node(\"{TIMED}\");"));
    settles("two projects", &t, 2 * 4);
    settles("two projects, listed before", &t, 2 * 4);
}

/// The configuration starts a process that ends and leaves one of its own, which
/// writes the file when everything else is over. Nobody knows of that one.
fn leaves_a_writer(wait: u32) -> String {
    let late = format!("setTimeout(()=>{{{TIMED}}},{wait})");
    format!(
        "try{{fs.readFileSync('data/made.json')}}catch{{}}node(\"require('child_process').spawn(process.execPath,['-e',process.argv[1]],{{detached:true,stdio:'ignore'}}).unref()\",{late:?});"
    )
}
/// It counts as the configuration's own after six loads in a row, and then there
/// is a result and rest.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_generator_that_nobody_knows_of() {
    for (name, code) in [
        ("0.4 s later", leaves_a_writer(400)),
        (
            "in the load",
            leaves_a_writer(300) + "await new Promise(r=>setTimeout(r,1500));",
        ),
    ] {
        let t = fixture("made-unknown", &config(&code));
        settles_late(name, &t);
        settles_late(&format!("{name}, listed before"), &t);
    }
}
fn settles_late(name: &str, t: &Scratch) {
    let (before, start) = (loads(t), Instant::now());
    let mut live = Live::start(t);
    until_in(60, || {
        live.step();
        loads(t) - before >= 6
    });
    live.ends(&Outcome::Pass);
    let (made, took) = (loads(t) - before, start.elapsed());
    eprintln!("{name}: {made} loads in {took:?}");
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(12) {
        live.step();
        std::thread::sleep(Duration::from_millis(4));
    }
    live.ends(&Outcome::Pass);
    assert_eq!((live.rest(), loads(t) - before), (0, 6), "{name}");
    live.0.shutdown().unwrap();
}

/// Beside such a process somebody edits the file. Each edit that comes later
/// than a second after a load is an edit, also after the file counted as made.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_of_a_file_that_counted_as_made() {
    // It writes only what it wrote before, so that an edit stays.
    let late = "const f=require('fs');setTimeout(()=>{if(f.readFileSync('data/word.txt','utf8')[0]==='t')f.writeFileSync('data/word.txt','t'+process.hrtime.bigint())},400)";
    let code = format!(
        "const word=fs.readFileSync('data/word.txt','utf8');process.env.WORD_1360=word[0]==='t'?'none':word;node(\"require('child_process').spawn(process.execPath,['-e',process.argv[1]],{{detached:true,stdio:'ignore'}}).unref()\",{late:?});"
    );
    let t = fixture("made-then-edit", &config(&code));
    t.write("data/word.txt", "t");
    let mut live = Live::start(&t);
    until_in(60, || {
        live.step();
        loads(&t) >= 6
    });
    live.ends(&Outcome::Pass);
    for (word, wanted) in [
        ("bad", Outcome::Fail),
        ("none", Outcome::Pass),
        ("bad", Outcome::Fail),
    ] {
        t.write("data/word.txt", word);
        live.ends(&wanted);
    }
    live.0.shutdown().unwrap();
}

/// A script saves the file each time that it has its result, at once, many times.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn many_quick_edits_stay_edits() {
    let code = "const word=fs.readFileSync('data/word.txt','utf8');process.env.WORD_1360=word.startsWith('none')?'none':word;";
    let t = fixture("made-quick", &config(code));
    t.write("data/word.txt", "none");
    let mut live = Live::start(&t);
    live.ends(&Outcome::Pass);
    for n in 0..11 {
        let (word, wanted) = match n % 2 {
            0 => (format!("bad {n}"), Outcome::Fail),
            _ => (format!("none {n}"), Outcome::Pass),
        };
        let start = Instant::now();
        t.write("data/word.txt", &word);
        live.ends(&wanted);
        eprintln!("edit {n}: {:?}, {} loads", start.elapsed(), loads(&t));
    }
    live.0.shutdown().unwrap();
}

/// An editor saves every 0.7 s while somebody types. The last text counts, also
/// where a load takes longer than that.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_file_saved_while_somebody_types_stays_an_input() {
    for slow in [0, 700] {
        let code = format!(
            "const word=fs.readFileSync('data/word.txt','utf8');process.env.WORD_1360=word.startsWith('none')?'none':word;await new Promise(r=>setTimeout(r,{slow}));"
        );
        let t = fixture("made-typed", &config(&code));
        t.write("data/word.txt", "none");
        let mut live = Live::start(&t);
        live.ends(&Outcome::Pass);
        let file = t.0.join("repo/data/word.txt");
        let typing = std::thread::spawn(move || {
            for n in 0..20 {
                fs::write(&file, format!("none {n} typed")).unwrap();
                std::thread::sleep(Duration::from_millis(700));
            }
            fs::write(&file, "bad at last").unwrap();
        });
        while_it_saves(&mut live, typing);
        let (start, made) = (Instant::now(), loads(&t));
        // The starts got rarer meanwhile, and the next one can be half a minute away.
        until_in(60, || {
            live.step();
            let s = live.0.status();
            let known = s.files.iter().all(|f| f.current);
            known && s.files[0].known.as_ref().unwrap().states[0].outcome == Outcome::Fail
        });
        eprintln!(
            "{slow} ms more: {made} loads, then {} in {:?}",
            loads(&t) - made,
            start.elapsed()
        );
        live.ends(&Outcome::Fail);
        assert_eq!(live.rest(), 0);
        live.0.shutdown().unwrap();
    }
}

/// Somebody saves the file in each of five loads, after it was read, while a
/// process of the configuration runs or not. It stays an input.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn edits_in_each_load() {
    for (name, child) in [("alone", ""), ("beside a process", "node('0');")] {
        let code = format!(
            "const word=fs.readFileSync('data/word.txt','utf8');process.env.WORD_1360=word;{child}fs.appendFileSync('../read','x');await new Promise(r=>setTimeout(r,400));"
        );
        let t = fixture("made-in-load", &config(&code));
        t.write("data/word.txt", "0");
        let saves = saves(&t, &["a", "b", "a", "b", "bad"]);
        let mut live = Live::start(&t);
        while_it_saves(&mut live, saves);
        live.ends(&Outcome::Fail);
        t.write("data/word.txt", "none");
        live.ends(&Outcome::Pass);
        eprintln!("{name}: {} loads", loads(&t));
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
        let first = saves(&t, &["bad"]);
        let mut live = Live::start(&t);
        while_it_saves(&mut live, first);
        live.ends(&Outcome::Fail);
        // And in a used worktree.
        t.write("data/word.txt", "none");
        live.ends(&Outcome::Pass);
        let second = saves(&t, &["bad"]);
        t.write("data/word.txt", "none ");
        while_it_saves(&mut live, second);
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
