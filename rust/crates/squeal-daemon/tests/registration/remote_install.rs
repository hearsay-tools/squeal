//! The tests run on another machine, and the packages are not here yet.
use super::*;
use std::time::{Duration, Instant};

/// A lane that the machine's comparison refused tries again after this long.
/// Packages that come meanwhile do not end the pause, also in 0.1.812 (032-1400).
const PAUSE: Duration = Duration::from_secs(30);
/// For the run itself, on a busy computer.
const MARGIN: Duration = Duration::from_secs(15);

/// Whether the packages come after the machine was compared with this computer,
/// which has none then. Without it, either can be first.
fn packages_come(after_the_refusal: bool) {
    let (repo, settings) = remote_fixture::fixture("not-run", false, "remote");
    fs::write(
        repo.root.join("package.json"),
        r#"{"dependencies":{"example":"2"}}"#,
    )
    .unwrap();
    // An eager transport may connect before the scheduler, also in stable.
    // Observe the runner protocol, not the presence of the SSH process.
    let calls = settings.home.join("calls");
    let lock = repo.root.join("node_modules/.package-lock.json");
    fs::write(&lock, "{}").unwrap();
    let fingerprint = squeal_remote::blob_cache::installed_fingerprint(&repo.root).unwrap();
    fs::remove_file(&lock).unwrap();
    let peer = object! {
        "trace"=>true, "files"=>squeal_json::array!["x.test.mjs","y.test.mjs"],
        "core"=>object!{"platform"=>remote_fixture::PEER,"installedDependencies"=>fingerprint}
    };
    fs::write(
        settings.home.join("peer.json"),
        squeal_json::to_string(&peer),
    )
    .unwrap();
    let pool = owners(&repo);
    let h = pool.start(settings).unwrap();
    let first = h.refresh(true, end()).unwrap();
    assert!(first.observation.awaiting_install);
    assert_eq!(first.observation.hosts, 0);
    let trace = || fs::read_to_string(&calls).unwrap_or_default();
    wait(|| trace().contains("start node-test"));
    if after_the_refusal {
        // Only a refused connection is closed here.
        wait(|| trace().contains("there close"));
    }
    assert!(h.refresh(true, end()).unwrap().observation.awaiting_install);
    assert!(!trace().contains("testFiles"));
    assert!(!trace().contains("run "));
    fs::write(lock, "{}").unwrap();
    crate::poll::until(Instant::now() + PAUSE + MARGIN, 20, || {
        trace().contains("there run")
    });
    let connections = trace().matches("start node-test").count();
    assert!(connections <= 2, "{connections}");
    if after_the_refusal {
        assert_eq!(connections, 2);
    }
    assert!(!h.retire(end()).unwrap().failed);
}

#[test]
#[ignore = "requires paired Node executables"]
fn no_install_blocks_remote_only_discovery_and_runs_until_install() {
    packages_come(false);
}

#[test]
#[ignore = "requires paired Node executables"]
fn packages_that_come_after_the_refusal_bring_the_run_without_an_edit() {
    packages_come(true);
}
