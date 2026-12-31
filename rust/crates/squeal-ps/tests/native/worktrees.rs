//! 032-1095: which worktrees a clone daemon serves, and the work that waits there. A worktree is
//! served while the daemon holds its `locks/<id>.sqlite`; its name and work are in the store.

#[allow(dead_code)]
#[path = "../ps_model/read.rs"]
mod read;
#[allow(dead_code)]
#[path = "../ps_model/store.rs"]
mod store;

use super::common::darwin::native;
use super::{TempDir, fixture, process};
use rusqlite::Connection;
use squeal_json::Value;
use squeal_ps::command::{PsCommandOptions, PsIo, ps_command};
use squeal_ps::model::checkouts::{CheckoutReads, marker::LeaseHost};
use squeal_ps::{ProcSource, PsSource};
use std::cell::Cell;
use std::fs;
use std::os::unix::fs::{MetadataExt, symlink};
use std::path::{Path, PathBuf};

const VERSION: &str = "0.2.0-beta.242";

struct Clone {
    tmp: TempDir,
    source: ProcSource,
    fds: Cell<u32>,
}

impl Clone {
    fn new(label: &str) -> Self {
        let tmp = TempDir::new(label);
        let (source, _) = fixture(tmp.path());
        let clone = Self {
            tmp,
            source,
            fds: Cell::new(9),
        };
        let squeal = clone.common().join("squeal");
        fs::create_dir_all(squeal.join("locks")).unwrap();
        store::make_store(&clone.store(), &squeal_json::parse("[]").unwrap(), "rows");
        let life = squeal.join("daemon-lifetime.lock");
        fs::File::create(&life).unwrap();
        fs::create_dir_all(clone.base().join("proc/1/fd")).unwrap();
        fs::create_dir_all(clone.base().join("proc/1/fdinfo")).unwrap();
        fs::write(clone.base().join("proc/locks"), "").unwrap();
        clone.lock(&life, "FLOCK");
        clone.daemon();
        clone
    }

    fn base(&self) -> &Path {
        self.tmp.path()
    }
    fn common(&self) -> PathBuf {
        self.base().join("app/.git")
    }
    fn store(&self) -> PathBuf {
        self.common().join("squeal/store.sqlite")
    }

    fn daemon(&self) {
        let exe = format!("/install/versions/{VERSION}/bin/squeal");
        let common = self.common();
        let args = [&exe, "--serve-live", common.to_str().unwrap()];
        process(self.base(), 1, 0, "squeal", &args);
    }

    /// Its descriptor's `fdinfo`.
    fn open(&self, file: &Path) -> PathBuf {
        self.fds.set(self.fds.get() + 1);
        let fd = self.fds.get();
        symlink(file, self.base().join(format!("proc/1/fd/{fd}"))).unwrap();
        let info = self.base().join(format!("proc/1/fdinfo/{fd}"));
        fs::write(&info, "pos:\t0\n").unwrap();
        info
    }

    /// Held by the daemon, and missing in `/proc/locks`.
    fn lock_unlisted(&self, file: &Path, kind: &str) -> String {
        let info = self.open(file);
        let key = self.source.file_key(file).unwrap();
        let line = format!("1: {kind}  ADVISORY  WRITE 1 {key} 0 EOF\n");
        fs::write(&info, format!("pos:\t0\nlock:\t{line}")).unwrap();
        line
    }

    fn lock(&self, file: &Path, kind: &str) {
        let line = self.lock_unlisted(file, kind);
        let locks = self.base().join("proc/locks");
        fs::write(&locks, fs::read_to_string(&locks).unwrap() + &line).unwrap();
    }

