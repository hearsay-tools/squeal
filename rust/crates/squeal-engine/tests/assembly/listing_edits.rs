//! 032-959. An edit during a long listing asked the runner at once which tests
//! it reaches. A runner that has not read every file yet reads all of them for
//! that answer, in one call, and the next edit waited behind it. The walks say
//! what the edit takes back, and the question comes when the listing is done.
use super::edit_first::{edit, test};
use super::first_part::{Log, names, set, stopped};
use super::*;
use squeal_store::repos::TestFileRef;
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

/// Notes every question. Holds back the walk of the file that `../hold` names,
/// and what an edit reaches while `../late` is there. `../busy` is a runner
/// that reads for that answer and can do nothing beside it.
const HOST: &str = r#"
import {appendFileSync,existsSync,readFileSync} from 'node:fs';
const parse = JSON.parse;
const reaches = new Set();
JSON.parse = (...a) => {
    const v = parse(...a);
    if (v?.m && 'id' in v) {
        appendFileSync('../questions', v.m + ' ' + JSON.stringify(v.a?.[0]) + '\n');
        if (v.m === 'affected') {
            reaches.add(v.id);
            const cell = new Int32Array(new SharedArrayBuffer(4));
            while (existsSync('../busy')) Atomics.wait(cell, 0, 0, 5);
        }
    }
    return v;
};
const write = process.stdout.write.bind(process.stdout);
process.stdout.write = (chunk, ...rest) => {
    const line = String(chunk);
    if (!line.startsWith(prefix)) return write(chunk, ...rest);
    const reply = parse(line.slice(prefix.length));
    const path = reply.r?.testFile?.path;
    const held = () => path
        ? path === readFileSync('../hold', 'utf8')
        : reaches.has(reply.id) && existsSync('../late');
    if (!held()) {
        if (path) appendFileSync('../answers', path + '\n');
        return write(chunk, ...rest);
    }
    const timer = setInterval(() => {
        if (held()) return;
        clearInterval(timer);
        write(chunk);
    }, 5);
    return true;
};
await import(bundle);
"#;

/// A listing that waits for the walk of the tenth test and has read the others.
struct Open {
    t: Scratch,
    /// The store as it was before the start: each test passed at its key.
    seed: Seed,
    e: WorktreeEngine,
    log: Log,
}

fn reg(t: &Scratch, over: usize) -> Registration {
    let mut reg = t.reg();
    reg.incarnation = "restart".into();
    reg.whole_listing = over;
    reg
}

fn read(t: &Scratch, name: &str) -> String {
    fs::read_to_string(t.0.join(name)).unwrap_or_default()
}

/// With `over` 3 the edits get a first part, with 99 they do not.
fn open(name: &str, over: usize) -> Open {
    let (t, mut seed) = stopped(&format!("{name}{over}"), 0);
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    until(|| {
        pump(&mut e, 0);
        e.status().ready
    });
    let keys = e.status().files;
    e.shutdown().unwrap();
    seed.known.retain_mut(|(file, known)| {
        let own = keys.iter().find(|f| f.file == *file);
        known.key = own.map(|f| f.key.clone());
        known.states[0].outcome = Outcome::Pass;
        own.is_some()
    });
    let mut reg = reg(&t, over);
    let bundle = squeal_json::Value::from(reg.cli.to_str().unwrap());
    let prefix = squeal_json::Value::from(squeal_wire::MARKER);
    reg.cli = t.0.join("wrap.mjs");
    let text = format!("const bundle={bundle}, prefix={prefix};\n{HOST}");
    fs::write(&reg.cli, text).unwrap();
    fs::write(t.0.join("hold"), test(9)).unwrap();
    let mut e = WorktreeEngine::start(reg, seed.clone(), 0).unwrap();
    let mut log = Log::default();
    log.until(&mut e, |_, _| read(&t, "answers").lines().count() == 13);
    let read = Instant::now() + Duration::from_millis(200);
    log.until(&mut e, |_, _| Instant::now() >= read);
    assert!(log.lists.is_empty());
    Open { t, seed, e, log }
}

