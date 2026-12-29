//! 019 D6: waiting is not permission to run a check before its moment.
use super::{Repo, queue::hook};
use std::fs;

fn fixture(config: &str) -> Repo {
    let r = Repo::new();
    fs::write(r.root.join("squeal.config.json"), config).unwrap();
    r.run(&["start"], 0);
    r.status(&["--wait=10000", "x.test.mjs"], 0);
    hook(&r, "a", "session-start", "SessionStart");
    hook(&r, "a", "user-prompt-submit", "UserPromptSubmit");
    fs::write(r.root.join("left.test.mjs"), "import {writeFileSync} from 'node:fs'; writeFileSync(new URL('../ran', import.meta.url), 'ran');\n").unwrap();
    r
}

#[test]
fn a_manual_group_is_left_out_of_a_mixed_verdict_but_can_be_run() {
    let r = fixture(
        r#"{"coverage":{"enabled":false},"nodeTest":[{"name":"app","include":["*.test.mjs"]}],"checks":[{"name":"suite","runner":"nodeTest","at":"manual","tests":["left.test.mjs"]}]}"#,
    );
    let v = r.status(&["--wait=10000", "x.test.mjs", "left.test.mjs"], 0);
    let wait = &v["wait"];
    assert!(!r.home.join("ran").exists(), "{wait}");
    assert_eq!(wait["verdict"]["testFiles"], 1);
    assert_eq!(wait["leftForPause"][0]["path"], "left.test.mjs");
    assert_eq!(wait["testFiles"][1]["state"], "pending");
    assert_eq!(wait["testFiles"][1]["command"], "squeal run suite");
    let text = r.run(&["status", "--wait=5000", "left.test.mjs"], 3);
    assert!(
        text.contains("run suite left.test.mjs --wait 60000"),
        "{text}"
    );
    let focused = r.status(&["--wait=5000", "--check", "one", "left.test.mjs"], 3);
    assert_eq!(focused["wait"]["reason"], "paused", "{focused}");
    assert!(!r.home.join("ran").exists());
    fs::write(r.root.join("x.test.mjs"), "throw Error('failed')\n").unwrap();
    let failed = r.status(&["--wait=10000", "."], 1);
    assert_eq!(failed["wait"]["verdict"]["testFiles"], 1);
    assert_eq!(failed["wait"]["leftForPause"][0]["path"], "left.test.mjs");
    assert!(!r.home.join("ran").exists());
    r.run(&["run", "suite", "left.test.mjs", "--wait=10000"], 0);
    assert!(r.home.join("ran").exists());
    assert_eq!(
        r.status(&["--wait=5000", "left.test.mjs"], 0)["wait"]["result"],
        "pass"
    );
}

#[test]
fn no_named_wait_opens_a_moment_during_a_turn() {
    for moment in ["pause", "commit", "stop", "idle"] {
        let config = if moment == "idle" {
            r#"{"coverage":{"enabled":false},"nodeTest":[{"name":"app","include":["x.test.mjs"]},{"name":"later","include":["left.test.mjs"],"slow":true}],"slow":{"trigger":"idle"}}"#.to_owned()
        } else {
            r#"{"coverage":{"enabled":false},"nodeTest":[{"name":"app","include":["*.test.mjs"]}],"checks":[{"name":"suite","runner":"nodeTest","at":"MOMENT","tests":["left.test.mjs"]}]}"#.replace("MOMENT", moment)
        };
        let r = fixture(&config);
        let v = r.status(&["--wait=5000", "left.test.mjs"], 3);
        let wait = &v["wait"];
        assert_eq!(wait["outcome"], "slow", "{moment} {wait}");
        assert_eq!(wait["reason"], "paused");
        assert_eq!(wait["leftForPause"][0]["path"], "left.test.mjs");
        assert_eq!(wait["verdict"]["testFiles"], 0);
        let cmd = if moment == "idle" {
            "squeal run --slow"
        } else {
            "squeal run suite"
        };
        assert_eq!(wait["testFiles"][0]["command"], cmd, "{moment} {wait}");
        assert!(!r.home.join("ran").exists(), "{moment} {wait}");
    }
}

#[test]
fn a_manual_file_with_no_run_yet_is_not_a_retry_candidate() {
    let r = Repo::new();
    fs::write(r.root.join("squeal.config.json"), r#"{"coverage":{"enabled":false},"nodeTest":[{"name":"app","include":["*.test.mjs"]}],"checks":[{"name":"suite","runner":"nodeTest","at":"manual"}]}"#).unwrap();
    r.run(&["start"], 0);
    let v = r.status(&["--wait=10000", "x.test.mjs"], 3);
    let wait = &v["wait"];
    assert!(wait["asked"].is_null(), "{wait}");
    assert_eq!(wait["outcome"], "slow");
    assert_eq!(wait["leftForPause"][0]["path"], "x.test.mjs");
    assert_eq!(wait["testFiles"][0]["state"], "pending");
}
