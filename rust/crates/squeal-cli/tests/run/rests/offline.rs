//! 032-1415. A global setup fails for a reason outside the worktree, so no edit
//! tells that it works again. Who asks for tests gets one start of it.
use super::{Repo, until};
use std::fs;

const FILES: usize = 12;

fn fixture(config: &str) -> Repo {
    let r = Repo::new();
    r.only_vitest("cache:false,globalSetup:['./setup.mjs']", "");
    let base = r#""baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}"#;
    r.put("squeal.config.json", &format!("{{{config}{base}}}"));
    r.put(
        "setup.mjs",
        "import fs from 'node:fs';export default function(){\
        fs.appendFileSync('../starts','x');\
        if(fs.existsSync('../offline'))throw Error('the database is away')}",
    );
    r.put("core.mjs", "export const a=1;");
    for n in 0..FILES {
        let test = format!("import {{it}} from 'vitest';import './core.mjs';it('t{n}',()=>{{}});");
        r.put(&format!("t{n}.test.mjs"), &test);
    }
    r
}
fn starts(r: &Repo) -> usize {
    fs::read_to_string(r.root.join("../starts")).map_or(0, |s| s.len())
}
fn current(r: &Repo) -> bool {
    !r.cli(&["status"], 0).contains("not current:")
}
/// The database goes away, and the daemon finds that out with one start.
fn fails_alone(r: &Repo) {
    fs::write(r.root.join("../offline"), "").unwrap();
    let before = starts(r);
    r.cli(&["start"], 0);
    until(|| starts(r) == before + 1 && r.cli(&["status"], 0).contains("FAIL  setup.mjs"));
}
fn rest() {
    std::thread::sleep(std::time::Duration::from_secs(1));
}

/// One start while the reason is there, then an end. One more when it is gone.
#[track_caller]
fn asks(r: &Repo, args: &[&str]) {
    let args = [args, &["--wait", "20000"]].concat();
    let before = starts(r);
    let text = r.cli(&args, 3);
    rest();
    assert_eq!(starts(r), before + 1, "{args:?}: {text}");
    fs::remove_file(r.root.join("../offline")).unwrap();
    let text = r.cli(&args, 0);
    assert!(starts(r) > before + 1, "{args:?}: {text}");
    // And what else waited for the setup comes back by itself.
    until(|| current(r));
    assert!(!r.cli(&["status"], 0).contains("FAIL"));
    r.stop();
}

#[test]
#[ignore = "requires pnpm install"]
fn who_asks_gets_a_start_of_a_setup_that_failed() {
    for args in [
        &["run", "--all"][..],
        &["run", "--all", "--force"],
        &["run", "--fast"],
        &["status", "t3.test.mjs"],
    ] {
        let r = fixture("");
        fails_alone(&r);
        asks(&r, args);
    }
    for args in [
        &["run", "suite"][..],
        &["run", "suite", "t3.test.mjs"],
        &["run", "--all"],
    ] {
        let r = fixture(r#""checks":[{"name":"suite","runner":"vitest","at":"edit"}],"#);
        fails_alone(&r);
        asks(&r, args);
    }
}

#[test]
#[ignore = "requires pnpm install"]
fn who_asks_gets_a_start_also_for_files_that_passed_before() {
    for args in [&["run", "--all"][..], &["status", "t3.test.mjs"]] {
        let r = fixture("");
        r.cli(&["start"], 0);
        r.cli(&["run", "--all", "--wait", "40000"], 0);
        r.cli(&["stop"], 0);
        r.put("core.mjs", "export const a=2;");
        fails_alone(&r);
        asks(&r, args);
    }
}

/// It has no `--wait`: it waits by itself, and its exit code is of the request.
#[test]
#[ignore = "requires pnpm install"]
fn each_retry_gets_a_start_of_a_setup_that_failed() {
    let r = fixture("");
    fails_alone(&r);
    for n in 2..4 {
        r.cli(&["retry", "t3.test.mjs"], 0);
        until(|| starts(&r) == n);
        rest();
        assert_eq!((starts(&r), current(&r)), (n, false));
    }
    fs::remove_file(r.root.join("../offline")).unwrap();
    r.cli(&["retry", "t3.test.mjs"], 0);
    until(|| current(&r));
    r.stop();
}

/// The passes are still those of the present files, so nothing has to run. The
/// answer comes at once, and it says that the setup failed.
#[test]
#[ignore = "requires pnpm install"]
fn a_forced_run_that_did_not_start_takes_no_pass_away() {
    let r = fixture(r#""checks":[{"name":"suite","runner":"vitest","at":"edit"}],"#);
    r.cli(&["start"], 0);
    r.cli(&["run", "--all", "--wait", "40000"], 0);
    fs::write(r.root.join("../offline"), "").unwrap();
    r.cli(&["run", "--all", "--force", "--wait", "20000"], 3);
    let before = starts(&r);
    for path in ["t3.test.mjs", "core.mjs", "."] {
        let at = std::time::Instant::now();
        let text = r.cli(&["status", "--wait", "8000", path], 1);
        assert!(at.elapsed().as_secs() < 5, "{path}: {text}");
        assert!(text.contains("the database is away"), "{path}: {text}");
    }
    for args in [&["run", "--all"][..], &["run", "suite"]] {
        let text = r.cli(&[args, &["--wait", "8000"]].concat(), 1);
        assert!(
            text.contains("1 known failure: 1 global setup"),
            "{args:?}: {text}"
        );
    }
    assert_eq!(starts(&r), before);
    fs::remove_file(r.root.join("../offline")).unwrap();
    r.cli(&["run", "--all", "--force", "--wait", "20000"], 0);
    r.stop();
}
