//! 032-916: the system refuses a file watcher. The kernel refuses the call to
//! the processes of one test (seccomp), so no other program loses anything.
use super::*;
use std::os::unix::{fs::PermissionsExt, process::CommandExt};

/// `call` fails with `errno` in this program and all that it starts.
#[allow(unsafe_code)]
fn refuse(cmd: &mut Command, call: libc::c_long, errno: i32) {
    let op = |code: u32, jf: u8, k: u32| libc::sock_filter {
        code: code as u16,
        jt: 0,
        jf,
        k,
    };
    let mut filter = [
        op(libc::BPF_LD | libc::BPF_W | libc::BPF_ABS, 0, 0), // the number of the call
        op(libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K, 1, call as u32),
        op(libc::BPF_RET, 0, libc::SECCOMP_RET_ERRNO | errno as u32),
        op(libc::BPF_RET, 0, libc::SECCOMP_RET_ALLOW),
    ];
    let set = move || {
        let program = libc::sock_fprog {
            len: filter.len() as u16,
            filter: filter.as_mut_ptr(),
        };
        // SAFETY: two calls into the kernel, which copies the live filter.
        let set = unsafe {
            libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) == 0
                && libc::prctl(
                    libc::PR_SET_SECCOMP,
                    libc::SECCOMP_MODE_FILTER,
                    &raw const program,
                ) == 0
        };
        match set {
            true => Ok(()),
            false => Err(std::io::Error::last_os_error()),
        }
    };
    // SAFETY: `set` allocates nothing and takes no lock.
    unsafe { cmd.pre_exec(set) };
}

pub(super) fn project() -> Repo {
    let repo = Repo::new();
    let config =
        r#"{"nodeTest":[{"name":"app","include":["*.test.mjs"]}],"coverage":{"enabled":false}}"#;
    fs::write(repo.root.join("squeal.config.json"), config).unwrap();
    write(&repo, "");
    for args in [
        &["add", "."][..],
        &[
            "-c",
            "user.name=T",
            "-c",
            "user.email=t@example.org",
            "commit",
            "-qm",
            "x",
        ],
    ] {
        assert!(repo.command("git").args(args).status().unwrap().success());
    }
    repo
}

/// As an editor does it: nobody tells Squeal.
pub(super) fn write(repo: &Repo, body: &str) {
    let text = format!("import test from 'node:test'; test('a',()=>{{{body}}});");
    fs::write(repo.root.join("a.test.mjs"), text).unwrap();
}

/// The exit code and all that it says.
pub(super) fn say(cmd: &mut Command, args: &[&str]) -> (Option<i32>, String) {
    let out = cmd.args(args).output().unwrap();
    let text = [out.stdout, out.stderr].concat();
    (out.status.code(), String::from_utf8(text).unwrap())
}

#[test]
fn a_worktree_without_a_file_watcher_still_answers_and_names_the_limit() {
    for (call, errno, limit) in [
        (libc::SYS_inotify_init1, libc::EMFILE, "max_user_instances"),
        (
            libc::SYS_inotify_add_watch,
            libc::ENOSPC,
            "max_user_watches",
        ),
    ] {
        let repo = project();
        let mut start = repo.cli();
        refuse(&mut start, call, errno);
        let (code, text) = say(&mut start, &["start"]);
        assert_eq!(code, Some(0), "{limit}: {text}");
        assert_eq!(text.matches(limit).count(), 1, "{limit}: {text}");

        // The next pass over all files comes after 30 s.
        let asked = ["status", "--wait", "20000", "a.test.mjs"];
        let (code, text) = say(&mut repo.cli(), &asked);
        assert_eq!(code, Some(0), "{limit}: {text}");
        write(&repo, "throw Error('broken')");
        let (code, text) = say(&mut repo.cli(), &asked);
        assert_eq!(code, Some(1), "{limit}: {text}");
        assert!(text.contains("FAIL") && text.contains("broken"), "{text}");
        // A status without a file looks as well, before it calls one current.
        write(&repo, "throw Error('again')");
        let (_, text) = say(&mut repo.cli(), &["status"]);
        let old = text.contains("broken") && text.contains(", current");
        assert!(!old, "{limit}: {text}");
        let (_, text) = say(&mut repo.cli(), &["status", "--full"]);
        assert_eq!(text.matches(limit).count(), 1, "{limit}: {text}");

        // The next daemon gets its watcher.
        assert_eq!(say(&mut repo.cli(), &["stop"]).0, Some(0));
        let (code, text) = say(&mut repo.cli(), &["start"]);
        assert_eq!(code, Some(0), "{limit}: {text}");
        assert!(!text.contains(limit), "{limit}: {text}");
    }
}

