//! 032-1321. A folder that this user may not open, as one that a container made.
//! Git warns of it at every call. It costs only the tests that read there.
use super::scratch::{git, project, spec};
use super::*;
use std::os::unix::fs::PermissionsExt;

#[path = "closed_folders/not_read.rs"]
mod not_read;

/// Opened again at the end, or nobody can delete it.
struct Shut(PathBuf);
impl Shut {
    fn new(t: &Scratch, name: &str) -> Self {
        let shut = Self(t.0.join("repo").join(name));
        shut.mode(0);
        shut
    }
    fn mode(&self, mode: u32) {
        fs::set_permissions(&self.0, fs::Permissions::from_mode(mode)).unwrap();
    }
}
impl Drop for Shut {
    fn drop(&mut self) {
        self.mode(0o755);
    }
}

/// It passes whether it can read there or not.
const READS: &str = "let t;try{t=READ}catch(e){t=e.code}\
fs.appendFileSync('DIR/seen',t+'\\n');while(fs.existsSync('DIR/gate'))await new Promise(r=>setTimeout(r,10));";
fn file(name: &str) -> String {
    format!("fs.readFileSync('db/{name}','utf8')")
}

struct Bed {
    e: WorktreeEngine,
    clock: Instant,
    shut: Shut,
    node: bool,
    t: Scratch,
}
impl Bed {
    /// `a` reads nothing there, `b` one file. One of the two there is tracked.
    fn new(there: bool, read: &str) -> Self {
        let t = Scratch::new("closed");
        fs::create_dir(t.0.join("repo/db")).unwrap();
        project(&t, "*.log\n", &["db/kept"], &["db/new", "db/x.log"], "");
        let body = READS.replace("DIR", t.0.to_str().unwrap());
        spec(&t, "b.test.mjs", &body.replace("READ", read));
        git(&t, &["add", "a.test.mjs", "b.test.mjs"]);
        let shut = Shut::new(&t, "db");
        Self::start(t, shut, there.then_some("vitest"))
    }
    fn start(t: Scratch, shut: Shut, there: Option<&str>) -> Self {
        let e = match there {
            Some(runner) => remote::loopback(&t, runner, "remote"),
            None => WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap(),
        };
        Self {
            e,
            clock: Instant::now(),
            shut,
            node: there == Some("node-test"),
            t,
        }
    }
    fn pump(&mut self) -> Option<ResultBatch> {
        pump(&mut self.e, self.clock.elapsed().as_millis() as u64)
    }
    /// Until nothing runs or waits any more: is there a result that counts?
    fn rests(&mut self) -> Vec<bool> {
        let mut since = Instant::now();
        until_in(30, || {
            self.pump();
            let s = self.e.status();
            // A node:test run on the loopback machine can lose its log folder
            // and is made again. That happens without a closed folder too.
            let lost = s
                .last_loss
                .filter(|why| !(self.node && why.contains("ENOENT")));
            assert_eq!((&lost, &s.problem), (&None, &None));
            let c = self.e.control();
            let busy = !c.ready || c.running || c.pending || s.files.len() < 2;
            if busy || s.files.iter().any(|f| f.phase == Some(Phase::Queued)) {
                since = Instant::now();
            }
            since.elapsed() > Duration::from_millis(1500)
        });
        let mut files = self.e.status().files;
        files.sort_by(|a, b| a.file.path.cmp(&b.file.path));
        files.iter().map(|f| f.current).collect()
    }
    fn seen(&self) -> Vec<String> {
        let seen = fs::read_to_string(self.t.0.join("seen")).unwrap_or_default();
        seen.lines().map(str::to_owned).collect()
    }
}

