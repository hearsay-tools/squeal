//! 032-1141: a request at the first listing outlives the command's wait.
use super::{Repo, repairs::until};
use std::fs;

fn listing() -> Repo {
    fixture(false)
}
fn fixture(tier: bool) -> Repo {
    let r = Repo::new();
    r.only_vitest("watch:false", "");
    r.put("squeal.config.json", r#"{"checks":[{"name":"e2e","runner":"vitest","tests":["**/*.test.mjs"],"at":"manual"}],"runner":{"tierSize":1},"baseline":{"onStart":"lookup-only"},"coverage":{"enabled":false}}"#);
    r.put("vitest.config.mjs", r#"import fs from 'node:fs';
        fs.writeFileSync('../listing','');
        const deadline = Date.now()+15000;
        while(!fs.existsSync('../ready') && Date.now()<deadline) await new Promise(r=>setTimeout(r,20));
        export default {test:{include:['*.test.mjs']}};"#);
    r.put("read.mjs", "export const n=1;");
    for name in ["x", "y"] {
        let import = if name == "x" {
            "import './read.mjs';"
        } else {
            ""
        };
        r.put(&format!("{name}.test.mjs"), &format!("{import}import {{it}} from 'vitest';import fs from 'node:fs';it('works',()=>fs.appendFileSync('../ran-{name}','1'));"));
    }
    if tier {
        for name in ["read", "z"] {
            r.put(&format!("{name}.test.mjs"), &format!("import './read.mjs';import {{it}} from 'vitest';import fs from 'node:fs';it('works',()=>fs.appendFileSync('../ran-{name}','1'));"));
        }
    }
    r.cli(&["start"], 0);
    until(|| r.root.join("../listing").exists());
    r
}
fn ran(r: &Repo, name: &str) -> usize {
    fs::read(r.root.join(format!("../ran-{name}"))).map_or(0, |s| s.len())
}
fn deadline(args: &[&str], y: usize) {
    let r = listing();
    let answer = r.cli(args, 3);
    r.put("../ready", "");
    assert!(
        answer.contains("request ") && answer.contains("listed"),
        "{answer}"
    );
    until(|| ran(&r, "x") == 1 && ran(&r, "y") == y);
    r.wait_for_status();
    assert_eq!((ran(&r, "x"), ran(&r, "y")), (1, y));
}
#[test]
#[ignore = "requires pnpm install"]
fn group() {
    deadline(&["run", "e2e", "--wait", "600"], 1);
}
#[test]
#[ignore = "requires pnpm install"]
fn all() {
    deadline(&["run", "--all", "--force", "--wait", "600"], 1);
}
#[test]
#[ignore = "requires pnpm install"]
fn path() {
    deadline(&["run", "e2e", "x.test.mjs", "--wait", "600"], 0);
}

#[test]
#[ignore = "requires pnpm install"]
fn source() {
    deadline(&["run", "e2e", "read.mjs", "--wait", "600"], 0);
}
#[test]
#[ignore = "requires pnpm install"]
fn interrupted() {
    let r = listing();
    let mut child = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .args(["run", "e2e", "--wait", "15000"])
        .spawn()
        .unwrap();
    std::thread::sleep(std::time::Duration::from_secs(1));
    assert!(
        r.cmd("kill")
            .args(["-INT", &child.id().to_string()])
            .status()
            .unwrap()
            .success()
    );
    assert!(child.wait().unwrap().code().is_none());
    r.put("../ready", "");
    until(|| ran(&r, "x") == 1 && ran(&r, "y") == 1);
}
#[test]
#[ignore = "requires pnpm install"]
fn no_replay_after_stop() {
    let r = listing();
    assert!(r.cli(&["run", "e2e", "--wait=600"], 3).contains("request "));
    let mut child = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .args(["stop", "--until-start"])
        .spawn()
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(600));
    r.put("../ready", "");
    assert!(child.wait().unwrap().success());
    r.cli(&["start"], 0);
    r.wait_for_status();
    std::thread::sleep(std::time::Duration::from_secs(3));
    assert_eq!((ran(&r, "x"), ran(&r, "y")), (0, 0));
}
#[test]
#[ignore = "requires pnpm install"]
fn waiting_client_does_not_leave_a_second_forced_run() {
    let r = listing();
    let mut child = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .args(["run", "--all", "--force", "--wait=12000"])
        .spawn()
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(600));
    r.put("../ready", "");
    assert!(child.wait().unwrap().success());
    std::thread::sleep(std::time::Duration::from_secs(3));
    assert_eq!((ran(&r, "x"), ran(&r, "y")), (1, 1));
}

#[test]
#[ignore = "requires pnpm install"]
fn source_cut_keeps_its_namesake_and_one_tier() {
    let r = fixture(true);
    assert!(
        r.cli(&["run", "e2e", "read.mjs", "--wait=600"], 3)
            .contains("request ")
    );
    r.put("../ready", "");
    until(|| ran(&r, "read") == 1 && ran(&r, "x") == 1);
    r.wait_for_status();
    assert_eq!(["read", "x", "y", "z"].map(|n| ran(&r, n)), [1, 1, 0, 0]);
}