    /// A registered worktree with its queued and running test files. Nothing serves it yet.
    fn worktree(&self, path: &str, queued: usize, running: usize) -> PathBuf {
        let root = self.base().join(path);
        fs::create_dir_all(root.join(".git")).unwrap();
        let id = squeal_store::layout::worktree_id_of_real_path(root.to_str().unwrap());
        let db = Connection::open(self.store()).unwrap();
        db.execute(
            "INSERT INTO worktrees(id,root,common_dir,is_main,registered_at) VALUES (?,?,?,0,1)",
            [&id, root.to_str().unwrap(), self.common().to_str().unwrap()],
        )
        .unwrap();
        let states = [("queued", queued), ("running", running)];
        for (state, n) in states {
            for i in 0..n {
                db.execute(
                    "INSERT INTO main.test_file_keys(worktree_id,project,path,key,revision,pending)
                     VALUES (?,'p',?,'k',1,?)",
                    [&id, &format!("{state}-{i}.test.ts"), state],
                )
                .unwrap();
            }
        }
        let lock = self.common().join(format!("squeal/locks/{id}.sqlite"));
        fs::File::create(&lock).unwrap();
        lock
    }

    fn serve(&self, path: &str, queued: usize, running: usize) {
        self.lock(&self.worktree(path, queued, running), "POSIX");
    }

    fn text(&self, args: &[&str]) -> String {
        run(&self.source, self.base(), args, &|| ())
    }

    fn json(&self) -> Value {
        daemon(&self.text(&["--json"]))
    }
}

fn daemon(json: &str) -> Value {
    squeal_json::parse(json).unwrap()["repositories"][0]["daemons"][0].clone()
}

/// `squeal ps <args>`; `during` happens in its window, between the two samples.
fn run(source: &dyn PsSource, base: &Path, args: &[&str], during: &dyn Fn()) -> String {
    let clock = Cell::new(0.);
    let home = base.to_str().unwrap();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
    let mut io = PsIo {
        stdout: &mut out,
        stderr: &mut err,
        cwd: "/",
        env: &|key| matches!(key, "HOME" | "XDG_RUNTIME_DIR").then(|| home.to_owned()),
        now: &|| 1_792_500_000_000.,
    };
    let options = PsCommandOptions {
        platform: source.platform().as_str(),
        source: Some(source),
        mono: &|| clock.get(),
        wait: &|ms| {
            clock.set(ms);
            during();
        },
        temp_dir: "/nonexistent",
        uid: f64::from(base.metadata().unwrap().uid()),
        home_dir: &String::new,
        containers: None,
        checkouts: &CheckoutReads {
            xdg_cache_home: None,
            home_dir: &String::new,
            compare: &str::cmp,
            host: LeaseHost {
                namespace: None,
                stat: &|_| Ok(None),
                signal: &|_| unreachable!(),
            },
        },
        node: &|| None,
    };
    let code = ps_command(&args, &mut io, options);
    assert!(code < 2, "{}", String::from_utf8_lossy(&err));
    String::from_utf8(out).unwrap()
}

/// The daemon's line from its state on, and the lines of its worktrees.
fn lines(text: &str) -> Vec<&str> {
    let from = text.lines().skip_while(|l| !l.contains(VERSION));
    from.take_while(|l| !l.is_empty())
        .map(str::trim)
        .filter(|l| !l.starts_with("install-gone") && !l.starts_with("ends it"))
        .collect()
}

fn between<'a>(line: &'a str, from: &str, to: &str) -> &'a str {
    let line = &line[line.find(from).unwrap() + from.len()..];
    line[..line.find(to).unwrap()].trim()
}

/// WORKTREE and WORK of the daemon's own line. Its swap cannot be read here.
fn cells(text: &str) -> (String, String) {
    let line = lines(text)[0].to_owned() + " ";
    let line = line.strip_prefix("! ").unwrap_or(&line);
    let (_, work) = line.rsplit_once(" ? ").unwrap_or_else(|| panic!("{text}"));
    (
        between(line, " 1 ", VERSION).to_owned(),
        work.trim().to_owned(),
    )
}

fn unnamed(text: &str) {
    for what in ["worktreeId", "daemon 1 work", "lastUsedAt"] {
        assert!(!text.contains(what), "{what}: {text}");
    }
}