fn costs_only_its_readers(there: bool) {
    for name in ["new", "kept"] {
        println!("{name}");
        let mut bed = Bed::new(there, &file(name));
        assert_eq!(bed.rests(), [true, false], "{:?}", bed.e.status());
        println!("{:?}", bed.seen());
        assert!(bed.seen().iter().all(|s| s.starts_with('E')));
        let said = bed.e.take_remarks();
        let said: Vec<_> = said.iter().filter(|s| s.contains("folder db/")).collect();
        assert_eq!(said.len(), 1, "{said:?}");

        // It is opened, which no file in it tells.
        bed.shut.mode(0o755);
        assert_eq!(bed.rests(), [true, true], "{:?}", bed.e.status());
        assert_eq!(bed.seen().last().unwrap(), "old");
        let open = bed.e.status().files;

        // And closed again: what counted before does not count now.
        bed.shut.mode(0);
        assert_eq!(bed.rests(), [true, false]);
        assert_eq!(bed.e.status().files[0].key, open[0].key);

        // With another file in it when it opens the next time.
        bed.shut.mode(0o755);
        bed.t.write(&format!("db/{name}"), "next");
        assert_eq!(bed.rests(), [true, true]);
        assert_eq!(bed.seen().last().unwrap(), "next");
        assert_eq!(bed.e.take_remarks(), Vec::<String>::new());
        bed.e.shutdown().unwrap();
    }
}
/// The names in it are as unknown as the files.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn nobody_lists_a_closed_folder() {
    let mut bed = Bed::new(false, "fs.readdirSync('db').join()");
    assert_eq!(bed.rests(), [true, false], "{:?}", bed.e.status());
    assert_eq!(bed.seen().last().unwrap(), "EACCES");
    bed.shut.mode(0o755);
    assert_eq!(bed.rests(), [true, true], "{:?}", bed.e.status());
    assert_eq!(bed.seen().last().unwrap(), "kept,new,x.log");
    bed.e.shutdown().unwrap();
}
/// Git says nothing of a folder in a nested checkout.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_closed_folder_in_a_nested_checkout_costs_only_its_readers() {
    let mut bed = Bed::new(false, "fs.readFileSync('nest/in/x','utf8')");
    fs::create_dir_all(bed.t.0.join("repo/nest/.git")).unwrap();
    fs::create_dir(bed.t.0.join("repo/nest/in")).unwrap();
    bed.t.write("nest/in/x", "one");
    let shut = Shut::new(&bed.t, "nest/in");
    assert_eq!(bed.rests(), [true, false], "{:?}", bed.e.status());
    assert_eq!(bed.seen().last().unwrap(), "EACCES");
    for text in ["one", "two"] {
        shut.mode(0o755);
        bed.t.write("nest/in/x", text);
        assert_eq!(bed.rests(), [true, true], "{:?}", bed.e.status());
        assert_eq!(bed.seen().last().unwrap(), text);
    }
    shut.mode(0);
    assert_eq!(bed.rests(), [true, false]);
    drop(shut);
    bed.e.shutdown().unwrap();
}

/// Git status does not say that an empty folder is there. The look at the top
/// of the tree asks for it by name.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_empty_closed_folder_stops_nothing() {
    let mut bed = Bed::new(false, "'nothing'");
    let empty = bed.t.0.join("repo/empty");
    fs::create_dir(&empty).unwrap();
    let empty = Shut::new(&bed.t, "empty");
    bed.e.reconcile();
    assert_eq!(bed.rests(), [true, true]);
    drop(empty);
    bed.e.shutdown().unwrap();
}

/// A remote machine does not get the folder, so a test finds nothing there.
/// Such an answer counts for nobody.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_closed_folder_is_there_and_not_on_a_remote_machine() {
    for there in [false, true] {
        let mut bed = Bed::new(there, "fs.existsSync('db')");
        assert_eq!(bed.rests(), [true, !there], "{:?}", bed.e.status());
        assert_eq!(bed.seen()[0], (!there).to_string());
        bed.e.shutdown().unwrap();
    }
}

/// The run found the folder closed, and it is open when the run ends. Nobody
/// knew that the test reads there, no time of the file tells, and git names no
/// file that it ignores.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn no_pass_of_a_run_during_which_the_folder_opens() {
    for name in ["new", "kept", "x.log"] {
        println!("{name}");
        let mut bed = Bed::new(false, &file(name));
        let gate = bed.t.0.join("gate");
        fs::write(&gate, "").unwrap();
        until(|| {
            bed.pump();
            !bed.seen().is_empty()
        });
        bed.shut.mode(0o755);
        let start = Instant::now();
        until(|| {
            bed.pump();
            start.elapsed() > Duration::from_secs(1)
        });
        fs::remove_file(gate).unwrap();
        assert_eq!(bed.rests(), [true, true]);
        assert_eq!(bed.seen().first().unwrap(), "EACCES");
        assert_eq!(bed.seen().last().unwrap(), "old");
        bed.e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_nobody_may_open_costs_only_its_readers() {
    costs_only_its_readers(false);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_nobody_may_open_costs_only_its_readers_there() {
    costs_only_its_readers(true);
}
