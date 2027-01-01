//! 032-1407. A process of a check starts only after the last one has gone: both
//! may need what a global setup takes for itself, a port or a file here.
use super::*;

/// As a database on a fixed port: one process at a time can have it, and its
/// teardown gives it back slowly.
fn exclusive(t: &Scratch) {
    let config = config("one").replace("test:{", "test:{globalSetup:['./global.mjs'],");
    t.write("vitest.config.mjs", &config);
    t.write(
        "global.mjs",
        "import fs from 'node:fs';
export default ()=>{
try{fs.writeFileSync('../lock',String(process.pid),{flag:'wx'})}
catch(e){fs.appendFileSync('../refused',process.pid+'\\n');throw e}
return async()=>{await new Promise(r=>setTimeout(r,1500));fs.unlinkSync('../lock')}};",
    );
}

impl Suite {
    /// The processes whose global setup found another one's lock.
    fn refused(&self) -> String {
        fs::read_to_string(self.t.0.join("refused")).unwrap_or_default()
    }
    fn ask(&mut self, n: usize) {
        let path = format!("t{n}.test.mjs");
        let files = self.e.status().files;
        let file = files.iter().find(|f| f.file.path == path).unwrap();
        let file = std::slice::from_ref(&file.file);
        self.e.request(file, u64::MAX).unwrap();
    }
    fn wait(&mut self, ms: u64) {
        let since = Instant::now();
        until(|| {
            self.step();
            since.elapsed() > Duration::from_millis(ms)
        });
    }
    fn ready(&mut self) {
        until_in(40, || {
            self.step();
            self.e.status().ready
        });
    }
}

/// The scene of the review: two requests of a check at `manual`, and an edit
/// of another file between them.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_check_asked_for_after_an_edit_finds_its_global_setup_free() {
    let mut s = Suite::with("group-lock-asked", r#""at":"manual""#, &[], exclusive);
    s.ready();
    s.ask(0);
    s.until_current(1);
    s.wait(2_200);
    s.t.write("other.mjs", "export default 1;");
    s.e.reconcile();
    s.wait(320);
    s.ready();
    s.ask(1);
    until_in(40, || {
        s.step();
        s.said().len() == 2 || !s.refused().is_empty()
    });
    assert_eq!(s.refused(), "");
    s.e.shutdown().unwrap();
}
/// The process waits for the next batch as the edit comes, and ends for it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn the_batch_after_a_kept_process_finds_its_global_setup_free() {
    let mut s = Suite::with("group-lock-kept", r#""at":"stop""#, &[], exclusive);
    s.e.set_paused(Some(true));
    s.until_current(4);
    s.e.set_paused(None);
    let first = s.said()[0].1;
    (0..20).for_each(|_| s.step());
    assert!(alive(first));
    s.t.write("other.mjs", "export default 1;");
    s.e.reconcile();
    s.wait(320);
    s.e.set_paused(Some(true));
    until_in(40, || {
        s.step();
        s.current() > 4 || !s.refused().is_empty()
    });
    assert_eq!(s.refused(), "");
    s.e.shutdown().unwrap();
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn batches_one_after_the_other_find_their_global_setup_free() {
    let mut s = Suite::with("group-lock-batches", AT_EDIT, &[], exclusive);
    until_in(40, || {
        s.step();
        s.current() == TESTS || !s.refused().is_empty()
    });
    assert_eq!(s.refused(), "");
    s.e.shutdown().unwrap();
}
/// Each batch has a process of its own here.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn batches_of_low_priority_find_their_global_setup_free() {
    let low = r#""at":"edit","limits":{"priority":"low"}"#;
    let mut s = Suite::with("group-lock-low", low, &[], exclusive);
    until_in(40, || {
        s.step();
        s.current() == TESTS || !s.refused().is_empty()
    });
    assert_eq!(s.refused(), "");
    assert!(processes(&s.said()).len() > 1);
    s.e.shutdown().unwrap();
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn the_batch_after_a_cut_one_finds_its_global_setup_free() {
    let all: Vec<_> = (0..TESTS).collect();
    let mut s = Suite::with("group-lock-cut", AT_EDIT, &all, exclusive);
    until_in(40, || {
        s.step();
        s.said().len() == 4
    });
    s.t.write("n.mjs", "export default 'two';");
    s.e.reconcile();
    s.wait(100);
    all.iter().for_each(|&n| s.open(n));
    until_in(40, || {
        s.step();
        s.current() == TESTS || !s.refused().is_empty()
    });
    assert_eq!(s.refused(), "");
    s.e.shutdown().unwrap();
}
/// Longer than a close takes before it kills, so the clock is moved on here.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn after_ten_seconds_the_next_batch_waits_no_more() {
    let low = r#""at":"edit","limits":{"priority":"low"}"#;
    let mut s = Suite::with("group-lock-bound", low, &[], exclusive);
    s.until_current(4);
    s.wait(300);
    assert_eq!((s.refused(), s.said().len()), (String::new(), 4));
    s.later += 10_000;
    until_in(10, || {
        s.step();
        !s.refused().is_empty()
    });
    let log = fs::read_to_string(s.t.0.join("log")).unwrap();
    assert!(log.contains("has not ended in 10 s"), "{log}");
    s.e.shutdown().unwrap();
}