/// Each command that prints stored results, and its words for a current pass
/// and for a current failure.
const TELL: [(&[&str], &str, &str); 4] = [
    (
        &["start"],
        "Known failures: 0; all 1 test file current",
        "Known failures: 1 (1 test); all 1 test file current",
    ),
    (&["why", "a"], "PASS, current", "FAIL, current"),
    (&["checks"], ": 1 pass", ": 1 fail"),
    (&["status", "--at", "HEAD"], "1 unchanged", "1 pass -> fail"),
];

#[test]
fn without_a_file_watcher_no_command_calls_an_outdated_result_current() {
    for (call, errno) in [
        (libc::SYS_inotify_init1, libc::EMFILE),
        (libc::SYS_inotify_add_watch, libc::ENOSPC),
    ] {
        let repo = project();
        let mut start = repo.cli();
        refuse(&mut start, call, errno);
        assert_eq!(say(&mut start, &["start"]).0, Some(0));
        let settle = |exit| {
            let asked = ["status", "--wait", "20000", "a.test.mjs"];
            let (code, text) = say(&mut repo.cli(), &asked);
            assert_eq!(code, Some(exit), "{errno}: {text}");
        };
        settle(0);
        // `--at HEAD` compares nothing in a clean tree.
        write(&repo, " ");
        settle(0);
        // The next pass over all files comes after 30 s.
        for (args, pass, fail) in TELL {
            write(&repo, "throw Error('broken')");
            let (_, text) = say(&mut repo.cli(), args);
            assert!(!text.contains(pass), "{errno} {args:?}: {text}");
            settle(1);
            // The words are right: this result is current.
            let (_, text) = say(&mut repo.cli(), args);
            assert!(text.contains(fail), "{errno} {args:?}: {text}");
            write(&repo, " ");
            let (_, text) = say(&mut repo.cli(), args);
            assert!(!text.contains(fail), "{errno} {args:?}: {text}");
            settle(0);
            let (_, text) = say(&mut repo.cli(), args);
            assert!(text.contains(pass), "{errno} {args:?}: {text}");
        }
    }
}

/// Each command that prints stored results, and its exit code when nobody could
/// look. `start` and `setup` tell with it whether they did their own work.
pub(super) const DOUBT: [(&[&str], i32); 15] = [
    (&["start"], 0),
    (&["status"], 3),
    (&["status", "--json"], 3),
    (&["status", "a.test.mjs"], 3),
    (&["status", "a.test.mjs", "--json"], 3),
    (&["status", "--at", "HEAD"], 3),
    (&["why", "a"], 3),
    (&["why", "a", "--json"], 3),
    (&["checks"], 3),
    (&["failures"], 3),
    (&["failures", "--json"], 3),
    (&["code"], 3),
    (&["code", "--json"], 3),
    (&["setup", "--check"], 0),
    (&["setup", "--check", "--json"], 0),
];

/// The daemon looks through git, which gives it no answer while git fails.
#[test]
fn after_a_look_without_an_answer_no_command_calls_a_result_current() {
    deaf(false, false);
}

/// 032-1267: the second look that fails is stored as the failure of the
/// runners, and the daemon answers with it. Nobody has looked then either.
#[test]
fn a_look_that_failed_twice_is_still_no_look() {
    deaf(false, true);
}
#[test]
fn a_look_that_failed_twice_is_no_look_beside_a_file_watcher() {
    deaf(true, true);
}

/// A daemon whose git does what `git` in the temporary folder says: `ok`,
/// `exit`, `once`, `slow` or `hang`. It writes `failed` when it gives no answer
/// at once.
fn moody(watched: bool, vitest: bool) -> Repo {
    let repo = project();
    let at = repo._temp.path().to_owned();
    if vitest {
        let config = "// vitest\nthrow Error('bad config');";
        fs::write(repo.root.join("vite.config.mjs"), config).unwrap();
        let spec = "import {it} from 'vitest'; it('v',()=>{});";
        fs::write(repo.root.join("v.spec.mjs"), spec).unwrap();
    }
    fs::create_dir(at.join("bin")).unwrap();
    let git = at.join("bin/git");
    let path = std::env::var("PATH").unwrap();
    let body = format!(
        "#!/bin/sh\ncd_=$PWD; cd '{}'; read -r mood < mood; case $mood in\nexit) : > failed; exit 1 ;;\nonce) mkdir once 2>/dev/null && {{ : > failed; exit 1; }} ;;\nslow) : > failed; sleep 3 ;;\nhang) : > failed; exec sleep 19 ;;\nesac\ncd \"$cd_\"; PATH='{path}' exec git \"$@\"\n",
        at.display()
    );
    fs::write(&git, body).unwrap();
    fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).unwrap();
    mood(&repo, "ok");
    let mut start = repo.cli();
    start.env("PATH", format!("{}:{path}", at.join("bin").display()));
    if !watched {
        refuse(&mut start, libc::SYS_inotify_init1, libc::EMFILE);
    }
    assert_eq!(say(&mut start, &["start"]).0, Some(0));
    repo
}
fn mood(repo: &Repo, mood: &str) {
    let at = repo._temp.path();
    fs::write(at.join("new"), format!("{mood}\n")).unwrap();
    fs::rename(at.join("new"), at.join("mood")).unwrap();
}
const ASKED: [&str; 4] = ["status", "--wait", "20000", "a.test.mjs"];
/// The test passes, git is in this mood, and an edit has broken the test.
/// Returns as soon as git has given no answer.
fn broken_unseen(repo: &Repo, how: &str) {
    write(repo, " ");
    let (code, text) = say(&mut repo.cli(), &ASKED);
    assert_eq!(code, Some(0), "{text}");
    let failed = repo._temp.path().join("failed");
    let _ = fs::remove_file(&failed);
    mood(repo, how);
    write(repo, "throw Error('broken')");
    let by = Instant::now() + Duration::from_secs(20);
    while !failed.exists() {
        assert!(Instant::now() < by, "nobody has looked");
        std::thread::sleep(Duration::from_millis(5));
    }
}
const WAITS: [&[&str]; 2] = [
    &["status", "--wait", "1600"],
    &["status", "--wait", "1600", "--json"],
];

