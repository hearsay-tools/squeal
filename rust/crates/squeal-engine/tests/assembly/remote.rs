use super::*;
use std::sync::Arc;

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn routed_local_plan_falls_back_without_accepting_false_remote_provenance() {
    let t = Scratch::new("routed");
    let mut e = offline(&t, "local");
    assert!(e.remote().unwrap().dormant());
    e.wake_remote(true).unwrap();
    let report = result(&mut e, 0);
    assert_eq!(report.files[0].decision, Decision::Accepted);
    assert_eq!(report.files[0].remote, None);
    e.shutdown().unwrap();
}
pub(super) fn offline(t: &Scratch, when_lost: &str) -> WorktreeEngine {
    fs::create_dir_all(t.0.join(".config/squeal")).unwrap();
    let settings = object! {"repositories"=>object!{t.0.join("repo").to_str().unwrap()=>object!{
        "target"=>"fake", "runners"=>array!["node-test"], "lanes"=>"all", "start"=>"on-demand", "planning"=>"local", "whenLost"=>when_lost, "diskCheck"=>object!{"enabled"=>false}
    }}};
    fs::write(
        t.0.join(".config/squeal/pools.json"),
        squeal_json::to_string(&settings),
    )
    .unwrap();
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    e.configure_remote(|o| {
        o.start_host = Arc::new(|_| Err("offline".into()));
        o.log = Arc::new(|s| eprintln!("{s}"));
    })
    .unwrap();
    e
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn unreachable_without_fallback_is_an_unknown_even_for_a_first_run() {
    let t = Scratch::new("unreachable");
    let mut e = offline(&t, "not-run");
    let b = result(&mut e, 0);
    assert_eq!(b.files[0].decision, Decision::Unknown, "{b:?}");
    assert_eq!(b.files[0].states[0].outcome, Outcome::Unknown);
    assert!(!e.status().files[0].current);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn routed_remote_planning_runs_the_bundle_in_an_isolated_tree() {
    let t = Scratch::new("there");
    t.write("squeal.config.json", r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"inputs":["data.txt"],"runtimeFiles":[{"project":"app","tests":["a.test.mjs"],"paths":["made"],"createdByRun":true}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    t.write("data.txt", "ok");
    t.write("a.test.mjs", "import test from 'node:test';import fs from 'node:fs';test('works',()=>fs.writeFileSync('made',fs.readFileSync('data.txt')));");
    let mut e = loopback(&t, "node-test", "remote");
    let b = result(&mut e, 0);
    assert_eq!(b.files[0].decision, Decision::Accepted, "{b:?}");
    assert_eq!(b.files[0].remote.as_deref(), Some("fake"));
    assert!(e.status().files[0].current);
    assert!(!t.0.join("repo/made").exists());
    assert_eq!(b.files[0].states[0].outcome, Outcome::Pass);
    e.shutdown().unwrap();
}
#[path = "remote/routing.rs"]
mod routing;

/// A `frames.sed` beside the repository edits what the real guest host sends. A
/// `guest-head` there is what the `HEAD` of a repository on the guest says,
/// `guest-config` its settings, and `guest-ref` the commit of the branch `one`.
pub(super) fn loopback(t: &Scratch, runner: &str, planning: &str) -> WorktreeEngine {
    loopback_with(t, runner, planning, Seed::default())
}
pub(super) fn loopback_with(
    t: &Scratch,
    runner: &str,
    planning: &str,
    seed: Seed,
) -> WorktreeEngine {
    let settings = object! {"repositories"=>object!{t.0.join("repo").to_str().unwrap()=>object!{
        "target"=>"fake", "runners"=>array![runner], "lanes"=>"all", "start"=>"on-demand", "planning"=>planning, "environmentMode"=>"remote-key", "whenLost"=>"not-run", "diskCheck"=>object!{"enabled"=>false}
    }}};
    loopback_pool(t, seed, settings)
}

/// The machine is lost once there is a file `lost`. The clock of its pauses is ahead
/// by the milliseconds in a file `ahead`.
pub(super) fn loopback_pool(
    t: &Scratch,
    seed: Seed,
    settings: squeal_json::Value,
) -> WorktreeEngine {
    use std::{io::Write, process::Stdio};
    let ssh = t.0.join("ssh");
    let _ = fs::remove_file(&ssh);
    let mut child = Command::new("/bin/sh")
        .args(["-c", r#"cat > "$1" && chmod 755 "$1""#, "script"])
        .arg(&ssh)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(
            br##"#!/bin/sh
set -eu
PATH="$PATH:/usr/bin:/bin"
[ ! -f "${0%/*}/lost" ] || exit 255
HOME="${0%/*}/there"
export HOME
mkdir -p "$HOME"
cd "$HOME"
for cmd; do :; done
case "$cmd" in *" runner-host "*)
  echo start >> "$HOME/../starts"
  if [ -f "$HOME/../guest-head" ]; then
    tree=$(printf '%s' "$cmd" | tr -d "'" | sed -n 's/.* runner-host \([^ ]*\) .*/\1/p')
    echo "$tree" > "$HOME/../guest-tree"
    mkdir -p "$tree/.git"
    cp "$HOME/../guest-head" "$tree/.git/HEAD"
    [ ! -f "$HOME/../guest-config" ] || cp "$HOME/../guest-config" "$tree/.git/config"
    if [ -f "$HOME/../guest-ref" ]; then
      mkdir -p "$tree/.git/refs/heads"
      cp "$HOME/../guest-ref" "$tree/.git/refs/heads/one"
    fi
  fi;;
esac
[ -f "$HOME/../frames.sed" ] || exec sh -c "$cmd"
sh -c "$cmd" | LC_ALL=C sed -u -f "$HOME/../frames.sed"
"##,
        )
        .unwrap();
    assert!(child.wait().unwrap().success());
    fs::create_dir_all(t.0.join(".config/squeal")).unwrap();
    fs::write(
        t.0.join(".config/squeal/pools.json"),
        squeal_json::to_string(&settings),
    )
    .unwrap();
    let mut e = WorktreeEngine::start(t.reg(), seed, 0).unwrap();
    e.configure_remote(|o| {
        o.start_host = Arc::new(move |mut opts| {
            opts.launch.target.ssh = Some(ssh.clone());
            opts.launch.places.node = "node".into();
            squeal_remote::connect::start_remote_host(opts)
        });
        let ahead = t.0.join("ahead");
        let wall = o.now.clone();
        o.now = Arc::new(move || {
            let ahead = fs::read_to_string(&ahead).ok();
            wall() + ahead.map_or(0, |ms| ms.parse::<i64>().unwrap())
        });
        let home = t.0.clone();
        o.log = Arc::new(move |s| {
            eprintln!("{s}");
            let hold = home.join("hold-export");
            if s.contains(": tree of ") && hold.exists() {
                fs::write(home.join("exported"), "").unwrap();
                until(|| !hold.exists());
            }
        });
    })
    .unwrap();
    e
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn live_pytest_peer_withdraws_before_quiet_when_only_its_install_changes() {
    let peer = Scratch::new("venv");
    crate::python::python(&peer);
    let site = crate::python::site(&peer);
    let install = |version: &str| {
        let dist = site.join(format!("demo-{version}.dist-info"));
        fs::create_dir(&dist).unwrap();
        fs::write(
            dist.join("METADATA"),
            format!("Name: demo\nVersion: {version}\n"),
        )
        .unwrap();
        dist
    };
    let original = install("1");
    let t = Scratch::new("live");
    let python = peer.0.join("repo/.venv/bin/python");
    let config = object! {"pytest"=>array![object!{"name"=>"py","python"=>python.to_str().unwrap(),"include"=>array!["test_sample.py"]}],"baseline"=>object!{"onStart"=>"lookup-then-run-missing"}};
    t.write("squeal.config.json", &squeal_json::to_string(&config));
    t.write("test_sample.py", "from importlib.metadata import version\ndef test_sample(): assert version('demo') == '1'\n");
    let mut e = loopback(&t, "pytest", "remote");
    let before = result(&mut e, 0);
    assert_eq!(before.files[0].decision, Decision::Accepted);
    assert_eq!(before.files[0].remote.as_deref(), Some("fake"));
    assert_eq!(before.files[0].states[0].outcome, Outcome::Pass);
    assert!(e.confirm_inputs(1001).unwrap());
    fs::remove_dir_all(original).unwrap();
    install("2");
    assert!(!e.confirm_inputs(1002).unwrap());
    assert!(!e.status().files[0].current);
    assert!(!e.control().ready);
    let after = result(&mut e, 30_000);
    assert_ne!(before.files[0].key, after.files[0].key);
    assert_eq!(after.files[0].decision, Decision::Accepted);
    assert_eq!(after.files[0].remote.as_deref(), Some("fake"));
    assert_eq!(after.files[0].states[0].outcome, Outcome::Fail);
    e.shutdown().unwrap();
}

fn on_demand(t: &Scratch, seed: Seed) -> WorktreeEngine {
    let root = t.0.join("repo");
    let pool = object! {"target"=>"fake","maxLeases"=>1,"runners"=>array!["node-test"],"lanes"=>"all","planning"=>"remote","environmentMode"=>"remote-key","whenLost"=>"not-run","diskCheck"=>object!{"enabled"=>false}};
    let entry = object! {"stack"=>array!["box"],"start"=>"on-demand","whenFull"=>"wait"};
    let settings = object! {"repositories"=>object!{root.to_str().unwrap()=>entry},"pools"=>object!{"box"=>pool}};
    loopback_pool(t, seed, settings)
}

// 032-1108. Stop the owner before it takes the prepared host. The pool binds
// only after the guest has received its tree. No watch delivery is needed.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn edits_between_export_and_first_discovery_reach_the_guest() {
    use squeal_remote::pool_router::WalkCut;
    for (edit, expected) in [
        ("add", "added,old,seed: old"),
        ("change", "old,seed: new"),
        ("delete", "seed: old"),
        ("rename", "renamed,seed: old"),
        ("link", "old,seed: gone"),
        ("executable", "old,seed: old+x"),
        ("mixed", "added,seed: new"),
        ("first", "added,seed: new"),
        ("ignored", "old,seed: new"),
        ("branch", "added,seed: new"),
    ] {
        let t = Scratch::new("export");
        let root = t.0.join("repo");
        fs::create_dir(root.join("data")).unwrap();
        t.write("data/old", "gone");
        t.write("data/seed", "old");
        t.write(
            "a.test.mjs",
            &r#"import test from 'node:test';import fs from 'node:fs';
test('export',()=>{
  const names=fs.readdirSync('data').sort().join(',');
  const seed=fs.readFileSync('data/seed','utf8')+(fs.statSync('data/seed').mode & 0o111 ? '+x' : '');
  if(`${names}: ${seed}`!=='EXPECTED')throw Error(`${names}: ${seed}`);
});"#
                .replace("EXPECTED", expected),
        );
        scratch::git(&t, &["add", "."]);
        let mixed = || {
            t.write("data/added", "added");
            t.write("data/seed", "new");
            fs::remove_file(root.join("data/old")).unwrap();
        };
        if edit == "ignored" {
            // The sync carries tracked files even under an ignore rule.
            t.write(".gitignore", "data/\n");
        }
        if edit == "branch" {
            let commit = || {
                scratch::git(
                    &t,
                    &[
                        "-c",
                        "user.name=test",
                        "-c",
                        "user.email=test@example.org",
                        "commit",
                        "-qm",
                        "tree",
                    ],
                )
            };
            commit();
            scratch::git(&t, &["switch", "-qc", "other"]);
            mixed();
            scratch::git(&t, &["add", "-A"]);
            commit();
            scratch::git(&t, &["switch", "-q", "-"]);
        }
        let first = edit == "first";
        let seed = if first {
            Seed::default()
        } else {
            let mut original = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
            pump(&mut original, 0);
            let seed = owed::seed_of(&original, false);
            original.shutdown().unwrap();
            seed
        };
        let mut e = on_demand(&t, seed);
        if !first {
            pump(&mut e, 0);
            assert!(e.ledger().head().is_some());
        }
        e.admit_remote_wake();
        let remote = e.remote().unwrap();
        assert!(
            matches!(remote.settled_cut(), Some(WalkCut::Bound)),
            "{}",
            remote.summary()
        );
        match edit {
            "add" => t.write("data/added", "added"),
            "change" => t.write("data/seed", "new"),
            "delete" => fs::remove_file(root.join("data/old")).unwrap(),
            "link" => {
                fs::remove_file(root.join("data/seed")).unwrap();
                std::os::unix::fs::symlink("old", root.join("data/seed")).unwrap();
            }
            "executable" => {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(root.join("data/seed"), fs::Permissions::from_mode(0o755))
                    .unwrap();
            }
            "rename" => fs::rename(root.join("data/old"), root.join("data/renamed")).unwrap(),
            "ignored" => {
                t.write("data/ignored", "not carried");
                t.write("data/seed", "new");
            }
            "branch" => scratch::git(&t, &["switch", "-q", "other"]),
            _ => mixed(),
        }
        e.reconcile();
        let batch = result(&mut e, 0);
        let f = &batch.files[0];
        assert_eq!(f.remote.as_deref(), Some("fake"));
        assert_eq!(f.decision, Decision::Accepted, "{batch:?}");
        assert_eq!(f.states[0].outcome, Outcome::Pass, "{edit} {batch:?}");
        e.shutdown().unwrap();
    }
}