fn pair(worktree: &str, work: &str) -> (String, String) {
    (worktree.to_owned(), work.to_owned())
}

#[test]
fn one_worktree_is_named_with_its_work() {
    let clone = Clone::new("one");
    clone.serve("app", 12, 0);
    let text = clone.text(&["--full"]);
    assert_eq!(cells(&text), pair("app", "12 pending"));
    assert_eq!(lines(&text).len(), 1, "{text}");
    unnamed(&text);
    let row = clone.json();
    assert_eq!(row["worktreeId"], Value::Null);
    assert_eq!(row["work"]["pending"], 12);
    assert_eq!(row["work"]["running"], 0);
    let [only] = row["worktrees"].as_array().unwrap().as_slice() else {
        panic!("{row:?}")
    };
    let root = clone.base().join("app");
    assert_eq!(only["root"], root.to_str().unwrap());
    let id = squeal_store::layout::worktree_id_of_real_path(root.to_str().unwrap());
    assert_eq!(only["worktreeId"], id.as_str());
    assert_eq!(only["pending"], 12);
}

#[test]
fn nothing_waits_is_an_empty_cell() {
    let clone = Clone::new("rest");
    clone.serve("app", 0, 0);
    assert_eq!(cells(&clone.text(&[])), pair("app", ""));
}

#[test]
fn three_worktrees_are_counted_summed_and_listed() {
    let clone = Clone::new("three");
    clone.serve("app", 12, 0);
    clone.serve("trees/a-longer-name", 2, 3);
    clone.serve("trees/fix", 0, 0);
    let text = clone.text(&["--full"]);
    assert_eq!(cells(&text), pair("3 worktrees", "3 running, 14 pending"));
    assert_eq!(
        lines(&text)[1..],
        [
            "app            12 pending",
            "a-longer-name  3 running, 2 pending",
            "fix"
        ]
    );
    unnamed(&text);
    // The header moves with the wide cells: a version starts below its heading.
    let at = |needle: &str| {
        let line = text.lines().find(|l| l.contains(needle)).unwrap();
        line.find(needle).unwrap()
    };
    assert_eq!(at("VERSION"), at(VERSION), "{text}");
    assert_eq!(clone.json()["worktrees"].as_array().unwrap().len(), 3);
}

#[test]
fn worktrees_of_one_name_are_told_apart() {
    let clone = Clone::new("same");
    clone.serve("app", 0, 0);
    clone.serve("trees/1/repo", 1, 0);
    clone.serve("trees/2/repo", 0, 0);
    let text = clone.text(&[]);
    let base = clone.base().display();
    assert!(lines(&text)[2].starts_with(&format!("{base}/trees/1/repo  1 pending")));
    assert_eq!(lines(&text)[3], format!("{base}/trees/2/repo"));
}

#[test]
fn no_open_worktree_is_none() {
    let clone = Clone::new("none");
    // Served earlier: its row, its waiting files and its lock file all stay.
    let lock = clone.worktree("app", 5, 0);
    let text = clone.text(&["--full"]);
    assert_eq!(cells(&text), pair("none", ""));
    unnamed(&text);
    let row = clone.json();
    assert_eq!(row["work"]["pending"], 0);
    assert_eq!(row["worktrees"].as_array().unwrap().len(), 0);
    // An open file is not a held lock.
    clone.open(&lock);
    assert_eq!(cells(&clone.text(&[])).0, "none");
}

#[test]
fn a_deleted_worktree_is_not_served() {
    let clone = Clone::new("deleted");
    clone.serve("app", 1, 0);
    clone.serve("trees/gone", 7, 0);
    fs::remove_dir_all(clone.base().join("trees/gone")).unwrap();
    let text = clone.text(&["--full"]);
    assert_eq!(cells(&text), pair("app", "1 pending"));
    unnamed(&text);
}