/// 032-1267: not only the second failure that the runners get as a reason.
#[test]
fn the_first_look_that_fails_already_leaves_no_result_current() {
    let repo = moody(true, false);
    broken_unseen(&repo, "exit");
    std::thread::sleep(Duration::from_millis(100));
    for args in [&["status"][..], &["why", "a"]] {
        told(repo.cli(), args, 3);
    }
}

/// The reason of a runner that failed before does not hide the look's.
#[test]
fn a_look_that_fails_beside_a_failed_runner_leaves_no_result_current() {
    let repo = moody(true, true);
    broken_unseen(&repo, "exit");
    std::thread::sleep(Duration::from_secs(3));
    // `--at` lists the commit itself, and refuses where a runner cannot.
    for (args, exit) in DOUBT
        .into_iter()
        .filter(|(args, _)| args[1..] != ["--at", "HEAD"])
    {
        told(repo.cli(), args, exit);
    }
    for args in WAITS {
        told(repo.cli(), args, 3);
    }
    mood(&repo, "ok");
    assert_eq!(say(&mut repo.cli(), &ASKED).0, Some(1));
    // The other runner is failed as before, and its reason is an answer.
    let (code, text) = say(&mut repo.cli(), &["status"]);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("could not list"), "{text}");
}

/// A slow git is no fault, and before its limit nobody can tell it from one
/// that hangs: such a wait claims nothing and times out as ever.
#[test]
fn a_wait_beside_a_git_that_hangs_is_no_verdict() {
    for how in ["slow", "hang"] {
        let repo = moody(true, false);
        broken_unseen(&repo, how);
        std::thread::scope(|all| {
            for args in WAITS {
                let mut cmd = repo.cli();
                all.spawn(move || {
                    let (code, text) = say(&mut cmd, args);
                    assert_eq!(code, Some(0), "{how}: {text}");
                    assert!(text.contains("No verdict: the daemon has not"), "{text}");
                    for claim in [", current", "file current", r#""validity": "current""#] {
                        assert!(!text.contains(claim), "{how}: {text}");
                    }
                });
            }
        });
        if how == "hang" {
            // Beyond the limit of 5 s that the daemon gives it.
            std::thread::sleep(Duration::from_secs(5));
            for args in WAITS {
                told(repo.cli(), args, 3);
            }
        }
        mood(&repo, "ok");
        assert_eq!(say(&mut repo.cli(), &ASKED).0, Some(1));
    }
}

/// 032-1273: nor do the commands that only read. They keep their exit code, as
/// a slow git is no fault.
#[test]
fn a_read_beside_a_git_that_hangs_calls_nothing_current() {
    let repo = moody(true, false);
    broken_unseen(&repo, "hang");
    std::thread::sleep(Duration::from_millis(1100));
    std::thread::scope(|all| {
        for args in [
            &["status"][..],
            &["status", "--json"],
            &["why", "a"],
            &["why", "a", "--json"],
            &["failures"],
            &["failures", "--json"],
        ] {
            // More at once than the daemon answers.
            for _ in 0..3 {
                let cmd = repo.cli();
                all.spawn(move || told(cmd, args, 0));
            }
        }
    });
    mood(&repo, "ok");
    assert_eq!(say(&mut repo.cli(), &ASKED).0, Some(1));
    let (code, text) = say(&mut repo.cli(), &["failures"]);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("broken"), "{text}");
    assert!(!text.contains("No verdict"), "{text}");
}

