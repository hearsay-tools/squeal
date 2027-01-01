//! 032-1360. What a configuration or a global setup reads goes the way of an
//! env file: a change is a new key and a new process.
use super::*;

const HEAD: &str = "import fs from 'node:fs';";
/// The test passes while the word is `none`.
const VALUE: &str = "process.env.WORD_1360";
const FILE: &str = "const word=fs.readFileSync('data/word.txt','utf8');";

fn config(code: &str) -> String {
    format!(
        "{HEAD}{code}export default {{test:{{include:['*.spec.mjs'],env:{{WORD_1360:word}}}}}};"
    )
}
fn fixture(name: &str, config: &str) -> Scratch {
    with(name, "vitest", config)
}
fn with(name: &str, version: &str, config: &str) -> Scratch {
    let t = project(name, version, ("", config, VALUE));
    fs::create_dir_all(t.0.join("repo/data")).unwrap();
    t.write("data/word.txt", "none");
    t
}
fn key(live: &Live, file: &str) -> String {
    let files = live.0.status().files;
    let row = files.into_iter().find(|f| f.file.path == file).unwrap();
    row.key.clone()
}

/// Edited and put back, once with a declaration of the file as an input.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_file_that_the_configuration_reads() {
    for (version, declared) in [("vitest", false), ("vitest", true), ("vitest-4.1", false)] {
        let t = with("config-file", version, &config(FILE));
        if declared {
            t.write("squeal.config.json", r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"inputs":{"*.spec.mjs":["data/word.txt"]}}"#);
        }
        let mut live = Live::start(&t);
        live.ends(&Outcome::Pass);
        let first = key(&live, "a.spec.mjs");
        for (n, (word, wanted)) in [("bad", Outcome::Fail), ("none", Outcome::Pass)]
            .iter()
            .enumerate()
        {
            t.write("data/word.txt", word);
            live.ends(wanted);
            assert_eq!(live.2.len(), n + 2, "{word} {:?}", live.2);
        }
        assert_eq!(key(&live, "a.spec.mjs"), first);
        assert_eq!(live.rest(), 0);
        live.0.shutdown().unwrap();
    }
}

/// Not there, then there, then gone: a look, and a folder's names.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_look_and_a_listing() {
    for code in [
        "const word=fs.existsSync('data/more.txt')?'bad':'none';",
        "const word=fs.readdirSync('data').length>1?'bad':'none';",
    ] {
        let t = fixture("config-look", &config(code));
        let mut live = Live::start(&t);
        live.ends(&Outcome::Pass);
        let first = key(&live, "a.spec.mjs");
        t.write("data/more.txt", "x");
        live.ends(&Outcome::Fail);
        let there = key(&live, "a.spec.mjs");
        // What it says is no input.
        t.write("data/more.txt", "y");
        assert_eq!(live.rest(), 0, "{code}");
        assert_eq!(key(&live, "a.spec.mjs"), there);
        fs::remove_file(t.0.join("repo/data/more.txt")).unwrap();
        live.ends(&Outcome::Pass);
        assert_eq!(key(&live, "a.spec.mjs"), first);
        live.0.shutdown().unwrap();
    }
}

/// Nothing watches it. Squeal looks when it lists next.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_file_outside_the_project() {
    let code = "const word=fs.readFileSync('../word.txt','utf8');";
    let t = fixture("config-outside", &config(code));
    let outside = t.0.join("word.txt");
    fs::write(&outside, "none").unwrap();
    let mut live = Live::start(&t);
    live.ends(&Outcome::Pass);
    let first = key(&live, "a.spec.mjs");
    for (word, wanted) in [("bad", Outcome::Fail), ("none", Outcome::Pass)] {
        fs::write(&outside, word).unwrap();
        t.write("other.txt", word);
        t.write("a.spec.mjs", &format!("{}//{word}", spec(VALUE)));
        live.ends(&wanted);
    }
    t.write("a.spec.mjs", &spec(VALUE));
    until_in(30, || {
        live.step();
        key(&live, "a.spec.mjs") == first
    });
    live.ends(&Outcome::Pass);
    live.0.shutdown().unwrap();
}