#[test]
fn a_daemon_that_ends_in_the_window_keeps_what_was_read() {
    let clone = Clone::new("ends");
    clone.serve("app", 4, 0);
    let proc = clone.base().join("proc/1");
    let text = run(&clone.source, clone.base(), &["--full"], &|| {
        fs::remove_dir_all(&proc).unwrap()
    });
    assert_eq!(cells(&text), pair("app", "4 pending"));
}

#[test]
fn a_daemon_that_left_before_its_files_were_read_is_unknown_with_a_reason() {
    let clone = Clone::new("left");
    clone.serve("app", 4, 0);
    fs::remove_dir_all(clone.base().join("proc/1/fd")).unwrap();
    let text = clone.text(&["--full"]);
    assert_eq!(cells(&text), pair("?", "work unknown"));
    let why = "its open files cannot be read, or it ended meanwhile";
    assert!(
        text.contains(&format!("daemon 1 worktrees: {why}")),
        "{text}"
    );
    assert!(text.contains(&format!("daemon 1 work: {why}")), "{text}");
    let row = clone.json();
    assert_eq!(row["worktrees"], Value::Null);
    assert_eq!(row["work"]["pending"], Value::Null);
}

#[test]
fn an_unreadable_store_leaves_the_id_and_says_why() {
    let clone = Clone::new("store");
    clone.serve("app", 4, 0);
    fs::write(clone.store(), "not a store").unwrap();
    let text = clone.text(&["--full"]);
    let root = clone.base().join("app");
    let id = squeal_store::layout::worktree_id_of_real_path(root.to_str().unwrap());
    assert_eq!(cells(&text), pair(&id[..8], "work unknown"));
    assert!(text.contains("daemon 1 work: its store "), "{text}");
}

#[test]
fn darwin_reads_the_locks_from_the_open_files() {
    let clone = Clone::new("mac");
    clone.serve("app", 3, 0);
    let lock = fs::read_link(clone.base().join("proc/1/fd/11")).unwrap();
    let command = format!(
        "/install/versions/{VERSION}/bin/squeal --serve-live {}",
        clone.common().display()
    );
    let uid = f64::from(clone.base().metadata().unwrap().uid());
    let files = format!("p42\nf4\ntREG\nn{}\n", lock.display());
    let source = native(uid, &command, Some(files));
    let row = daemon(&run(&source, clone.base(), &["--json"], &|| ()));
    assert_eq!(row["work"]["pending"], 3);
    assert_eq!(row["worktrees"].as_array().unwrap().len(), 1);
}

#[test]
fn a_typescript_daemon_in_the_same_clone_keeps_its_line() {
    let line = |label: &str, beside: bool| {
        let clone = Clone::new(label);
        clone.serve("app", 0, 0);
        clone.serve("trees/a-name-wider-than-its-column", 1, 0);
        let root = clone.base().join("app");
        let script = "/dist/cli/squeal.mjs";
        let args = ["node", script, "daemon", root.to_str().unwrap()];
        process(clone.base(), 2, 0, "node", &args);
        if !beside {
            fs::remove_dir_all(clone.base().join("proc/1")).unwrap();
        }
        let text = clone.text(&[]);
        assert_eq!(text.contains("2 worktrees"), beside, "{text}");
        let old = |l: &&str| l.contains(" 2        ") && !l.contains("worktrees");
        let line = text.lines().find(old).unwrap().to_owned();
        let head = text.lines().find(|l| l.contains("STATE")).unwrap();
        // The id is of a path that differs between the two clones.
        let id = squeal_store::layout::worktree_id_of_real_path(root.to_str().unwrap());
        (head.to_owned(), line.replace(&id[..8], "<id>"))
    };
    assert_eq!(line("beside", true), line("alone", false));
}

/// The kernel builds `/proc/locks` in pieces, so one read can skip a lock that is held.
#[test]
fn a_lock_that_the_table_skips_is_still_served() {
    let clone = Clone::new("skipped");
    clone.serve("app", 12, 0);
    clone.lock_unlisted(&clone.worktree("trees/skipped", 5, 0), "POSIX");
    let text = clone.text(&[]);
    assert_eq!(cells(&text), pair("2 worktrees", "17 pending"));
}

