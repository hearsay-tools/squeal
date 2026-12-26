use super::{tree, venv, write};
use squeal_hosts::pytest::{
    Project,
    environment::read_environment,
    run::{Outcome, RunEnd, RunOptions, run_pytest},
};
use std::{
    fs,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

// A dependency-free driver for the actual embedded plugin's hooks. Imports and
// directory changes go through its real wrappers and the child's sitecustomize.
const DRIVER: &str = r#"
import os, sys, shutil, subprocess, time, runpy
from types import SimpleNamespace as Record
assert shutil.which('node') is None
assert not os.environ.get('PYTHONHOME')
from pathlib import Path
prefix=Path(os.environ['PYTHONPYCACHEPREFIX'])
assert (prefix/os.environ['VIRTUAL_ENV'].lstrip('/')).is_symlink()
assert not (prefix/os.environ['SQUEAL_PYTEST_ROOT'].lstrip('/')).is_symlink()
assert sys.argv[sys.argv.index('-p')+1]=='squeal_pytest'
import squeal_pytest as plugin
base = next(s.split('=',1)[1] for s in sys.argv if s.startswith('--basetemp='))
assert all(os.path.commonpath([s,os.environ['TMPDIR']])==os.environ['TMPDIR'] for s in [base,plugin.__file__,os.environ['PYTHONPYCACHEPREFIX'],os.environ['SQUEAL_PYTEST_EVENTS']])
files = sys.argv[sys.argv.index('--basetemp='+base)+1:]
assert len(files)==1 or not any(len(f)>16384 or f=='alone.py' for f in files)
items=[Record(nodeid=f+'::test_example',name='test_example',path=f) for f in files]
plugin.pytest_collection_finish(Record(items=items))
failed=False
for item in items:
    protocol=plugin.pytest_runtest_protocol(item,None)
    next(protocol)
    if item.path=='hang.py':
        open('started','w').close()
        time.sleep(60)
    error=None
    if len(item.path)<16384:
        try: runpy.run_path(item.path)
        except AssertionError as e:
            failed=True
            error='E   AssertionError: '+str(e)
    for phase in ['call','teardown']:
        bad=phase=='call' and error
        plugin.pytest_runtest_logreport(Record(nodeid=item.nodeid,when=phase,outcome='failed' if bad else 'passed',duration=.005,location=(item.path,0,''),longrepr=error if bad else None))
    next(protocol,None)
plugin.pytest_sessionfinish(None,int(failed))
sys.exit(int(failed))
"#;
pub(super) fn harness(r: &Path) {
    venv(r);
    write(
        r,
        "pytest/__init__.py",
        "__version__='driver'\nclass File: pass\ndef hookimpl(**kw): return lambda f:f\n",
    );
    write(r, "pytest/__main__.py", DRIVER);
    write(r, "helper.py", "value=1\n");
    write(
        r,
        "test_main.py",
        r#"import helper,os,subprocess,sys
os.makedirs('generated',exist_ok=True)
with open('generated/tool.py','w') as f: f.write('pass')
subprocess.run([sys.executable,'generated/tool.py'],check=True)
assert helper.value==1, 'wrong'
"#,
    );
}

#[test]
fn no_node_live_hooks_observation_fail_recovery_and_bounded_argv() {
    let (_dir, w) = tree();
    let r = w.root();
    harness(r);
    let p = Project::default();
    let env = read_environment(&w, &p).unwrap();
    let mut opts = RunOptions::default();
    opts.alone.insert("alone.py".into());
    let files = [
        "test_main.py".into(),
        "alone.py".into(),
        format!("{}.py", "z".repeat(16385)),
        "last.py".into(),
    ];
    for name in ["alone.py", "last.py"] {
        write(r, name, "pass");
    }
    let run = run_pytest(&env, &files, &opts).unwrap();
    assert_eq!(run.completed.len(), 4, "{run:?}");
    assert_eq!(run.batches.len(), 4);
    assert_eq!(run.completed[0].path, "alone.py");
    let file = &run.completed[1];
    assert_eq!(file.results[0].outcome, Outcome::Pass);
    let seen = file.observed.as_ref().unwrap();
    assert!(seen.paths.contains(&"helper.py".into()));
    assert_eq!(seen.direct, ["generated/tool.py"]);
    assert_eq!(seen.written, ["generated"]);
    for (n, expected) in [(2, Outcome::Fail), (1, Outcome::Pass)] {
        write(r, "helper.py", &format!("value={n}\n"));
        let report = run_pytest(&env, &files[..1], &opts).unwrap();
        let result = &report.completed[0].results[0];
        assert_eq!(result.outcome, expected);
        if n == 2 {
            assert_eq!(result.failure.as_ref().unwrap().summary, "wrong");
        }
    }
    // Only the admitted environment's shared bytecode survives a run.
    let kept = || fs::read_dir(w.temp()).unwrap().count();
    assert_eq!(kept(), 1);
    // The same installation read again goes on with it, and still with no
    // bytecode of the worktree.
    let again = read_environment(&w, &p).unwrap();
    again.warm_from(&env);
    drop(env);
    assert_eq!(kept(), 1);
    for (n, expected) in [(2, Outcome::Fail), (1, Outcome::Pass)] {
        write(r, "helper.py", &format!("value={n}\n"));
        let report = run_pytest(&again, &files[..1], &opts).unwrap();
        assert_eq!(report.completed[0].results[0].outcome, expected);
    }
    // Another one starts without it.
    write(r, "pytest.ini", "[pytest]\naddopts = -q\n");
    let other = read_environment(&w, &p).unwrap();
    other.warm_from(&again);
    drop(again);
    assert_eq!(kept(), 0);
}

/// 032-880. `sub` leads outside the project. No name that the test asked by is needed.
#[test]
fn a_module_behind_a_link_that_leads_outside_is_told_by_its_real_path() {
    let (_dir, w) = tree();
    let r = w.root();
    harness(r);
    let out = r.with_extension("out");
    fs::create_dir(&out).unwrap();
    for name in ["x", "child"] {
        fs::write(out.join(format!("{name}.py")), "x = 1\n").unwrap();
    }
    std::os::unix::fs::symlink(&out, r.join("sub")).unwrap();
    let load = "import importlib\nassert importlib.import_module('sub.'+'x').x == 1\n";
    write(r, "test_a.py", load);
    let child = "import subprocess, sys\nsubprocess.run([sys.executable,'-c','import sub.child'],check=True)\n";
    write(r, "test_b.py", child);
    write(r, "test_c.py", "import helper\n");
    let project = Project::default();
    let env = read_environment(&w, &project).unwrap();
    let files = ["test_a.py", "test_b.py", "test_c.py"].map(String::from);
    let run = run_pytest(&env, &files, &RunOptions::default()).unwrap();
    let real = |name: &str| vec![out.join(name).to_str().unwrap().to_owned()];
    for (path, outside) in [
        ("test_a.py", real("x.py")),
        ("test_b.py", real("child.py")),
        ("test_c.py", vec![]),
    ] {
        let file = run.completed.iter().find(|f| f.path == path).unwrap();
        assert_eq!(file.results[0].outcome, Outcome::Pass, "{path}");
        assert_eq!(file.observed.as_ref().unwrap().outside, outside, "{path}");
    }
    fs::remove_dir_all(out).unwrap();
}

#[test]
fn live_cancel_keeps_only_completed_files_and_never_starts_next_batch() {
    let (_dir, w) = tree();
    let r = w.root();
    harness(r);
    write(r, "ok.py", "pass");
    let p = Project::default();
    let env = read_environment(&w, &p).unwrap();
    let stop = AtomicBool::new(false);
    let mut opts = RunOptions {
        batch_size: 2,
        ..Default::default()
    };
    opts.pool.cancel = Some(&stop);
    opts.pool.concurrency = Some(1);
    opts.pool.timeout_ms = Some(10000);
    std::thread::scope(|s| {
        s.spawn(|| {
            let start = Instant::now();
            while !r.join("started").exists() {
                assert!(start.elapsed() < Duration::from_secs(8));
                std::thread::sleep(Duration::from_millis(5));
            }
            stop.store(true, Ordering::Release);
        });
        let run = run_pytest(
            &env,
            &["ok.py".into(), "hang.py".into(), "never.py".into()],
            &opts,
        )
        .unwrap();
        assert!(run.cancelled, "{run:?}");
        assert_eq!(run.completed.len(), 1);
        assert_eq!(run.completed[0].path, "ok.py");
        assert_eq!(run.batches.len(), 1);
    });
    opts.pool.cancel = None;
    opts.pool.timeout_ms = Some(20);
    let run = run_pytest(&env, &["hang.py".into()], &opts).unwrap();
    assert_eq!(run.end, RunEnd::TimedOut);
    assert!(run.completed.is_empty());
}

#[test]
fn refused_options_and_environment_drift_do_not_publish_results() {
    let (_dir, w) = tree();
    let r = w.root();
    harness(r);
    write(r, "pytest.ini", "[pytest]\naddopts=--last-failed");
    let p = Project::default();
    let env = read_environment(&w, &p).unwrap();
    let run = run_pytest(&env, &["test_main.py".into()], &Default::default()).unwrap();
    assert!(run.batches.is_empty());
    assert_eq!(run.end, RunEnd::Crashed);
    assert!(run.failure.unwrap().contains("--lf"));
    write(r, "pytest.ini", "[pytest]");
    let env = read_environment(&w, &p).unwrap();
    write(
        r,
        "move.py",
        "open('.venv/pyvenv.cfg','a').write('changed=true')",
    );
    let run = run_pytest(&env, &["move.py".into()], &Default::default()).unwrap();
    assert!(run.moved);
    assert!(run.completed.is_empty());
}

#[test]
fn run_does_not_read_replacement_logs_or_delete_their_owner() {
    let (_dir, w) = tree();
    let r = w.root();
    harness(r);
    write(
        r,
        "swap.py",
        r#"import os,pathlib,shutil
logs=pathlib.Path(os.environ['SQUEAL_PYTEST_EVENTS']).parent
logs.rename(logs.with_suffix('.retired'))
logs.mkdir()
(logs/'replacement').touch()
(logs/'events-0.jsonl').write_text('{"type":"collected","items":[]}\n')
"#,
    );
    let p = Project::default();
    let env = read_environment(&w, &p).unwrap();
    let result = run_pytest(&env, &["swap.py".into()], &Default::default());
    assert!(result.is_err(), "{result:?}");
    assert!(
        fs::read_dir(w.temp())
            .unwrap()
            .any(|e| e.unwrap().path().join("replacement").exists())
    );
}

#[test]
fn exit_codes_without_trust_and_child_overrides() {
    let (_dir, w) = tree();
    let r = w.root();
    harness(r);
    write(
        r,
        "exit.py",
        r#"import os
assert os.environ['DB'] == os.environ['SQUEAL_WORKTREE_SLOT'] + '_0'
assert os.environ['TOX_PARALLEL_ENV'] == os.environ['SQUEAL_WORKTREE_SLOT']
assert os.environ['OVERRIDE'] == 'child'
assert 'NODE_COMPILE_CACHE' not in os.environ
"#,
    );
    let p = Project {
        env: [
            ("DB".into(), "{worktreeSlot}_{slot0}".into()),
            ("OVERRIDE".into(), "template".into()),
        ]
        .into(),
        tox_parallel_env: true,
        ..Default::default()
    };
    let env = read_environment(&w, &p).unwrap();
    let mut opts = RunOptions::default();
    opts.child_env.insert("OVERRIDE".into(), "child".into());
    let run = run_pytest(&env, &["exit.py".into()], &opts).unwrap();
    assert_eq!(run.completed[0].results[0].outcome, Outcome::Pass);
    for code in [3, 4] {
        write(
            r,
            "pytest/__main__.py",
            &DRIVER.replace("sys.exit(int(failed))", &format!("sys.exit({code})")),
        );
        let run = run_pytest(&env, &["exit.py".into()], &opts).unwrap();
        assert_eq!(run.end, RunEnd::Crashed);
        assert!(run.completed.is_empty());
    }
}

#[test]
fn collect_records_include_the_writer_pid() {
    let (_dir, w) = tree();
    let r = w.root();
    harness(r);
    write(
        r,
        "pytest/__main__.py",
        r#"import json, os
from pathlib import Path
from types import SimpleNamespace as Record
import squeal_pytest as plugin
collector = Record(path='collect.py')
hook = plugin.pytest_make_collect_report(collector)
next(hook)
try:
    hook.send(Record(nodeid='collect.py', result=[], outcome='passed', longrepr=None))
except StopIteration:
    pass
records = [json.loads(line) for line in Path(os.environ['SQUEAL_PYTEST_EVENTS']).read_text().splitlines()]
assert any(record['type'] == 'collect' and record['pid'] == os.getpid() for record in records), records
plugin.pytest_collection_finish(Record(items=[]))
plugin.pytest_sessionfinish(None, 0)
"#,
    );
    write(r, "collect.py", "pass");
    let project = Project::default();
    let env = read_environment(&w, &project).unwrap();
    let run = run_pytest(&env, &["collect.py".into()], &Default::default()).unwrap();
    assert!(run.failure.is_none(), "{run:?}");
    assert_eq!(run.completed.len(), 1, "{run:?}");
}

#[test]
fn subtest_reports_are_marked_but_the_enclosing_call_is_not() {
    let (_dir, w) = tree();
    let r = w.root();
    harness(r);
    write(
        r,
        "pytest/__main__.py",
        r#"import json, os
from pathlib import Path
from types import SimpleNamespace as Record
import squeal_pytest as plugin

class SubtestReport(Record):
    pass

class BodyReport(Record):
    pass

item = Record(nodeid='marks.py::test_example', name='test_example', path='marks.py')
plugin.pytest_collection_finish(Record(items=[item]))
common = dict(nodeid=item.nodeid, outcome='passed', duration=0.001,
              location=('marks.py', 1, 'test_example'), longrepr=None)
plugin.pytest_runtest_logreport(BodyReport(when='setup', **common))
plugin.pytest_runtest_logreport(SubtestReport(when='call', **common))
plugin.pytest_runtest_logreport(BodyReport(when='call', **common))
plugin.pytest_runtest_logreport(BodyReport(when='teardown', **common))
records = [json.loads(line) for line in Path(os.environ['SQUEAL_PYTEST_EVENTS']).read_text().splitlines()]
phases = [record for record in records if record['type'] == 'phase']
assert phases[1]['subtest'] is True, phases
assert 'subtest' not in phases[2], phases
plugin.pytest_sessionfinish(None, 0)
"#,
    );
    write(r, "marks.py", "pass");
    let project = Project::default();
    let env = read_environment(&w, &project).unwrap();
    let run = run_pytest(&env, &["marks.py".into()], &Default::default()).unwrap();
    assert!(run.failure.is_none(), "{run:?}");
    assert_eq!(run.completed.len(), 1, "{run:?}");
    assert_eq!(run.completed[0].results[0].outcome, Outcome::Pass);
}

#[test]
fn a_forked_reporter_reads_its_pid_again_in_the_child() {
    let (_dir, w) = tree();
    let r = w.root();
    harness(r);
    write(
        r,
        "pytest/__main__.py",
        r#"import json, os
from pathlib import Path
from types import SimpleNamespace as Record
import squeal_pytest as plugin

def collect():
    collector = Record(path='fork.py')
    hook = plugin.pytest_make_collect_report(collector)
    next(hook)
    try:
        hook.send(Record(nodeid='fork.py', result=[], outcome='passed', longrepr=None))
    except StopIteration:
        pass

collect()
child = os.fork()
if child == 0:
    collect()
    os._exit(0)
_, status = os.waitpid(child, 0)
assert os.waitstatus_to_exitcode(status) == 0
records = [json.loads(line) for line in Path(os.environ['SQUEAL_PYTEST_EVENTS']).read_text().splitlines()]
assert any(record['type'] == 'collect' and record['pid'] == child for record in records), records
plugin.pytest_collection_finish(Record(items=[]))
plugin.pytest_sessionfinish(None, 0)
"#,
    );
    write(r, "fork.py", "pass");
    let project = Project::default();
    let env = read_environment(&w, &project).unwrap();
    let run = run_pytest(&env, &["fork.py".into()], &Default::default()).unwrap();
    // Exit 0: the child's record had the child's pid. That pid wrote no start, so no result is kept.
    assert!(
        run.failure
            .as_deref()
            .is_some_and(|f| f.contains("unattributed report for fork.py (exit Some(0))")),
        "{run:?}"
    );
    assert!(run.completed.is_empty(), "{run:?}");
}

#[test]
fn a_test_cannot_change_the_reporter_pid_by_mocking_os_getpid() {
    let (_dir, w) = tree();
    let r = w.root();
    harness(r);
    let project = Project::default();
    let env = read_environment(&w, &project).unwrap();
    for replacement in ["lambda: 42", "iter([1, 2]).__next__"] {
        write(
            r,
            "patched.py",
            &format!("import os\nos.getpid={replacement}\nassert False, 'hidden'\n"),
        );
        let run = run_pytest(&env, &["patched.py".into()], &Default::default()).unwrap();
        assert_eq!(run.completed.len(), 1, "{run:?}");
        let result = &run.completed[0].results[0];
        assert_eq!(result.outcome, Outcome::Fail);
        assert_eq!(result.failure.as_ref().unwrap().summary, "hidden");
        assert!(run.failure.is_none(), "{run:?}");
    }
}