/// A configuration that writes a file, each time with other bytes, and reads it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_file_that_the_configuration_writes_starts_nothing() {
    let code = "fs.writeFileSync('data/made.json',String(Date.now()));fs.readFileSync('data/made.json');fs.readdirSync('data');const word='none';";
    let t = fixture("config-writes", &config(code));
    let mut live = Live::start(&t);
    live.ends(&Outcome::Pass);
    let first = key(&live, "a.spec.mjs");
    // The file that came during the first listing started one more.
    let started = live.2.len();
    assert!(started <= 2);
    assert_eq!((live.rest(), live.2.len()), (0, started));
    t.write("a.spec.mjs", &format!("{}//", spec(VALUE)));
    until_in(30, || {
        live.step();
        key(&live, "a.spec.mjs") != first
    });
    live.ends(&Outcome::Pass);
    assert_eq!((live.rest(), live.2.len()), (0, started));
    live.0.shutdown().unwrap();
    // Another process finds the same key.
    t.write("a.spec.mjs", &spec(VALUE));
    let mut live = Live::start(&t);
    live.ends(&Outcome::Pass);
    assert_eq!(key(&live, "a.spec.mjs"), first);
    live.0.shutdown().unwrap();
}

/// A test that writes what its configuration read, or a new name into a folder
/// that it listed: with no end to it, but no endless runs either.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_test_that_writes_it_rests() {
    for (name, code, body) in [
        ("same", FILE, "fs.writeFileSync('data/word.txt','none')"),
        (
            "names",
            "fs.readdirSync('data');const word='none';",
            "fs.writeFileSync('data/'+Date.now(),'')",
        ),
        (
            "back",
            "fs.readdirSync('data');const word='none';",
            "fs.writeFileSync('data/now','');fs.rmSync('data/now')",
        ),
        (
            "other",
            "const word=fs.readFileSync('data/word.txt','utf8')&&'none';",
            "fs.writeFileSync('data/word.txt',String(Date.now()))",
        ),
    ] {
        let t = fixture("config-test-writes", &config(code));
        t.write(
            "a.spec.mjs",
            &format!("import fs from 'node:fs';import {{it}} from 'vitest';it('w',()=>{{{body}}})"),
        );
        let mut live = Live::start(&t);
        let start = Instant::now();
        let mut runs = 0;
        while start.elapsed() < Duration::from_secs(15) {
            runs += usize::from(live.step().is_some());
            std::thread::sleep(Duration::from_millis(4));
        }
        live.1 -= Duration::from_secs(120);
        let after = live.rest();
        eprintln!(
            "{name}: {runs} runs, then {after}, {} processes",
            live.2.len()
        );
        let file = live.0.status().files.remove(0);
        eprintln!("{name}: current {} {:?}", file.current, file.known);
        // The writer of other bytes or names has no result, and one more try
        // after the pause.
        assert_eq!(file.current, name == "same" || name == "back");
        assert!(runs <= 4 && after <= 1, "{name}: {runs} then {after}");
        live.0.shutdown().unwrap();
    }
}

/// The test reads the file itself too: one change, one run.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn the_test_reads_it_too() {
    let t = fixture("config-both", &config(FILE));
    t.write("a.spec.mjs", &format!("import fs from 'node:fs';import {{expect,it}} from 'vitest';it('v',()=>{{fs.readFileSync('data/word.txt');expect({VALUE}).toBe('none')}});"));
    let mut live = Live::start(&t);
    live.ends(&Outcome::Pass);
    live.rest();
    t.write("data/word.txt", "bad");
    let (start, mut runs) = (Instant::now(), 0);
    while start.elapsed() < Duration::from_secs(5) {
        runs += usize::from(live.step().is_some());
        std::thread::sleep(Duration::from_millis(4));
    }
    live.ends(&Outcome::Fail);
    assert_eq!((runs, live.2.len()), (1, 2));
    live.0.shutdown().unwrap();
}