#[test]
fn a_lock_that_cannot_be_told_gives_no_sum() {
    let clone = Clone::new("untold");
    clone.serve("app", 12, 0);
    let info = clone.open(&clone.worktree("trees/untold", 5, 0));
    fs::remove_file(info).unwrap();
    let text = clone.text(&["--full"]);
    assert_eq!(cells(&text), pair("?", "work unknown"));
    assert!(text.contains("daemon 1 worktrees: "), "{text}");
}

/// Closed, reused for another lock file and reused for the first again: both links agree, and
/// only the lock line names the file that was read.
#[test]
fn a_lock_of_another_file_is_not_this_worktrees() {
    let clone = Clone::new("reused");
    clone.serve("app", 12, 0);
    let info = clone.open(&clone.worktree("trees/reused", 5, 0));
    let other = clone.lock_unlisted(&clone.worktree("trees/other", 3, 0), "POSIX");
    fs::remove_file(clone.base().join(format!("proc/1/fd/{}", clone.fds.get()))).unwrap();
    fs::write(info, format!("pos:\t0\nlock:\t{other}")).unwrap();
    let text = clone.text(&[]);
    assert_eq!(cells(&text), pair("?", "work unknown"));
}

/// As on btrfs, where a lock line shows another device than `stat`.
#[test]
fn a_lock_line_with_another_device_is_still_served() {
    let clone = Clone::new("device");
    clone.serve("app", 12, 0);
    let file = clone.worktree("trees/device", 5, 0);
    let info = clone.open(&file);
    let key = clone.source.file_key(&file).unwrap();
    let (_, inode) = key.rsplit_once(':').unwrap();
    let line = format!("1: POSIX  ADVISORY  WRITE 1 fff:ff:{inode} 0 EOF\n");
    fs::write(info, format!("pos:\t0\nlock:\t{line}")).unwrap();
    let text = clone.text(&[]);
    assert_eq!(cells(&text), pair("2 worktrees", "17 pending"));
}

