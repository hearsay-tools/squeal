//! 032-1076. A test makes a file that the keys of others name, and at the keys
//! that they have then another worktree has passes. What the background run
//! still does would be thrown away, so it ends.
use super::busy::{busy, now};
use super::*;
use crate::walks_again::pass;
use squeal_engine::outcomes::FileOutcome;
use std::sync::{Arc, atomic::AtomicBool, atomic::Ordering::Relaxed};

struct Bed {
    t: Scratch,
    e: WorktreeEngine,
    /// Another worktree has its passes from now on.
    there: Arc<AtomicBool>,
    batches: Vec<ResultBatch>,
}

/// `held` and `slow` wait for the gate in the open run. `maker` ends in it, and
/// moves the keys of both. The other worktree has passes of these `files`.
fn made(name: &str, files: &'static [&str]) -> Bed {
    let t = Scratch::new(name);
    let e = busy(&t, t.reg());
    fs::remove_file(t.0.join("repo/other.test.mjs")).unwrap();
    t.write(".gitignore", "made.txt\n");
    t.write(
        "squeal.config.json",
        r#"{"coverage":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"},
"inputs":{"slow.test.mjs":["made.txt"],"held.test.mjs":["made.txt"]}}"#,
    );
    t.write(
        "vitest.config.mjs",
        "export default {test:{cache:false,include:['*.test.mjs'],maxWorkers:4}};",
    );
    t.write("y.mjs", "export default 1;");
    for name in ["slow", "held"] {
        t.write(
            &format!("{name}.test.mjs"),
            &format!(
                "import {{it}} from 'vitest';import './y.mjs';
import {{appendFileSync,existsSync}} from 'node:fs';
it('x',{{timeout:60000}},async()=>{{appendFileSync('../did-{name}','x');
while(existsSync('../gate')) await new Promise(r=>setTimeout(r,10));}});"
            ),
        );
    }
    t.write(
        "maker.test.mjs",
        "import {it} from 'vitest';import {existsSync,writeFileSync} from 'node:fs';
it('x',{timeout:60000},async()=>{
while(!existsSync('../make')) await new Promise(r=>setTimeout(r,10));
writeFileSync('made.txt','');});",
    );
    let there = Arc::new(AtomicBool::new(false));
    let mut bed = Bed {
        t,
        e,
        there: there.clone(),
        batches: vec![],
    };
    bed.e.dormant_results(move |asked| {
        let has = |f: &str| files.iter().any(|n| f == format!("{n}.test.mjs"));
        let asked = (asked.iter()).filter(|(f, _)| there.load(Relaxed) && has(&f.path));
        Ok(asked.map(|(f, key)| (f.clone(), pass(key))).collect())
    });
    bed.until(|b| b.did("slow") + b.did("held") == 2);
    assert_eq!(bed.e.active_tiers().count(), 1);
    assert_eq!(bed.e.active_tier().unwrap().files.len(), 4);
    bed.there.store(true, Relaxed);
    fs::write(bed.t.0.join("make"), "").unwrap();
    bed
}
impl Bed {
    #[track_caller]
    fn until(&mut self, done: impl Fn(&Self) -> bool) {
        let start = Instant::now();
        while !done(self) {
            self.batches.extend(pump(&mut self.e, now()));
            let status = || (self.batches.len(), self.e.status());
            assert!(self.e.status().problem.is_none(), "{:?}", status());
            assert!(start.elapsed().as_secs() < 25, "{:?}", status());
            std::thread::sleep(Duration::from_millis(3));
        }
    }
    fn did(&self, name: &str) -> usize {
        fs::read_to_string(self.t.0.join(format!("did-{name}"))).map_or(0, |s| s.len())
    }
    fn is_current(&self, name: &str) -> bool {
        let files = self.e.status().files;
        let mut files = files.iter();
        files.any(|f| f.file.path == format!("{name}.test.mjs") && f.current)
    }
    fn all_current(&self) -> bool {
        let c = self.e.control();
        let files = self.e.status().files;
        c.ready && !c.running && files.len() == 4 && files.iter().all(|f| f.current)
    }
    fn of(&self, batch: usize, name: &str) -> &FileOutcome {
        let mut files = self.batches[batch].files.iter();
        let found = files.find(|f| f.file.path == format!("{name}.test.mjs"));
        found.unwrap()
    }
    fn open(&self) {
        fs::remove_file(self.t.0.join("gate")).unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_background_run_ends_when_the_rest_of_it_has_passes() {
    let mut b = made("spent", &["slow", "held"]);
    b.until(Bed::all_current);
    assert_eq!(b.batches.len(), 1);
    assert_eq!(b.batches[0].end, End::Cancelled);
    for name in ["maker", "leaf"] {
        assert_eq!(b.of(0, name).decision, Decision::Accepted, "{name}");
    }
    for name in ["slow", "held"] {
        assert_ne!(b.of(0, name).decision, Decision::Accepted, "{name}");
        assert_eq!(b.did(name), 1, "{name}");
    }
    b.e.shutdown().unwrap();
}

/// Nothing says of `held` that it passes, so the run goes on for it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn one_file_that_is_still_due_keeps_the_run() {
    let mut b = made("spent-due", &["slow"]);
    b.until(|b| b.is_current("slow"));
    let start = Instant::now();
    b.until(|_| start.elapsed() > Duration::from_secs(2));
    assert!(b.batches.is_empty() && b.e.active_tiers().count() == 1);
    b.open();
    b.until(Bed::all_current);
    assert_eq!(b.batches[0].end, End::Completed);
    assert_eq!((b.did("slow"), b.did("held")), (1, 2));
    b.e.shutdown().unwrap();
}

/// The passes of the other worktree say nothing of the edited state.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_in_the_moment_of_the_end_runs_the_files_anew() {
    let mut b = made("spent-edit", &["slow", "held"]);
    b.until(|b| b.is_current("slow") && b.is_current("held"));
    b.there.store(false, Relaxed);
    b.t.write("y.mjs", "export default 2;");
    b.open();
    let before = b.e.control().revision;
    b.until(|b| b.e.control().revision > before && b.all_current());
    for name in ["slow", "held"] {
        assert_eq!(b.did(name), 2, "{name}");
        let last = b.e.status().files;
        let last = last.iter().find(|f| f.file.path.starts_with(name)).unwrap();
        assert_ne!(last.known.as_ref().unwrap().run.worktree, "another");
    }
    b.e.shutdown().unwrap();
}
