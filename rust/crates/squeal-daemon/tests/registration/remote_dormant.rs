use super::*;
use std::{os::unix::fs::PermissionsExt, time::Duration};

fn listing(repo: &Repo, enabled: bool, block: bool) -> Settings {
    let mut s = remote_settings(repo, "remote");
    let file = s.home.join(".config/squeal/pools.json");
    let pools = fs::read_to_string(&file).unwrap().replace(
        "\"planning\":",
        &format!("\"environmentMode\":\"match-local\",\"listWhenDormant\":{enabled},\"planning\":"),
    );
    fs::write(file, pools).unwrap();
    let probe = s.home.join("list-node");
    fs::write(
        &probe,
        format!(
            r#"#!/bin/sh
if {{ [ "$PWD" = "$HOME/repo" ] || [ "$PWD" = "$HOME/peer" ]; }} && [ "$3" = runner-host ]; then
 echo start >> "$HOME/listed"
 if [ '{block}' = true ]; then while [ ! -f "$HOME/go" ]; do /bin/sleep .05; done; fi
fi
exec '{}' "$@"
"#,
            s.node.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&probe, fs::Permissions::from_mode(0o755)).unwrap();
    s.node = probe;
    s
}
const OK: &str = "import test from 'node:test';test('works',()=>{})";
fn count(repo: &Repo) -> i64 {
    repo.read(|tx| tx.query_row("SELECT count(*) FROM runs", [], |r| r.get(0)))
}
#[test]
#[ignore = "requires paired Node executables"]
fn stored_hit_stays_dormant() {
    let repo = Repo::live(OK, true);
    let owners = owners(&repo);
    let h = owners.start(settings(&repo.root)).unwrap();
    wait(|| count(&repo) > 0);
    assert!(!h.retire(end()).unwrap().failed);
    let n = count(&repo);
    restart::mark(&repo, "queued");
    let s = listing(&repo, true, false);
    let home = s.home.clone();
    let h = owners.start(s).unwrap();
    wait(|| home.join("listed").exists());
    wait(|| h.last().is_ok_and(|o| o.ready));
    let v = h.status(true, end()).unwrap().detail.unwrap();
    assert!(v.files[0].current, "{v:?}");
    assert_eq!(count(&repo), n);
    assert!(!home.join("entered").exists());
    assert!(v.hosts.is_empty());
    assert!(!h.retire(end()).unwrap().failed);
}
#[test]
#[ignore = "requires paired Node executables"]
fn missing_wakes_only_when_listing_enabled() {
    for enabled in [false, true] {
        let repo = Repo::live(OK, true);
        let s = listing(&repo, enabled, false);
        let home = s.home.clone();
        let h = owners(&repo).start(s).unwrap();
        wait(|| {
            h.last().is_ok() && read(&repo, &format!("remote-summary:{}", id(&repo))).is_some()
        });
        if enabled {
            wait(|| home.join("entered").exists());
        } else {
            std::thread::sleep(Duration::from_millis(450));
        }
        assert_eq!(home.join("listed").exists(), enabled);
        assert_eq!(home.join("entered").exists(), enabled);
        assert_eq!(count(&repo), 0);
        fs::write(home.join("release"), "").unwrap();
        assert!(!h.retire(end()).unwrap().failed);
    }
}
#[test]
#[ignore = "requires paired Node executables"]
fn wake_during_list_drops_the_lookup() {
    let repo = Repo::live(OK, true);
    let s = listing(&repo, true, true);
    let home = s.home.clone();
    let h = owners(&repo).start(s).unwrap();
    wait(|| home.join("listed").exists());
    put(&repo, "while-listing".into(), "free".into());
    fs::write(repo.root.join("repo.mjs"), "export default 2;").unwrap();
    wait(|| home.join("entered").exists());
    fs::write(home.join("go"), "").unwrap();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        repo.read(
            |tx| tx.query_row("SELECT count(*) FROM test_file_keys", [], |r| r
                .get::<_, i64>(0))
        ),
        0
    );
    fs::write(home.join("release"), "").unwrap();
    assert!(!h.retire(end()).unwrap().failed);
}
#[test]
#[ignore = "requires paired Node executables"]
fn linked_hit_credits_its_producer_without_another_run() {
    let repo = Repo::live(OK, true);
    let peer = repo.linked();
    let owners = owners(&repo);
    let h = owners.start(settings(&repo.root)).unwrap();
    wait(|| count(&repo) > 0);
    assert!(!h.retire(end()).unwrap().failed);
    let mut s = listing(&repo, true, false);
    let home = s.home.clone();
    s.root = peer.clone();
    let h = owners.start(s).unwrap();
    wait(|| home.join("listed").exists());
    wait(|| home.join("entered").exists() || h.last().is_ok_and(|o| o.ready));
    assert!(!home.join("entered").exists());
    let v = h.status(true, end()).unwrap().detail.unwrap();
    assert!(v.files[0].current, "{v:?}");
    assert_eq!(v.files[0].known.as_ref().unwrap().run.worktree, id(&repo));
    let other = squeal_store::layout::worktree_id_of_real_path(peer.to_str().unwrap());
    let producer:String=repo.read(|tx|tx.query_row("SELECT origin_worktree FROM known_states WHERE origin_kind='inherited' AND validity='current' AND worktree_id=?",[other],|r|r.get(0)));
    assert_eq!(producer, id(&repo));
    assert_eq!(count(&repo), 1);
    assert!(!h.retire(end()).unwrap().failed);
}
/// 032-651. Another worktree's failure is run here before it counts (001-170),
/// so it wakes the remote, also where a start only looks up.
#[test]
#[ignore = "requires paired Node executables"]
fn linked_failure_wakes_the_remote_and_is_not_taken_over() {
    let repo = Repo::live(&OK.replace("{}", "{throw Error('red')}"), true);
    let peer = repo.linked();
    let owners = owners(&repo);
    let h = owners.start(settings(&repo.root)).unwrap();
    wait(|| count(&repo) > 0);
    assert!(!h.retire(end()).unwrap().failed);
    let config = peer.join("squeal.config.json");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(
        config,
        text.replace("lookup-then-run-missing", "lookup-only"),
    )
    .unwrap();
    let mut s = listing(&repo, true, false);
    let home = s.home.clone();
    s.root = peer;
    let h = owners.start(s).unwrap();
    wait(|| home.join("entered").exists());
    let taken: i64 = repo.read(|tx| {
        tx.query_row(
            "SELECT count(*) FROM known_states WHERE origin_kind='inherited'",
            [],
            |r| r.get(0),
        )
    });
    assert_eq!(taken, 0);
    fs::write(home.join("release"), "").unwrap();
    assert!(!h.retire(end()).unwrap().failed);
}
#[test]
#[ignore = "requires paired Node executables"]
fn verified_machine_keys_lookup_only_without_a_stored_walk() {
    use squeal_remote::{
        pools::RemotePool, registry::record_verified_machine, remote_key::MachineCore,
        settings::load_remote_settings,
    };
    let repo = Repo::live(OK, false);
    let s = listing(&repo, true, false);
    let home = s.home.clone();
    let file = home.join(".config/squeal/pools.json");
    fs::write(
        &file,
        fs::read_to_string(&file)
            .unwrap()
            .replace("match-local", "remote-key"),
    )
    .unwrap();
    let env = repo.registration(&repo.root, "settings").env;
    let settings = load_remote_settings(&env);
    let (entry, stack) = settings
        .stack_for(&repo.root, &repo.root.join(".git"))
        .unwrap();
    let RemotePool::Remote(pool) = &stack.pools[0] else {
        panic!()
    };
    let machine = MachineCore {
        node_version: "v22.19.0".into(),
        platform: "darwin".into(),
        arch: "arm64".into(),
    };
    record_verified_machine(&entry, pool, &machine, 1., |k, v| put(&repo, k, v));
    let h = owners(&repo).start(s).unwrap();
    wait(|| h.last().is_ok_and(|o| o.ready));
    let check = || {
        let v = h.status(true, end()).unwrap().detail.unwrap();
        assert!(!v.files[0].current);
        assert!(!home.join("entered").exists());
        let row:(Option<String>,String)=repo.read(|tx|tx.query_row("SELECT key,descriptor FROM test_file_keys JOIN worktree_environment_hashes USING(worktree_id,project) JOIN environments USING(hash)",[],|r|Ok((r.get(0)?,r.get(1)?))));
        assert_eq!(row.0, None);
        assert!(row.1.contains("darwin"), "{row:?}");
        assert_eq!(count(&repo), 0);
    };
    check();
    fs::write(repo.root.join("README.md"), "docs only").unwrap();
    wait(|| h.last().is_ok_and(|o| o.revision > 0 && o.ready));
    check();
    fs::write(repo.root.join("peer.mjs"), "export const x=1").unwrap();
    wait(|| home.join("entered").exists());
    fs::write(home.join("release"), "").unwrap();
    assert!(!h.retire(end()).unwrap().failed);
}
#[test]
#[ignore = "requires paired Node executables"]
fn install_during_list_drops_the_lookup() {
    let repo = Repo::live(OK, true);
    let s = listing(&repo, true, true);
    let home = s.home.clone();
    let h = owners(&repo).start(s).unwrap();
    wait(|| home.join("listed").exists());
    fs::create_dir(repo.root.join("node_modules/new")).unwrap();
    fs::write(home.join("go"), "").unwrap();
    std::thread::sleep(Duration::from_millis(1100));
    assert!(!home.join("entered").exists());
    assert!(!h.last().unwrap().ready);
    assert!(!h.retire(end()).unwrap().failed);
}

