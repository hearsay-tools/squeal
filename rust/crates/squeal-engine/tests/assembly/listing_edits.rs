//! 032-959. An edit during a long listing asked the runner which tests it
//! reaches. A runner reads the whole repository for that answer, in one call,
//! and the next edit waited behind it. The walks of a listing that is done say
//! it without a question.
use super::edit_first::{edit, passed, test};
use super::first_part::{Log, names, set, stopped};
use super::*;
use squeal_store::repos::TestFileRef;
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

#[path = "listing_edits/kept.rs"]
mod kept;
#[path = "listing_edits/told.rs"]
mod told;

/// Notes every question. Holds back the walk of the file that `../hold` names.
/// `../busy` is a runner that reads for what an edit reaches and can do nothing
/// beside it. What it is told of an edit has no answer while `../mute` is there,
/// and with `../relist` the answer is that all has to be listed again.
const HOST: &str = r#"
import {appendFileSync,existsSync,readFileSync} from 'node:fs';
const parse = JSON.parse;
const told = new Set();
JSON.parse = (...a) => {
    const v = parse(...a);
    if (v?.m && 'id' in v) {
        appendFileSync('../questions', v.m + ' ' + JSON.stringify(v.a?.[0]) + '\n');
        if (v.m === 'invalidate') told.add(v.id);
        if (v.m === 'affected') {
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
    if (told.has(reply.id)) {
        if (existsSync('../mute')) return true;
        if (!existsSync('../relist')) return write(chunk, ...rest);
        reply.r.relist = true;
        return write(prefix + JSON.stringify(reply) + '\n', ...rest);
    }
    const path = reply.r?.testFile?.path;
    const held = () => path && path === readFileSync('../hold', 'utf8');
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
    open_with(name, over, |_| ())
}

/// `more` adds to the repository before the daemon that left the store.
fn open_with(name: &str, over: usize, more: impl Fn(&Scratch)) -> Open {
    let (t, mut seed) = stopped(&format!("{name}{over}"), 0);
    more(&t);
    passed(&t, &mut seed);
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
    /// Every test has a result at its key, but for the one that had none and
    /// that no edit reached.
    fn settled(&self) {
        let mut files = self.e.status().files;
        files.retain(|f| !f.current);
        let old: Vec<_> = files.into_iter().map(|f| f.file.path).collect();
        assert_eq!(old, [test(13)]);
    }
    /// How often the runner was asked for the walk of this test.
    fn walks(&self, n: usize) -> usize {
        let name = format!("\"{}\"", test(n));
        let questions = read(&self.t, "questions");
        let asked = questions.lines().filter(|l| l.starts_with("closure "));
        asked.filter(|l| l.contains(&name)).count()
    }
    /// A new start on the same files has the same keys and runs the same tests.
    fn ends_as_a_new_start(self, what: &str) {
        let found = |e: &WorktreeEngine| -> Vec<_> {
            let files = e.status().files.into_iter();
            files.map(|f| (f.file.path, f.key, f.current)).collect()
        };
        let during = found(&self.e);
        self.e.shutdown().unwrap();
        let mut cold = WorktreeEngine::start(reg(&self.t, 99), self.seed.clone(), 0).unwrap();
        let mut log = Log::default();
        log.rest(&mut cold);
        assert_eq!(during, found(&cold), "{what}");
        assert_eq!(self.log.ran(), log.ran(), "{what}");
        cold.shutdown().unwrap();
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
fn no_runner_is_asked_what_the_edits_during_a_listing_reach() {
    for over in [3, 99] {
        let mut o = open("once", over);
        for n in 5..8 {
            o.edit(&format!("t{n:02}.mjs"));
        }
        o.go_on();
        o.log.rest(&mut o.e);
        let questions = read(&o.t, "questions");
        assert!(!questions.contains("affected"), "{over}: {questions}");
        // Of the others none is walked again.
        let walks = [9, 5, 4].map(|n| o.walks(n));
        assert!(walks[0] > 1 && walks[1] > 1 && walks[2] == 1, "{questions}");
        assert_eq!(o.log.ran(), names(&set([5, 6, 7])), "{over}");
        o.settled();
        o.e.shutdown().unwrap();
    }
}

/// Neither what the edit reaches nor what is not walked counts before the
/// listing is done, and nobody looks for results of theirs.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn no_test_counts_before_the_listing_is_done() {
    for over in [3, 99] {
        let mut o = open("before", over);
        let looked = Arc::new(Mutex::new(BTreeSet::new()));
        let seen = looked.clone();
        o.e.dormant_results(move |files: &[(TestFileRef, String)]| {
            let files = files.iter().map(|(f, _)| f.path.clone());
            seen.lock().unwrap().extend(files);
            Ok(Default::default())
        });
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
        o.log.until(&mut o.e, |log, e| {
            let done = e.status().ready;
            if !done {
                check(log, e);
            }
            done
        });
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
            o.ends_as_a_new_start(&format!("{name} {over}"));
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

/// 032-1000. The listing knew what the first edit reaches, and the second one
/// ended that listing just before it counted. The short listing after it asks
/// what the second edit reaches. The first one's direct test then was one of the
/// many that read the source somehow, and ran after all of them.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_keeps_its_direct_test_when_another_ends_the_listing() {
    let more = |t: &Scratch| {
        t.write("shared.mjs", "export default 1;");
        t.write("other.mjs", "export default 1;");
        let reads = |n: usize, source: &str| {
            let own = format!("import './t{n:02}.mjs';import './{source}.mjs';");
            format!("import test from 'node:test';{own}test('x',()=>{{}});")
        };
        t.write(&test(12), &reads(12, "shared"));
        t.write(&test(1), &reads(1, "other"));
        for n in 3..9 {
            let source = "import './shared.mjs';export default 1;";
            t.write(&format!("t{n:02}.mjs"), source);
        }
    };
    // Steps after the last walk: one of them is between the end of the listing
    // and its keys.
    for steps in 0..5 {
        let mut o = open_with(&format!("ended{steps}"), 99, more);
        o.edit("shared.mjs");
        o.go_on();
        o.log.until(&mut o.e, |_, e| e.discovered_closures() == 14);
        for _ in 0..steps {
            o.log.step(&mut o.e);
        }
        o.edit("other.mjs");
        o.log.rest(&mut o.e);
        let first: BTreeSet<_> = o.log.runs.iter().flatten().take(2).cloned().collect();
        assert_eq!(first, set([1, 12]), "{steps}: {:?}", o.log.runs);
        o.e.shutdown().unwrap();
    }
}