/// The other project of the workspace keeps its key and its result.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_project_whose_configuration_does_not_read_it() {
    let t = fixture(
        "config-projects",
        "export default {test:{projects:['packages/*']}};",
    );
    fs::remove_file(t.0.join("repo/a.spec.mjs")).unwrap();
    for (name, code) in [("one", FILE), ("two", "const word='none';")] {
        let dir = format!("packages/{name}");
        fs::create_dir_all(t.0.join("repo").join(&dir)).unwrap();
        let config = config(code).replace("include:", &format!("name:'{name}',include:"));
        t.write(&format!("{dir}/vitest.config.mjs"), &config);
        t.write(&format!("{dir}/a.spec.mjs"), &spec(VALUE));
    }
    let mut live = Live::start(&t);
    live.ends(&Outcome::Pass);
    let two = key(&live, "packages/two/a.spec.mjs");
    t.write("data/word.txt", "bad");
    let mut ran = vec![];
    until_in(30, || {
        ran.extend(live.step().into_iter().flat_map(|b| b.files));
        let files = live.0.status().files;
        let one = files.iter().find(|f| f.file.project == "one").unwrap();
        let known = one.known.as_ref().map(|k| k.states[0].outcome);
        one.current && known == Some(Outcome::Fail)
    });
    assert!(ran.iter().all(|f| f.file.project == "one"));
    assert_eq!(key(&live, "packages/two/a.spec.mjs"), two);
    assert!(
        (live.0.status().files.iter()).all(|f| f.current),
        "{:?}",
        live.0.status()
    );
    live.0.shutdown().unwrap();
}

/// A global setup runs once for each process, and only a run says what it read.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_file_that_the_global_setup_reads() {
    for version in ["vitest", "vitest-4.1"] {
        let t = with(
            "setup-file",
            version,
            "export default {test:{include:['*.spec.mjs'],globalSetup:'./setup.mjs'}};",
        );
        t.write("setup.mjs", &format!("{HEAD}export default()=>{{process.env.WORD_1360=fs.readFileSync('data/word.txt','utf8')}};"));
        let mut live = Live::start(&t);
        live.ends(&Outcome::Pass);
        let first = key(&live, "a.spec.mjs");
        for (word, wanted) in [("bad", Outcome::Fail), ("none", Outcome::Pass)] {
            t.write("data/word.txt", word);
            live.ends(&wanted);
        }
        assert_eq!(key(&live, "a.spec.mjs"), first);
        assert_eq!(live.rest(), 0);
        live.0.shutdown().unwrap();
    }
}

/// Outside the project, there and not there.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_file_outside_that_the_global_setup_reads() {
    let config = "export default {test:{include:['*.spec.mjs'],globalSetup:'./setup.mjs'}};";
    let t = fixture("setup-outside", config);
    let at = t.0.join("word.txt");
    let code = "let word='none';try{word=fs.readFileSync('../word.txt','utf8')}catch{}process.env.WORD_1360=word";
    t.write("setup.mjs", &format!("{HEAD}export default()=>{{{code}}};"));
    let mut live = Live::start(&t);
    live.ends(&Outcome::Pass);
    let first = key(&live, "a.spec.mjs");
    for (n, (word, wanted)) in [
        (Some("bad"), Outcome::Fail),
        (Some("none"), Outcome::Pass),
        (None, Outcome::Pass),
    ]
    .iter()
    .enumerate()
    {
        let before = key(&live, "a.spec.mjs");
        match word {
            Some(word) => fs::write(&at, word).unwrap(),
            None => fs::remove_file(&at).unwrap(),
        }
        t.write("a.spec.mjs", &format!("{}//{n}", spec(VALUE)));
        until_in(30, || {
            live.step();
            key(&live, "a.spec.mjs") != before
        });
        live.ends(wanted);
    }
    t.write("a.spec.mjs", &spec(VALUE));
    until_in(30, || {
        live.step();
        key(&live, "a.spec.mjs") == first
    });
    live.ends(&Outcome::Pass);
    live.0.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn two_worktrees_share_a_key_while_they_have_the_same_file() {
    let key = |t: &Scratch, wanted| {
        let mut live = Live::start(t);
        live.ends(wanted);
        let found = key(&live, "a.spec.mjs");
        live.0.shutdown().unwrap();
        found
    };
    let [one, two] = ["config-one", "config-two"].map(|name| fixture(name, &config(FILE)));
    let same = key(&one, &Outcome::Pass);
    assert_eq!(same, key(&two, &Outcome::Pass));
    two.write("data/word.txt", "bad");
    assert_ne!(same, key(&two, &Outcome::Fail));
    assert_eq!(same, key(&one, &Outcome::Pass));
}
