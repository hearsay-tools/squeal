//! 032-1264. A named status beside a remote that sleeps.
use super::*;

/// A pass of `x` from a machine that sleeps since. Its next wake lasts while
/// `held` is there.
fn slept() -> Repo {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    fs::write(repo.root.join("squeal.config.json"), r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false},"baseline":{"onStart":"lookup-only"},"runner":{"hostIdleMinutes":0},"stop":{"waitMs":0}}"#).unwrap();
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
    let (code, first) = named(&repo, "20000");
    assert_eq!(code, Some(0), "{first}");
    fs::write(repo.runtime.join("held"), "").unwrap();
    let sleep = repo.cli().args(["pools", "sleep"]).output().unwrap();
    assert!(
        sleep.status.success() && repo.runtime.join("asleep").exists(),
        "{sleep:?}"
    );
    repo
}

fn named(repo: &Repo, wait: &str) -> (Option<i32>, squeal_json::Value) {
    let args = ["status", "--json", "--wait", wait, "x.test.mjs"];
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
    let repo = slept();
    let stop = repo.cli().arg("stop").output().unwrap();
    assert!(stop.status.success(), "{stop:?}");
    let ssh = repo.runtime.join("ssh");
    let path = squeal_worktree::path_first(&ssh, std::env::var_os("PATH").as_deref()).unwrap();
    let start = repo.cli().env("PATH", path).arg("start").output().unwrap();
    assert!(start.status.success(), "{start:?}");
    assert_eq!(remote_state(&repo), "dormant");
    let before = wakes(&repo);
    let (code, selection) = named(&repo, "3000");
    assert_eq!(code, Some(3), "{selection}");
    assert_eq!(selection["reason"], "unsynced", "{selection}");
    let waits = &selection["waitsFor"];
    assert_eq!(waits["what"], "listing", "{selection}");
    let remote = waits["remote"].as_str().unwrap_or_default();
    assert!(remote.contains("command"), "{selection}");
    assert!(wakes(&repo) > before);
    // The gate asks again, and the machine is there.
    fs::remove_file(repo.runtime.join("held")).unwrap();
    let (code, selection) = named(&repo, "20000");
    assert_eq!(code, Some(0), "{selection}");
}