#[test]
#[ignore = "requires paired Node executables"]
fn local_stack_lookup() {
    stack_lookup(false)
}
#[test]
#[ignore = "requires paired Node executables"]
fn mixed_stack_lookup() {
    stack_lookup(true)
}
fn stack_lookup(mixed: bool) {
    use squeal_json::array;
    for hit in [true, false] {
        let repo = Repo::live(OK, true);
        let owners = owners(&repo);
        if hit {
            let h = owners.start(settings(&repo.root)).unwrap();
            wait(|| count(&repo) > 0);
            assert!(!h.retire(end()).unwrap().failed);
        }
        let n = count(&repo);
        let s = listing(&repo, true, false);
        let home = s.home.clone();
        let stack = if mixed {
            array!["here", "box"]
        } else {
            array!["here"]
        };
        let config = object! {"pools"=>object!{
        "here"=>object!{"provider"=>"local","maxLeases"=>1},
        "box"=>object!{"target"=>"fake","maxLeases"=>1,"runners"=>"all","lanes"=>"all","environmentMode"=>"match-local"}},
        "repositories"=>object!{repo.root.to_str().unwrap()=>object!{"start"=>"on-demand","whenFull"=>"wait","listWhenDormant"=>true,"stack"=>stack}}};
        fs::write(
            home.join(".config/squeal/pools.json"),
            squeal_json::to_string(&config),
        )
        .unwrap();
        let h = owners.start(s).unwrap();
        wait(|| home.join("listed").exists());
        wait(|| h.last().is_ok_and(|o| o.ready && !o.running) && (hit || count(&repo) > n));
        let v = h.status(true, end()).unwrap().detail.unwrap();
        assert!(v.files[0].current, "{v:?}");
        assert_eq!(v.hosts.is_empty(), hit);
        assert_eq!(count(&repo), n + i64::from(!hit));
        assert!(!home.join("entered").exists());
        assert!(!h.retire(end()).unwrap().failed);
    }
}

#[path = "remote_restart.rs"]
mod restart;

#[path = "remote_review.rs"]
mod review;
