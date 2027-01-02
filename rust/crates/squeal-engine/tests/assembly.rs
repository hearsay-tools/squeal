use squeal_engine::assembly::{Registration, Saving, Seed, WorktreeEngine, Write};
use squeal_worktree::WorktreeEnv;
use std::{
    fs,
    path::PathBuf,
    process::Command,
    time::{Duration, Instant},
};

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let removed = fs::remove_dir_all(&self.0);
        // A second panic would end the program, and all tests after this one.
        if !std::thread::panicking() {
            removed.unwrap();
        }
    }
}
impl Scratch {
    fn new(name: &str) -> Self {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "assembly-{}-{}-{name}",
            std::process::id(),
            std::thread::current().name().unwrap().replace(":", "-")
        ));
        fs::create_dir(&dir).unwrap();
        let t = Self(dir.canonicalize().unwrap());
        fs::create_dir(t.0.join("tmp")).unwrap();
        assert!(
            Command::new("/bin/sh")
                .env_clear()
                .args(["-c", "umask 077; exec /usr/bin/git init -q \"$1\"", "git"])
                .arg(t.0.join("repo"))
                .status()
                .unwrap()
                .success()
        );
        t.write("squeal.config.json",r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
        t.write("a.test.mjs","import test from 'node:test';import n from './n.mjs';test('works',()=>{if(n!==1)throw Error('wrong')})");
        t.write("n.mjs", "export default 1;");
        t
    }
    fn write(&self, path: &str, data: &str) {
        fs::write(self.0.join("repo").join(path), data).unwrap();
    }
    fn reg(&self) -> Registration {
        // Beside the repository, for a test that disturbs git (`git_fails.rs`).
        let own = self.0.join("git");
        self.reg_with(if own.exists() {
            own
        } else {
            "/usr/bin/git".into()
        })
    }
    fn reg_with(&self, git: PathBuf) -> Registration {
        self.reg_cli(
            git,
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../../plugins/claude-code/dist/cli/squeal.mjs"
            )
            .into(),
        )
    }
    fn reg_cli(&self, git: PathBuf, cli: PathBuf) -> Registration {
        self.reg_as(git, cli, &[])
    }
    /// With these variables besides, as the shell of who started the daemon.
    fn reg_as(&self, git: PathBuf, cli: PathBuf, shell: &[(&str, &str)]) -> Registration {
        // An engine that starts now hears only of what comes.
        late::told(&self.0.join("repo"));
        let node =
            PathBuf::from(std::env::var_os("SQUEAL_NODE").unwrap_or_else(|| "/no/node".into()));
        let path = squeal_worktree::path_first(&node, None).unwrap();
        let shell = shell.iter().map(|(name, v)| (name.into(), v.into()));
        let env = WorktreeEnv::new(
            self.0.join("repo"),
            self.0.join("tmp"),
            self.0.clone(),
            git,
            Some(node.clone()),
            shell.chain([("PATH".into(), path)]).collect(),
        )
        .unwrap();
        let mut reg = Registration::new(env, cli, "test".into());
        // A Mac of the CI can keep every new process waiting for 5 s.
        reg.git_timeout = Duration::from_secs(20);
        if let Ok(ms) = fs::read_to_string(self.0.join("git-timeout")) {
            reg.git_timeout = Duration::from_millis(ms.parse().unwrap());
        }
        reg
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn writes_do_not_publish_before_ack() {
    let t = Scratch::new("one");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let started = Instant::now();
    loop {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "{:?}",
            e.status()
        );
        e.step(started.elapsed().as_millis() as u64, 1000).unwrap();
        if let Some((token, write)) = e.pending() {
            let results = matches!(write, Write::Results(_));
            assert!(e.ack(token + 1).is_err());
            assert_eq!(e.pending().unwrap().0, token);
            if results {
                assert!(!e.status().files[0].current);
            }
            e.ack(token).unwrap();
            if results {
                let view = e.status_view();
                let full = e.status();
                let file = &full.files[0];
                assert!(file.current, "{full:?}");
                let row = view.files().next().unwrap();
                assert_eq!(row.project, file.file.project);
                assert_eq!(row.path, file.file.path);
                assert_eq!(row.key, file.key);
                assert_eq!(row.phase, file.phase);
                assert_eq!(row.current, file.current);
                assert_eq!(row.known, file.known.as_ref());
                assert!(view.hosts().eq(full.hosts));
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    e.shutdown().unwrap();
}

use squeal_engine::outcomes::{Decision, End, Outcome, ResultBatch};
use squeal_json::{array, object};
use squeal_scheduler::Phase;

// Keep the watch clock fixed unless a test advances it. The transport runs on real deadlines.
fn pump(e: &mut WorktreeEngine, now: u64) -> Option<ResultBatch> {
    let next = e.step(now, 1_000 + now as i64).unwrap();
    assert!(next >= now);
    let (token, write) = e.pending()?;
    let report = match write {
        Write::Results(r) => Some(r.clone()),
        _ => None,
    };
    e.ack(token).unwrap();
    report
}
// A wait that does not end is reported at the line that waits.
#[track_caller]
fn until(ready: impl FnMut() -> bool) {
    until_in(12, ready);
}
#[track_caller]
fn until_in(seconds: u64, mut ready: impl FnMut() -> bool) {
    let start = Instant::now();
    while !ready() {
        assert!(
            start.elapsed() < Duration::from_secs(seconds),
            "still waiting"
        );
        std::thread::sleep(Duration::from_millis(4));
    }
}
fn result(e: &mut WorktreeEngine, now: u64) -> ResultBatch {
    let mut batch = None;
    until(|| {
        batch = pump(e, now);
        assert!(e.status().problem.is_none(), "{:?}", e.status());
        batch.is_some()
    });
    batch.unwrap()
}

#[test]
fn holds_an_unsupported_lint_trigger_and_waits_for_exact_revision_ack() {
    let t = Scratch::new("reject");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    e.step(1, 1_000).unwrap();
    let (token, Write::Revision(stage)) = e.pending().unwrap() else {
        panic!()
    };
    assert!(stage.updates().len() >= 3);
    e.step(2, 1_001).unwrap();
    assert!(!e.status().ready);
    assert_eq!(e.ledger().epoch(), 0);
    assert!(e.step(1, 1_000).is_err());
    e.ack(token).unwrap();
    assert!(e.ack(token).is_err());
    assert_eq!(e.ledger().epoch(), 1);
    e.shutdown().unwrap();
    t.write("squeal.config.json", r#"{"lint":{"enabled":true}}"#);
    WorktreeEngine::start(t.reg(), Seed::default(), 0)
        .unwrap()
        .shutdown()
        .unwrap();
    t.write(
        "squeal.config.json",
        r#"{"lint":{"enabled":true},"checks":[{"name":"style","lint":true,"at":"unsupported"}]}"#,
    );
    let e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let loaded = e.status_view().policy();
    let check = &loaded.policy.get("checks").unwrap()[0];
    assert_eq!(check["name"], "style");
    assert_eq!(check["at"], "manual");
    assert!(loaded.problems.iter().any(|problem| {
        let text = problem.to_string_lossy();
        text.contains(".at") && text.contains("unsupported")
    }));
    e.shutdown().unwrap();
}

const BLOCK: &str = r#"import test from 'node:test';import n from './n.mjs';import fs from 'node:fs';
test('hold',async()=>{const p=process.env.TMPDIR;fs.writeFileSync(p+'/started','');
for(let i=0;i<500&&!fs.existsSync(p+'/done');++i)await new Promise(r=>setTimeout(r,10));
if(n!==1)throw Error('wrong')});"#;
fn block(t: &Scratch, seed: Seed) -> WorktreeEngine {
    t.write("a.test.mjs", BLOCK);
    let mut e = WorktreeEngine::start(t.reg(), seed, 0).unwrap();
    until(|| {
        pump(&mut e, 0);
        assert!(e.status().problem.is_none(), "{:?}", e.status());
        t.0.join("tmp/started").exists()
    });
    e
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn blocked_root_does_not_block_another_and_completion_fences_without_debounce() {
    let a = Scratch::new("a");
    let b = Scratch::new("b");
    let mut first = block(&a, Seed::default());
    let mut second = WorktreeEngine::start(b.reg(), Seed::default(), 0).unwrap();
    let old = first.status().files[0].key.clone();
    assert_eq!(result(&mut second, 0).files[0].decision, Decision::Accepted);
    assert!(first.status().running);
    assert!(!b.0.join("tmp/started").exists());
    a.write("n.mjs", "export default 2;");
    fs::write(a.0.join("tmp/done"), "").unwrap();
    let stale = result(&mut first, 0);
    assert_ne!(stale.files[0].decision, Decision::Accepted);
    assert!(stale.files[0].transitions.is_empty());
    assert_ne!(first.status().files[0].key, old);
    assert_eq!(
        result(&mut first, 0).files[0].states[0].outcome,
        Outcome::Fail
    );
    assert!(second.status().files[0].current);
    first.shutdown().unwrap();
    second.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn directory_only_pass_bars_even_a_reverted_listing() {
    let t = Scratch::new("listing");
    fs::create_dir(t.0.join("repo/dir")).unwrap();
    t.write(".gitignore", "dir/\n");
    let evidence = object! {"observed"=>array![object!{"testFile"=>object!{"project"=>"app","path"=>"a.test.mjs"},"paths"=>array![],"directories"=>array!["dir"]}]};
    let mut e = block(
        &t,
        Seed {
            observed: Some(evidence),
            ..Seed::default()
        },
    );
    let key = e.status().files[0].key.clone();
    t.write("dir/name", "value");
    e.reconcile();
    pump(&mut e, 0);
    assert_eq!(e.status().revision, 0);
    fs::remove_file(t.0.join("repo/dir/name")).unwrap();
    fs::write(t.0.join("tmp/done"), "").unwrap();
    e.reconcile();
    pump(&mut e, 0);
    let batch = result(&mut e, 0);
    assert_eq!(batch.files[0].decision, Decision::Stale);
    assert_eq!(e.status().files[0].key, key);
    assert!(!e.status().files[0].current);
    assert_eq!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    e.shutdown().unwrap();
}

#[path = "assembly/beside_hung.rs"]
mod beside_hung;
#[path = "assembly/beyond_boundary.rs"]
mod beyond_boundary;
#[path = "assembly/broken_setup.rs"]
mod broken_setup;
#[path = "assembly/broken_setups.rs"]
mod broken_setups;
#[path = "assembly/busy_folder.rs"]
mod busy_folder;
#[path = "assembly/cancel.rs"]
mod cancel;
#[path = "assembly/declared_writes.rs"]
mod declared_writes;
#[path = "assembly/edit_first.rs"]
mod edit_first;
#[path = "assembly/empty_files.rs"]
mod empty_files;
#[path = "assembly/env_files.rs"]
mod env_files;
#[path = "assembly/failed_runner.rs"]
mod failed_runner;
#[path = "assembly/failed_there.rs"]
mod failed_there;
#[path = "assembly/first_folders.rs"]
mod first_folders;
#[path = "assembly/first_ignored.rs"]
mod first_ignored;
#[path = "assembly/first_part.rs"]
mod first_part;
#[path = "assembly/first_run.rs"]
mod first_run;
#[path = "assembly/folder_packages.rs"]
mod folder_packages;
#[path = "assembly/gathered.rs"]
mod gathered;
#[path = "assembly/gathered_edit.rs"]
mod gathered_edit;
#[path = "assembly/git_entry.rs"]
mod git_entry;
#[path = "assembly/git_fails.rs"]
mod git_fails;
#[path = "assembly/git_look.rs"]
mod git_look;
#[path = "assembly/git_places.rs"]
mod git_places;
#[path = "assembly/globs.rs"]
mod globs;
#[path = "assembly/group_process.rs"]
mod group_process;
#[path = "assembly/groups.rs"]
mod groups;
#[path = "assembly/guest_listing.rs"]
mod guest_listing;
#[path = "assembly/harmless_reads.rs"]
mod harmless_reads;
#[path = "assembly/ignored_seed.rs"]
mod ignored_seed;
#[path = "assembly/jest_looks.rs"]
mod jest_looks;
#[path = "assembly/kept_edits.rs"]
mod kept_edits;
#[path = "assembly/known_files.rs"]
mod known_files;
#[path = "assembly/known_reads.rs"]
mod known_reads;
#[path = "assembly/lanes.rs"]
mod lanes;
#[allow(dead_code)]
#[path = "../../squeal-daemon/tests/common/late.rs"]
mod late;
#[path = "assembly/later_names.rs"]
mod later_names;
#[path = "assembly/left_out.rs"]
mod left_out;
#[path = "assembly/leftovers.rs"]
mod leftovers;
#[path = "assembly/linked_beside.rs"]
mod linked_beside;
#[path = "assembly/linked_folders.rs"]
mod linked_folders;
#[path = "assembly/linked_loads.rs"]
mod linked_loads;
#[path = "assembly/linked_modules.rs"]
mod linked_modules;
#[path = "assembly/linked_python.rs"]
mod linked_python;
#[path = "assembly/linked_saves.rs"]
mod linked_saves;
#[path = "assembly/linked_tries.rs"]
mod linked_tries;
#[path = "assembly/linked_undone.rs"]
mod linked_undone;
#[path = "assembly/linked_writes.rs"]
mod linked_writes;
#[path = "assembly/listing_edits.rs"]
mod listing_edits;
#[path = "assembly/listings.rs"]
mod listings;
#[path = "assembly/look_again.rs"]
mod look_again;
#[path = "assembly/lost_root.rs"]
mod lost_root;
#[path = "assembly/lost_temp.rs"]
mod lost_temp;
#[path = "assembly/made_there.rs"]
mod made_there;
#[path = "assembly/many_names.rs"]
mod many_names;
#[path = "assembly/memory.rs"]
mod memory;
#[path = "assembly/missed_found.rs"]
mod missed_found;
#[path = "assembly/missed_imports.rs"]
mod missed_imports;
#[path = "assembly/missed_names.rs"]
mod missed_names;
#[path = "assembly/missed_projects.rs"]
mod missed_projects;
#[path = "assembly/missed_there.rs"]
mod missed_there;
#[path = "assembly/moved_keys.rs"]
mod moved_keys;
#[path = "assembly/moving_folder.rs"]
mod moving_folder;
#[path = "assembly/nested_repository.rs"]
mod nested_repository;
#[path = "assembly/nice.rs"]
mod nice;
#[path = "assembly/nowhere.rs"]
mod nowhere;
#[path = "assembly/open_modules.rs"]
mod open_modules;
#[path = "assembly/overtaken.rs"]
mod overtaken;
#[path = "assembly/owed.rs"]
mod owed;
#[path = "assembly/own_folders.rs"]
mod own_folders;
#[path = "assembly/own_names.rs"]
mod own_names;
#[path = "assembly/own_tests.rs"]
mod own_tests;
#[path = "assembly/own_writes.rs"]
mod own_writes;
#[path = "assembly/pending_writes.rs"]
mod pending_writes;
#[path = "assembly/policy.rs"]
mod policy;
#[path = "assembly/project_node.rs"]
mod project_node;
#[path = "assembly/pulled_edits.rs"]
mod pulled_edits;
#[path = "assembly/pytest_plugins.rs"]
mod pytest_plugins;
#[path = "assembly/pytest_stands.rs"]
mod pytest_stands;
#[path = "assembly/quiet.rs"]
mod quiet;
#[path = "assembly/random_there.rs"]
mod random_there;
#[path = "assembly/recovery.rs"]
mod recovery;
#[path = "assembly/reloaded.rs"]
mod reloaded;
#[path = "assembly/rest_program.rs"]
mod rest_program;
#[path = "assembly/rests.rs"]
mod rests;
#[path = "assembly/reverted_inputs.rs"]
mod reverted_inputs;
#[path = "assembly/root_entries.rs"]
mod root_entries;
#[path = "assembly/root_names.rs"]
mod root_names;
#[path = "assembly/run_workers.rs"]
mod run_workers;
#[path = "assembly/scratch.rs"]
mod scratch;
#[path = "assembly/seldom.rs"]
mod seldom;
#[path = "assembly/session_node.rs"]
mod session_node;
#[path = "assembly/start_cut.rs"]
mod start_cut;
#[path = "assembly/start_folders.rs"]
mod start_folders;
#[path = "assembly/stored_there.rs"]
mod stored_there;
#[path = "assembly/times.rs"]
mod times;
#[path = "assembly/unanswered.rs"]
mod unanswered;
#[path = "assembly/unwalked.rs"]
mod unwalked;

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn separate_tiers_cannot_learn_one_anothers_graphs() {
    let t = Scratch::new("logs");
    t.write("other.test.mjs", "import test from 'node:test';import fs from 'node:fs';test('other',()=>{if(!fs)throw Error()})");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    // Two backlog slots run at once and end in either order.
    let mut both = [result(&mut e, 0), result(&mut e, 0)];
    both.sort_by(|a, b| a.files[0].file.path.cmp(&b.files[0].file.path));
    let [a, b] = both;
    assert_eq!(a.files.len(), 1);
    assert_eq!(a.files[0].file.path, "a.test.mjs");
    assert_eq!(a.files[0].decision, Decision::Accepted);
    assert_eq!(b.files[0].file.path, "other.test.mjs");
    assert_eq!(b.files[0].decision, Decision::Accepted);
    let key = b.files[0].key.clone();
    t.write("n.mjs", "export default 2;");
    e.reconcile();
    assert_eq!(result(&mut e, 1).files[0].file.path, "a.test.mjs");
    assert!(e.status().files.iter().any(|f| f.key == key && f.current));
    e.shutdown().unwrap();
}

#[path = "assembly/python.rs"]
mod python;
#[path = "assembly/python_again.rs"]
mod python_again;
#[path = "assembly/python_kit.rs"]
mod python_kit;
#[path = "assembly/stopping.rs"]
mod stopping;
#[path = "assembly/twice.rs"]
mod twice;
use python::python;
#[path = "assembly/closed_folders.rs"]
mod closed_folders;
#[path = "assembly/container.rs"]
mod container;
#[path = "assembly/contract.rs"]
mod contract;
#[path = "assembly/discovery.rs"]
mod discovery;
#[path = "assembly/kit.rs"]
mod kit;
#[path = "assembly/named_cut.rs"]
mod named_cut;
#[path = "assembly/native.rs"]
mod native;
#[path = "assembly/pool_lane.rs"]
mod pool_lane;
#[path = "assembly/remote.rs"]
mod remote;

#[test]
fn host_close_allows_large_projects() {
    assert_eq!(
        Scratch::new("timeout").reg().close_timeout,
        Duration::from_secs(5)
    );
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn shutdown_reaps_a_local_host_that_does_not_answer_close() {
    let t = Scratch::new("silent-close");
    t.write("peer.cjs", include_str!("assembly/remote/peer.cjs"));
    t.write("peer.json", r#"{"files":[]}"#);
    t.write("hold-here", "");
    let calls = || fs::read_to_string(t.0.join("repo/calls")).unwrap_or_default();
    let mut reg = t.reg();
    reg.cli = t.0.join("repo/peer.cjs");
    reg.close_timeout = Duration::from_secs(1);
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    until(|| {
        pump(&mut e, 0);
        calls().contains("gated testFiles")
    });
    let pid = e.status().hosts[0];
    assert!(discovery::busy::alive(pid));
    e.shutdown().unwrap();
    assert!(calls().contains("gated close"), "{}", calls());
    assert!(!discovery::busy::alive(pid));
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn confirmation_consumes_only_pre_pass_hints() {
    let t = Scratch::new("confirm-hints");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    until(|| {
        pump(&mut e, 0);
        e.control().ready
    });
    t.write("n.mjs", "export default 2;");
    assert!(!e.confirm_inputs(1000).unwrap());
    let (token, Write::Revision(_)) = e.pending().unwrap() else {
        panic!()
    };
    e.step(0, 1000).unwrap();
    e.ack(token).unwrap();
    e.step(501, 1501).unwrap();
    // macOS tells of the edit only after the pass that read it. Then one more
    // look finds nothing new.
    let late = match e.pending() {
        Some((token, Write::Revision(look))) if cfg!(target_os = "macos") => {
            assert_eq!(look.number(), None);
            Some(token)
        }
        other => {
            assert!(other.is_none(), "queued duplicate observation");
            None
        }
    };
    if let Some(token) = late {
        e.ack(token).unwrap();
    }
    t.write("n.mjs", "export default 3;");
    e.step(502, 1502).unwrap();
    let mut now = 1003;
    e.step(now, 2003).unwrap();
    // There the event of this edit takes a moment of real time as well. Stay
    // before the next full pass, which would find the edit without it.
    while cfg!(target_os = "macos") && e.pending().is_none() && now < 20_000 {
        std::thread::sleep(Duration::from_millis(10));
        now += 101;
        e.step(now, 2003).unwrap();
    }
    assert!(matches!(e.pending(),Some((_,Write::Revision(stage))) if stage.number().is_some()));
    e.shutdown().unwrap();
}

fn pending_package_edit(t: &Scratch, last_import: &str) -> WorktreeEngine {
    t.write(".gitignore", "node_modules/\n");
    let nested = t.0.join("repo/node_modules/p/lib");
    fs::create_dir_all(&nested).unwrap();
    t.write(
        "node_modules/p/package.json",
        r#"{"name":"p","version":"1.0.0","main":"lib/index.js"}"#,
    );
    t.write(
        "node_modules/p/lib/index.js",
        "require('node:child_process');",
    );
    t.write(
        "node_modules/.package-lock.json",
        r#"{"lockfileVersion":3,"packages":{"node_modules/p":{"version":"1.0.0"}}}"#,
    );
    for i in 0..6 {
        t.write(&format!("{i}.test.mjs"), "import 'p';");
    }
    t.write("z.test.mjs", last_import);
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    until(|| {
        pump(&mut e, 0);
        e.control().ready
    });
    assert_eq!(e.status().files.len(), 8);
    t.write("n.mjs", "export default 2;");
    assert!(!e.confirm_inputs(1000).unwrap());
    assert!(matches!(e.pending(), Some((_, Write::Revision(_)))));
    e
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn late_package_scan_failure_cannot_certify_an_unchanged_opaque_segment() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};

    let t = Scratch::new("opaque");
    let e = pending_package_edit(&t, "import 'p';");
    let targets = e.pending_withdrawal().unwrap();
    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0].path, "a.test.mjs");

    // Only the lazy directory scan sees the invalid name, not npm's folder
    // freshness check. Both the successful and failed scan key p as opaque.
    fs::write(
        t.0.join("repo/node_modules/p/lib")
            .join(OsStr::from_bytes(b"\xff")),
        "",
    )
    .unwrap();
    assert!(e.pending_withdrawal().is_none());
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn one_manifest_lookup_vetoes_replay_even_without_install_drift() {
    let t = Scratch::new("manifest");
    let e = pending_package_edit(&t, "import pkg from 'p/package.json' with {type:'json'};");
    assert!(e.pending_withdrawal().is_none());
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn missing_lazy_scan_cannot_certify_an_unchanged_opaque_segment() {
    let t = Scratch::new("missing-scan");
    // Give the replacement link an mtime no newer than the npm lock.
    let modules = t.0.join("repo/node_modules");
    fs::create_dir(&modules).unwrap();
    std::os::unix::fs::symlink("missing", modules.join(".replacement")).unwrap();
    let e = pending_package_edit(&t, "import 'p';");
    let targets = e.pending_withdrawal().unwrap();
    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0].path, "a.test.mjs");

    // Publish a named runtime lookup before replacing p. The link still
    // passes lock discovery, but scanning the package now returns NotFound.
    fs::rename(modules.join("p"), modules.join(".gone")).unwrap();
    fs::rename(modules.join(".replacement"), modules.join("p")).unwrap();
    assert!(e.pending_withdrawal().is_none());
    e.shutdown().unwrap();
}
#[path = "assembly/lazy_imports.rs"]
mod lazy_imports;
#[path = "assembly/package_readings.rs"]
mod package_readings;
#[path = "assembly/shared_walks.rs"]
mod shared_walks;
#[path = "assembly/walks_again.rs"]
mod walks_again;