impl Open {
    fn go_on(&self) {
        fs::write(self.t.0.join("hold"), "").unwrap();
    }
    /// The paths of each question about the reach of edits.
    fn reaches(&self) -> Vec<String> {
        let questions = read(&self.t, "questions");
        let asked = questions
            .lines()
            .filter_map(|l| l.strip_prefix("affected "));
        asked.map(str::to_owned).collect()
    }
    /// Every test has a result at its key, but for the one that had none and
    /// that no edit reached.
    fn settled(&self) {
        let mut files = self.e.status().files;
        files.retain(|f| !f.current);
        let old: Vec<_> = files.into_iter().map(|f| f.file.path).collect();
        assert_eq!(old, [test(13)]);
    }
    /// Until the engine has seen the edit.
    fn edit(&mut self, name: &str) {
        let before = self.e.status().revision;
        edit(&self.t, &mut self.e, name);
        self.log
            .until(&mut self.e, |_, e| e.status().revision > before);
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn the_reach_of_all_edits_during_a_listing_is_asked_once_at_its_end() {
    for over in [3, 99] {
        let mut o = open("once", over);
        for n in 5..8 {
            o.edit(&format!("t{n:02}.mjs"));
        }
        assert_eq!(o.reaches(), Vec::<String>::new(), "{over}");
        o.go_on();
        o.log.rest(&mut o.e);
        let reaches = o.reaches();
        // The first of them went before this start.
        let all = r#"["a.test.mjs","t05.mjs","t06.mjs","t07.mjs"]"#;
        assert_eq!(reaches, [all], "{over}");
        let questions = read(&o.t, "questions");
        let (before, _) = questions.split_once("affected ").unwrap();
        // Of the others none is walked again.
        let walks = |n: usize| before.matches(&format!("\"{}\"", test(n))).count();
        assert!(walks(9) > 1 && walks(5) > 1 && walks(4) == 1, "{questions}");
        assert_eq!(o.log.ran(), names(&set([5, 6, 7])), "{over}");
        o.settled();
        o.e.shutdown().unwrap();
    }
}

/// Neither what the edit reaches nor what is not walked counts until then,
/// and nobody looks for results of theirs.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn no_test_counts_before_the_question_at_the_end_is_answered() {
    for over in [3, 99] {
        let mut o = open("before", over);
        let looked = Arc::new(Mutex::new(BTreeSet::new()));
        let seen = looked.clone();
        o.e.dormant_results(move |files: &[(TestFileRef, String)]| {
            let files = files.iter().map(|(f, _)| f.path.clone());
            seen.lock().unwrap().extend(files);
            Ok(Default::default())
        });
        fs::write(o.t.0.join("late"), "").unwrap();
        o.edit("t05.mjs");
        // A first part names the edit's own test, and its run is a result.
        let own = if over == 3 { set([5]) } else { set([]) };
        let check = |log: &Log, e: &WorktreeEngine| {
            let s = e.status();
            assert!(!s.ready && log.lists.iter().all(|l| l.0), "{:?}", log.lists);
            let mut current = s.files.iter().filter(|f| f.current);
            assert!(current.all(|f| own.contains(&f.file.path)), "{over}: {s:?}");
            assert!(looked.lock().unwrap().is_subset(&own), "{over}");
        };
        let end = Instant::now() + Duration::from_millis(300);
        o.log.until(&mut o.e, |log, e| {
            check(log, e);
            Instant::now() >= end && log.ran() == names(&own)
        });
        o.go_on();
        let t = &o.t;
        o.log.until(&mut o.e, |log, e| {
            check(log, e);
            read(t, "questions").contains("affected ")
        });
        let end = Instant::now() + Duration::from_millis(300);
        o.log.until(&mut o.e, |log, e| {
            check(log, e);
            Instant::now() >= end
        });
        fs::remove_file(o.t.0.join("late")).unwrap();
        o.log.rest(&mut o.e);
        assert_eq!(o.log.ran(), names(&set([5])), "{over}");
        o.settled();
        o.e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_during_a_listing_selects_what_a_new_start_selects() {
    let imports = |own: &str| format!("import '{own}';export default 2;");
    let reader = |own: &str, more: &str| {
        format!("import test from 'node:test';import '{own}';import '{more}';test('x',()=>{{}});")
    };
    type Change = Box<dyn Fn(&Scratch)>;
    let of = |name: &'static str, change: Change| (name, change);
    let write = |path: String, text: String| -> Change { Box::new(move |t| t.write(&path, &text)) };
    let remove = |path: String| -> Change {
        Box::new(move |t| fs::remove_file(t.0.join("repo").join(&path)).unwrap())
    };
    // Each change comes with an edit of a source right after it.
    let cases = [
        of(
            "source-import",
            write("t04.mjs".into(), imports("./t05.mjs")),
        ),
        of(
            "test-import",
            write(test(6), reader("./t06.mjs", "./t05.mjs")),
        ),
        of("new-source", {
            Box::new(|t| {
                t.write("late.mjs", "export default 1;");
                t.write("t04.mjs", "import './late.mjs';export default 2;");
            })
        }),
        of(
            "new-test",
            write("new.test.mjs".into(), reader("./t05.mjs", "./t07.mjs")),
        ),
        of("deleted-source", remove("t07.mjs".into())),
        of("deleted-test", remove(test(8))),
        of(
            "unread-import",
            write(test(9), reader("./t09.mjs", "./t05.mjs")),
        ),
    ];
    for (name, change) in &cases {
        for over in [3, 99] {
            let mut o = open(name, over);
            change(&o.t);
            o.e.reconcile();
            o.edit("t05.mjs");
            o.go_on();
            o.log.rest(&mut o.e);
            let found = |e: &WorktreeEngine| -> Vec<_> {
                let files = e.status().files.into_iter();
                files.map(|f| (f.file.path, f.key, f.current)).collect()
            };
            let during = found(&o.e);
            o.e.shutdown().unwrap();
            let mut cold = WorktreeEngine::start(reg(&o.t, 99), o.seed.clone(), 0).unwrap();
            let mut log = Log::default();
            log.rest(&mut cold);
            assert_eq!(during, found(&cold), "{name} {over}");
            assert_eq!(o.log.ran(), log.ran(), "{name} {over}");
            cold.shutdown().unwrap();
        }
    }
}

/// The runner has no time for a second edit while it reads the repository.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn the_second_edit_of_a_file_runs_before_the_listing_ends_too() {
    let mut o = open("second", 3);
    fs::write(o.t.0.join("busy"), "").unwrap();
    for n in 1..=3 {
        o.edit("t05.mjs");
        o.log.until(&mut o.e, |log, _| log.runs.len() == n);
        // The rest goes on meanwhile.
        let some = Instant::now() + Duration::from_millis(200);
        o.log.until(&mut o.e, |_, _| Instant::now() >= some);
    }
    assert_eq!(o.log.runs, [[test(5)], [test(5)], [test(5)]]);
    assert!(o.log.lists.iter().all(|l| l.0), "{:?}", o.log.lists);
    fs::remove_file(o.t.0.join("busy")).unwrap();
    o.go_on();
    o.log.rest(&mut o.e);
    assert_eq!(o.log.ran(), names(&set([5])));
    o.e.shutdown().unwrap();
}