#[test]
fn on_request_is_not_pending_in_the_tree_or_total() {
    let clone = Clone::new("on-request");
    clone.serve("app", 3, 1);
    clone.serve("trees/other", 2, 0);
    fs::write(clone.base().join("app/squeal.config.json"),
        r#"{"vitest":[{"name":"p"}],"checks":[{"name":"browser","runner":"vitest","at":"manual","tests":["queued-[01].test.ts","running-0.test.ts"]}]}"#).unwrap();
    let db = Connection::open(clone.store()).unwrap();
    db.execute(
        "UPDATE main.test_file_keys SET key=NULL WHERE path='queued-0.test.ts'",
        [],
    )
    .unwrap();
    let text = clone.text(&["--full"]);
    assert_eq!(
        cells(&text),
        pair(
            "2 worktrees",
            "1 running, 3 pending, 2 on request (squeal run browser)"
        )
    );
    assert!(
        lines(&text)[1].ends_with("1 running, 1 pending, 2 on request (squeal run browser)"),
        "{text}"
    );
    assert!(lines(&text)[2].ends_with("2 pending"));
    let row = clone.json();
    assert_eq!(row["work"]["running"], 1);
    assert_eq!(row["work"]["pending"], 3);
    assert_eq!(row["work"]["onRequest"], 2);
    assert_eq!(row["worktrees"][0]["onRequest"], 2);
    assert_eq!(row["worktrees"][1]["onRequest"], 0);
}

#[test]
fn a_remote_wait_is_named_only_for_matching_pending_work() {
    let clone = Clone::new("remote-wait");
    clone.serve("app", 1, 0);
    let db = Connection::open(clone.store()).unwrap();
    db.execute("INSERT INTO meta(key,value) SELECT 'remote-summary:'||id,'stack dormant: starts on first code edit or squeal run (test)' FROM worktrees", []).unwrap();
    assert_eq!(
        cells(&clone.text(&[])),
        pair("app", "1 pending (remote dormant)")
    );
    clone.serve("trees/other", 2, 0);
    let text = clone.text(&["--full"]);
    assert_eq!(cells(&text), pair("2 worktrees", "3 pending"));
    assert!(lines(&text)[1].ends_with("1 pending (remote dormant)"));
    assert!(lines(&text)[2].ends_with("2 pending"));
}

#[test]
fn a_checkpoint_only_asks_for_its_own_manual_files() {
    let clone = Clone::new("checkpoint-selection");
    clone.serve("app", 2, 0);
    fs::write(clone.base().join("app/squeal.config.json"),
        r#"{"vitest":[{"name":"p"}],"checks":[{"name":"browser","runner":"vitest","at":"manual"}]}"#).unwrap();
    let db = Connection::open(clone.store()).unwrap();
    db.execute(r#"INSERT INTO checkpoints(id,worktree_id,revision,kind,test_files,started_at)
        SELECT 'one',id,1,'run-all','[{"project":"p","path":"queued-0.test.ts"}]',1 FROM worktrees"#, []).unwrap();
    db.execute(
        "INSERT INTO meta(key,value) SELECT 'remote-summary:'||id,'box: connecting' FROM worktrees",
        [],
    )
    .unwrap();
    assert_eq!(
        cells(&clone.text(&[])),
        pair(
            "app",
            "1 pending (remote starting), 1 on request (squeal run browser)"
        )
    );
}

#[test]
fn a_manual_retry_is_pending_only_in_its_worktree_at_its_key_until_it_ends() {
    let clone = Clone::new("manual-retry");
    clone.serve("app", 1, 0);
    fs::write(clone.base().join("app/squeal.config.json"),
        r#"{"vitest":[{"name":"p"}],"checks":[{"name":"browser","runner":"vitest","at":"manual"}]}"#).unwrap();
    let db = Connection::open(clone.store()).unwrap();
    let id: String = db
        .query_row("SELECT id FROM worktrees", [], |r| r.get(0))
        .unwrap();
    let ask = |key: &str, asker: &str, claim: Value, end: Value| {
        let retry = squeal_json::object! {
            "id"=>"one", "askedIn"=>asker, "askedAt"=>1, "session"=>"s", "reason"=>"environment",
            "testFile"=>squeal_json::object!{"project"=>"p", "path"=>"queued-0.test.ts"},
            "key"=>key, "claim"=>claim, "end"=>end
        };
        let records = squeal_json::to_string(&Value::Array(vec![retry]));
        db.execute(
            "INSERT OR REPLACE INTO meta(key,value) VALUES('retries',?)",
            [records],
        )
        .unwrap();
        cells(&clone.text(&[])).1
    };
    let here = || squeal_json::object! {"worktreeId"=>&id,"at"=>2};
    let held = "1 on request (squeal run browser)";
    assert_eq!(ask("k", &id, here(), Value::Null), "1 pending");
    let row = clone.json();
    assert_eq!(row["work"]["pending"], 1);
    assert_eq!(row["worktrees"][0]["onRequest"], 0);
    assert_eq!(ask("k", "other", here(), Value::Null), "1 pending");
    assert_eq!(ask("k", &id, Value::Null, Value::Null), "1 pending");
    assert_eq!(ask("old", &id, here(), Value::Null), held);
    assert_eq!(
        ask("k", &id, here(), squeal_json::object! {"outcome"=>"passed"}),
        held
    );
    assert_eq!(ask("k", "other", Value::Null, Value::Null), held);
    let away = squeal_json::object! {"worktreeId"=>"other","at"=>2};
    assert_eq!(ask("k", &id, away, Value::Null), held);
}

#[test]
fn a_lease_wait_is_more_specific_than_dormant() {
    remote_reason(
        "stack dormant: waiting for lease: all busy",
        "waiting for lease",
    );
}

#[test]
fn a_sleeping_machine_is_not_starting() {
    remote_reason("box: sleeping", "remote asleep");
}

#[test]
fn a_walk_that_found_a_pool_is_no_longer_finding_one() {
    use squeal_remote::summary::{StackState, stack_summary_line};
    let line = |state| stack_summary_line(state, "one, two", &[]);
    remote_reason(&line(StackState::Walking), "finding pool");
    remote_reason(
        &line(StackState::Preparing { pool: "one" }),
        "preparing pool",
    );
}

fn remote_reason(summary: &str, reason: &str) {
    let clone = Clone::new("remote-reason");
    clone.serve("app", 1, 0);
    let db = Connection::open(clone.store()).unwrap();
    db.execute(
        "INSERT INTO meta(key,value) SELECT 'remote-summary:'||id,? FROM worktrees",
        [summary],
    )
    .unwrap();
    assert_eq!(
        cells(&clone.text(&[])),
        pair("app", &format!("1 pending ({reason})"))
    );
}

#[test]
fn a_published_group_slot_wait_is_shown_only_for_pending_work() {
    let clone = Clone::new("slot-wait");
    clone.serve("app", 1, 0);
    let db = Connection::open(clone.store()).unwrap();
    for (prefix, row) in [
        (
            "group-tier:",
            r#"{"browser":{"kind":"waiting","for":"slot","slot":"held"}}"#,
        ),
        ("slow-tier:", r#"{"kind":"waiting","for":"slot"}"#),
    ] {
        db.execute(
            "INSERT INTO meta(key,value) SELECT ?||id,? FROM worktrees",
            [prefix, row],
        )
        .unwrap();
        assert_eq!(
            cells(&clone.text(&[])),
            pair("app", "1 pending (waiting for group slot)")
        );
        db.execute("DELETE FROM meta WHERE key LIKE ?", [format!("{prefix}%")])
            .unwrap();
        assert_eq!(cells(&clone.text(&[])), pair("app", "1 pending"));
    }
}

#[test]
fn a_slot_queue_counts_only_current_keys_not_already_marked() {
    let clone = Clone::new("slot-keys");
    clone.serve("app", 2, 1);
    let db = Connection::open(clone.store()).unwrap();
    db.execute(
        "UPDATE main.test_file_keys SET pending=NULL WHERE path='queued-0.test.ts'",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO meta SELECT 'slot-queue:'||id,? FROM worktrees",
        [r#"[{"project":"p","path":"queued-0.test.ts","key":"k"},
             {"project":"p","path":"queued-1.test.ts","key":"k"},
             {"project":"p","path":"running-0.test.ts","key":"k"},
             {"project":"p","path":"deleted.test.ts","key":"k"}]"#],
    )
    .unwrap();
    assert_eq!(cells(&clone.text(&[])), pair("app", "1 running, 2 pending"));
    db.execute(
        "UPDATE main.test_file_keys SET key='changed' WHERE pending IS NULL",
        [],
    )
    .unwrap();
    assert_eq!(cells(&clone.text(&[])), pair("app", "1 running, 1 pending"));
}

#[test]
fn a_shared_run_is_visible_without_rewriting_the_native_queue() {
    let clone = Clone::new("claim-wait");
    clone.serve("app", 0, 0);
    clone.serve("peer", 0, 1);
    let db = Connection::open(clone.store()).unwrap();
    db.execute("INSERT INTO meta(key,value) SELECT 'claim-wait:'||a.id,'1:'||b.id FROM worktrees a, worktrees b WHERE a.root LIKE '%/app' AND b.root LIKE '%/peer'", []).unwrap();
    let text = clone.text(&["--full"]);
    assert!(
        lines(&text)[1].ends_with("1 pending (waiting for a run in another worktree)"),
        "{text}"
    );
    db.execute("UPDATE main.test_file_keys SET pending=NULL", [])
        .unwrap();
    assert!(!clone.text(&["--full"]).contains("waiting for a run"));
}