/// As beside the lock of a commit: the next look is soon, and right.
#[test]
fn one_look_that_fails_costs_no_more_than_the_next_look() {
    let repo = moody(true, false);
    broken_unseen(&repo, "once");
    let by = Instant::now() + Duration::from_secs(4);
    loop {
        let (code, text) = say(&mut repo.cli(), &["status"]);
        if code == Some(0) {
            assert!(
                !text.contains("all 1 test file current") || text.contains("broken"),
                "{text}"
            );
            break;
        }
        assert!(code == Some(3) && Instant::now() < by, "{code:?} {text}");
    }
    assert_eq!(say(&mut repo.cli(), &ASKED).0, Some(1));
    assert_eq!(say(&mut repo.cli(), &["status"]).0, Some(0));
}

fn deaf(watched: bool, stored: bool) {
    let repo = moody(watched, false);
    for (body, exit, edit) in [
        (" ", 0, "throw Error('broken')"),
        ("throw Error('broken')", 1, " "),
    ] {
        write(&repo, body);
        let (code, text) = say(&mut repo.cli(), &ASKED);
        assert_eq!(code, Some(exit), "{text}");
        mood(&repo, "exit");
        write(&repo, edit);
        if stored {
            let by = Instant::now() + Duration::from_secs(40);
            while !say(&mut repo.cli(), &["status"])
                .1
                .contains("could not list")
            {
                assert!(Instant::now() < by, "no status names the failure");
            }
            // One by one: many at once put the next look off.
            for (args, exit) in DOUBT {
                told(repo.cli(), args, exit);
            }
            mood(&repo, "ok");
            assert_eq!(say(&mut repo.cli(), &ASKED).0, Some(1));
            return;
        }
        std::thread::scope(|all| {
            for (args, exit) in DOUBT {
                let cmd = repo.cli();
                all.spawn(move || told(cmd, args, exit));
            }
        });
        mood(&repo, "ok");
    }
}

fn told(mut cmd: Command, args: &[&str], exit: i32) {
    let out = cmd.args(args).output().unwrap();
    // Not on stderr: who reads the result reads stdout.
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(exit), "{args:?}: {text}");
    doubted(args, &text);
}

pub(super) fn doubted(args: &[&str], text: &str) {
    for claim in [", current", "file current", "1 unchanged"] {
        assert!(!text.contains(claim), "{args:?}: {text}");
    }
    // For a named file the stored failure is the closer reason.
    let named = args.contains(&"a.test.mjs");
    if args.contains(&"--json") {
        let report = squeal_json::parse(text).unwrap();
        let told = |v: &squeal_json::Value| {
            let why = v["reason"].as_str();
            v["result"].as_str() == Some("none")
                && (why == Some("unsynced") || named && why == Some("runner-failed"))
        };
        assert!(told(&report) || told(&report["selection"]), "{text}");
        assert!(!text.contains(r#""validity": "current""#), "{text}");
        let counts = &report["counts"]["current"];
        assert!(counts.as_i64().is_none_or(|n| n == 0), "{text}");
    } else if args.contains(&"--at") {
        assert!(text.contains("1 unknown"), "{text}");
    } else {
        let why = "the daemon has not stored its pass over the latest edits";
        let failed = named && text.contains("could not list");
        assert!(failed || text.contains(why), "{args:?}: {text}");
    }
}

#[test]
fn without_a_file_watcher_a_tool_hook_brings_the_edit_to_the_engine() {
    let repo = project();
    let mut start = repo.cli();
    refuse(&mut start, libc::SYS_inotify_init1, libc::EMFILE);
    assert_eq!(say(&mut start, &["start"]).0, Some(0));
    let asked = ["status", "--wait", "20000", "a.test.mjs"];
    assert_eq!(say(&mut repo.cli(), &asked).0, Some(0));
    repo.hook("claude-code", "session-start", "SessionStart");
    // With nothing left to tell, a hook reads the store and asks no engine.
    repo.hook("claude-code", "post-tool-batch", "PostToolBatch");
    write(&repo, "throw Error('broken')");
    // The next pass over all files comes after 30 s.
    let by = Instant::now() + Duration::from_secs(20);
    loop {
        let news = repo.hook("claude-code", "post-tool-batch", "PostToolBatch");
        if news.contains("broken") {
            break;
        }
        assert!(Instant::now() < by, "no hook told it");
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[test]
fn a_start_whose_engine_ends_says_why() {
    let repo = project();
    let mut start = repo.cli();
    refuse(&mut start, libc::SYS_inotify_init1, libc::EACCES);
    let (code, text) = say(&mut start, &["start"]);
    assert_eq!(code, Some(1), "{text}");
    assert!(
        text.contains("engine stopped with an error: Permission denied"),
        "{text}"
    );
}
