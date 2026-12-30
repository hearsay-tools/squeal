//! 032-554. What one publication costs with many test files over the same
//! modules, in two linked worktrees. A measurement, not a limit. Run it alone:
//!
//! cargo test --release -p squeal-daemon --features dev-harness \
//!   --test store_and_engine journal::cost -- --ignored --nocapture
use super::fixture::*;
use squeal_daemon::journal::{Journal, Progress};
use squeal_engine::assembly::Write;
use std::{
    fs,
    path::Path,
    thread,
    time::{Duration, Instant},
};

fn size(name: &str, default: usize) -> usize {
    std::env::var(name).map_or(default, |v| v.parse().unwrap())
}

/// CPU milliseconds of the thread with this name, or of this one.
fn cpu(name: Option<&str>) -> f64 {
    let stat = |dir: &Path| {
        let text = fs::read_to_string(dir.join("schedstat")).unwrap();
        text.split(' ').next().unwrap().parse::<f64>().unwrap() / 1e6
    };
    let Some(name) = name else {
        return stat(Path::new("/proc/thread-self"));
    };
    fs::read_dir("/proc/self/task")
        .unwrap()
        .map(|d| d.unwrap().path())
        .filter(|d| fs::read_to_string(d.join("comm")).is_ok_and(|c| c.trim() == name))
        .map(|d| stat(&d))
        .sum()
}

fn status(field: &str) -> u64 {
    let text = fs::read_to_string("/proc/self/status").unwrap();
    let line = text.lines().find(|l| l.starts_with(field)).unwrap();
    line.split_whitespace()
        .nth(1)
        .unwrap()
        .parse::<u64>()
        .unwrap()
        / 1024
}

/// Drive to the next inventory and publish it. Only the publication counts.
pub(super) fn publication(repo: &Repo, j: &mut Journal, label: &str) {
    let start = Instant::now();
    let mut sync = (0, 0.);
    while !matches!(j.engine().pending(), Some((_, Write::Inventory(_)))) {
        assert!(start.elapsed() < Duration::from_secs(120));
        if j.engine().pending().is_none() {
            let before = cpu(None);
            j.sync_shared().unwrap();
            sync = (sync.0 + 1, sync.1 + cpu(None) - before);
        }
        j.engine_mut().step(1, 1000).unwrap();
        let problem = j.engine().control().problem;
        assert!(problem.is_none(), "{problem:?}");
        if !matches!(j.engine().pending(), Some((_, Write::Inventory(_)))) {
            j.poll(1000).unwrap();
        }
        thread::sleep(Duration::from_millis(1));
    }
    let changes = repo.writer.stats().committed_changes;
    let (engine, writer) = (cpu(None), cpu(Some("writer-store.sq")));
    // Reset the peak.
    fs::write("/proc/self/clear_refs", "5").unwrap();
    let (rss, began) = (status("VmRSS"), Instant::now());
    while !matches!(j.poll(at()).unwrap(), Progress::Committed(_)) {
        thread::sleep(Duration::from_millis(1));
    }
    let committed = began.elapsed();
    let engine = cpu(None) - engine;
    // The sweep has no reply that a caller can see.
    loop {
        j.poll(at()).unwrap();
        let stats = repo.writer.stats();
        if !stats.active && stats.depth == 0 && began.elapsed() > committed * 2 {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    eprintln!(
        "{label:<34} engine {engine:>7.1} ms  writer {:>7.1} ms  rows {:>6}  commit {:>6.0} ms  peak +{} MB  ({} syncs, {:.2} ms each)",
        cpu(Some("writer-store.sq")) - writer,
        repo.writer.stats().committed_changes - changes,
        committed.as_secs_f64() * 1e3,
        status("VmHWM").saturating_sub(rss),
        sync.0,
        sync.1 / f64::from(sync.0.max(1)),
    );
}

fn at() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    i64::try_from(now.as_millis()).unwrap()
}

#[test]
#[ignore = "a measurement: requires SQUEAL_NODE, SQUEAL_PEER_NODE and a release build"]
fn publications() {
    let (files, modules) = (size("COST_FILES", 2500), size("COST_MODULES", 570));
    let test = |i: usize| format!("tests/feature/suite-{i:04}.test.mjs");
    let module = |i: usize| format!("src/shared/library/module-{i:04}.mjs");
    let repo = Repo::live("import '../../src/shared/library/module-0000.mjs';", true);
    fs::remove_file(repo.root.join("x.test.mjs")).unwrap();
    fs::create_dir_all(repo.root.join("tests/feature")).unwrap();
    fs::create_dir_all(repo.root.join("src/shared/library")).unwrap();
    for i in 0..modules {
        let mut text = format!("export const value{i} = {i};\n");
        if i == 0 {
            for i in 1..modules {
                text += &format!("import './module-{i:04}.mjs';\n");
            }
        }
        fs::write(repo.root.join(module(i)), text).unwrap();
    }
    for i in 0..files {
        let text = format!(
            "import '../../{}';\nimport test from 'node:test';\n// {i}\n",
            module(0)
        );
        fs::write(repo.root.join(test(i)), text).unwrap();
    }
    crate::common::git(&repo.root, &["add", "-A"]);
    let who = ["-c", "user.name=T", "-c", "user.email=t@example.org"];
    crate::common::git(&repo.root, &[&who[..], &["commit", "-qm", "many"]].concat());
    let peer = repo.linked();
    let mut a = repo.start("a");
    let mut b = repo.at(&peer, "b");
    for j in [&mut a, &mut b] {
        j.engine_mut().hold_until(Some(u64::MAX));
    }
    publication(&repo, &mut a, "a: first");
    publication(&repo, &mut b, "b: first");
    for i in 0..3 {
        a.engine_mut().reconcile();
        publication(&repo, &mut a, &format!("a: nothing changed ({i})"));
    }
    let edit = |root: &Path, name: &str, n: usize| {
        let mut text = fs::read_to_string(root.join(name)).unwrap();
        text += &format!("// edit {n}\n");
        fs::write(root.join(name), text).unwrap();
    };
    for i in 0..3 {
        edit(&repo.root, &test(i), i);
        a.engine_mut().reconcile();
        publication(&repo, &mut a, &format!("a: one test edited ({i})"));
    }
    for i in 0..2 {
        b.engine_mut().reconcile();
        publication(&repo, &mut b, &format!("b: after a ({i})"));
    }
    a.engine_mut().reconcile();
    publication(&repo, &mut a, "a: after b");
    edit(&repo.root, &module(1), 0);
    a.engine_mut().reconcile();
    publication(&repo, &mut a, "a: a shared module edited");
    a.retire().unwrap();
    b.retire().unwrap();
}
