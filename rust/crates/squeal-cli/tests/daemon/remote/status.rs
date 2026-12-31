//! 032-1264. A named status beside a remote that sleeps. What is published is
//! compared with the disk, as for a hook, and no machine has to wake for it.
use super::*;

/// A pass of `x` from a machine that sleeps since. Its next wake lasts while
/// `held` is there. `rests`: the worktree closes its hosts after a minute without
/// work, and has a Vitest that runs here.
fn slept(rests: bool) -> Repo {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    let mut minutes = "0";
    if rests {
        minutes = "1";
        fs::write(repo.root.join(".gitignore"), "node_modules\n").unwrap();
        fs::write(repo.root.join("package.json"), r#"{"type":"module"}"#).unwrap();
        let vitest = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest");
        std::os::unix::fs::symlink(vitest, repo.root.join("node_modules/vitest")).unwrap();
        for (name, text) in [
            (
                "y.test.mjs",
                "import test from 'node:test'; test('y',()=>{});",
            ),
            ("v.spec.mjs", "import {it} from 'vitest'; it('v',()=>{});"),
            (
                "vitest.config.mjs",
                "export default {test:{include:['*.spec.mjs']}};",
            ),
        ] {
            fs::write(repo.root.join(name), text).unwrap();
        }
        commit(&repo, ".");
    }
    fs::write(repo.root.join("squeal.config.json"), r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false},"baseline":{"onStart":"lookup-only"},"runner":{"hostIdleMinutes":MINUTES},"stop":{"waitMs":0}}"#.replace("MINUTES", minutes)).unwrap();
    commit(&repo, "squeal.config.json");
    let path = configure(&repo.root, &repo.runtime, "remote");
    let wake = r#"echo wake >> "$HOME/wakes"; while [ -f "$HOME/held" ]; do /bin/sleep 0.05; done; echo '{"v":1,"id":"box","destination":"fake","sleepOnIdle":true}'"#;
    let remote = object! {
        "provider"=>"command", "providerConfig"=>object!{
            "acquire"=>array!["/bin/sh","-c",wake],"wake"=>array!["/bin/sh","-c",wake],
            "sleep"=>array!["/bin/sh","-c","touch \"$HOME/asleep\""]
        },
        "start"=>"on-demand", "runners"=>array!["node-test"], "lanes"=>"all",
        "planning"=>"remote", "whenLost"=>"not-run", "diskCheck"=>object!{"enabled"=>false}
    };
    let settings = object! {"repositories"=>object!{repo.root.to_str().unwrap()=>remote}};
    let pools = repo.runtime.join(".config/squeal/pools.json");
    fs::write(pools, to_string(&settings)).unwrap();
    let start = repo.cli().env("PATH", &path).arg("start").output().unwrap();
    assert!(start.status.success(), "{start:?}");
    let (code, first) = named(&repo, Some("20000"), "x.test.mjs");
    assert_eq!(code, Some(0), "{first}");
    if rests {
        let (code, here) = named(&repo, Some("20000"), "v.spec.mjs");
        assert_eq!(code, Some(0), "{here}");
    }
    fs::write(repo.runtime.join("held"), "").unwrap();
    let sleep = repo.cli().args(["pools", "sleep"]).output().unwrap();
    assert!(
        sleep.status.success() && repo.runtime.join("asleep").exists(),
        "{sleep:?}"
    );
    repo
}

fn named(repo: &Repo, wait: Option<&str>, path: &str) -> (Option<i32>, squeal_json::Value) {
    let mut args = vec!["status", "--json"];
    args.extend(wait.iter().flat_map(|ms| ["--wait", ms]));
    args.push(path);
    let out = repo.cli().args(args).output().unwrap();
    let text = std::str::from_utf8(&out.stdout).unwrap();
    let v = squeal_json::parse(text).unwrap();
    (out.status.code(), v["selection"].clone())
}

fn wakes(repo: &Repo) -> usize {
    let text = fs::read_to_string(repo.runtime.join("wakes")).unwrap();
    text.lines().count()
}

/// After a start no runner has checked the list, so the machine has
/// to wake. A wait that ends before that says so.
#[test]
fn a_named_wait_after_a_start_names_the_remote_that_it_waits_for() {
    let repo = slept(false);
    let stop = repo.cli().arg("stop").output().unwrap();
    assert!(stop.status.success(), "{stop:?}");
    let ssh = repo.runtime.join("ssh");
    let path = squeal_worktree::path_first(&ssh, std::env::var_os("PATH").as_deref()).unwrap();
    let start = repo.cli().env("PATH", path).arg("start").output().unwrap();
    assert!(start.status.success(), "{start:?}");
    assert_eq!(remote_state(&repo), "dormant");
    let before = wakes(&repo);
    let (code, selection) = named(&repo, Some("3000"), "x.test.mjs");
    assert_eq!(code, Some(3), "{selection}");
    assert_eq!(selection["reason"], "unsynced", "{selection}");
    let waits = &selection["waitsFor"];
    assert_eq!(waits["what"], "listing", "{selection}");
    let remote = waits["remote"].as_str().unwrap_or_default();
    assert!(remote.contains("command"), "{selection}");
    assert!(wakes(&repo) > before);
    // The gate asks again, and the machine is there.
    fs::remove_file(repo.runtime.join("held")).unwrap();
    let (code, selection) = named(&repo, Some("20000"), "x.test.mjs");
    assert_eq!(code, Some(0), "{selection}");
}

/// Its hosts are closed after a minute without work. Elsewhere than on Linux a
/// status lists first, because nothing says which program a host runs.
#[cfg(target_os = "linux")]
#[test]
#[ignore = "waits a minute until the worktree rests"]
fn a_named_status_at_rest_confirms_a_pass_and_wakes_no_machine() {
    let repo = slept(true);
    std::thread::sleep(Duration::from_secs(65));
    let before = wakes(&repo);
    for wait in [None, Some("8000"), None] {
        for path in ["x.test.mjs", "v.spec.mjs"] {
            let (code, selection) = named(&repo, wait, path);
            assert_eq!(code, Some(0), "{wait:?}: {selection}");
            assert_eq!(wakes(&repo), before, "{wait:?} woke the machine");
        }
    }
    // Another test has no result yet. Only a run gives it one.
    let (code, selection) = named(&repo, None, "y.test.mjs");
    assert_eq!(code, Some(3), "{selection}");
    assert_eq!(selection["reason"], "not-current", "{selection}");
    fs::remove_file(repo.runtime.join("held")).unwrap();
    let (code, selection) = named(&repo, Some("20000"), "y.test.mjs");
    assert_eq!(code, Some(0), "{selection}");
    assert!(wakes(&repo) > before);
}
