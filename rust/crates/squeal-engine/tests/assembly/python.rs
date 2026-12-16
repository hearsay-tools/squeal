//! Offline pytest fixture shared by native, container and mixed registrations.
use super::*;

pub(super) fn python(t: &Scratch) {
    t.write(".gitignore", ".venv/\n__pycache__/\n.pytest_cache/\n");
    t.write("squeal.config.json",r#"{"pytest":[{"name":"py","include":["test_sample.py"]}],"env":{"allowlist":["PATH"]},"baseline":{"onStart":"lookup-then-run-missing"}}"#);
    t.write(
        "test_sample.py",
        "import shutil\ndef test_sample():\n    assert shutil.which('node') is None\n",
    );
    let root = t.0.join("repo");
    assert!(
        Command::new("python3")
            .args(["-m", "venv", "--without-pip", ".venv"])
            .current_dir(&root)
            .status()
            .unwrap()
            .success()
    );
    if Command::new("uv")
        .args([
            "pip",
            "install",
            "--offline",
            "--no-python-downloads",
            "--python",
            ".venv/bin/python",
            "pytest",
        ])
        .current_dir(&root)
        .output()
        .is_ok_and(|o| o.status.success())
    {
        return;
    }
    let install = Command::new("python3").current_dir(&root).args(["-c",r#"
import pathlib, subprocess, sys
site = pathlib.Path(subprocess.check_output(['.venv/bin/python','-c',"import sysconfig;print(sysconfig.get_path('purelib'))"], text=True).strip())
try:
    import pytest
except ImportError:
    (site / 'pytest').mkdir()
    (site / 'pytest/__init__.py').write_text('__version__="fixture"\ndef hookimpl(**kw): return lambda f:f\nfixture=hookimpl\n')
    print(site / 'pytest')
    sys.exit(42)
# The host installation is outside the simulated bind mount. Keep pytest's
# marker and package inside it, just as an offline install would.
import shutil
shutil.copytree(pathlib.Path(pytest.__file__).parent, site / 'pytest', ignore=shutil.ignore_patterns('__pycache__'))
(site / 'system.pth').write_text('\n'.join(p for p in sys.path if p))
"#]).output().unwrap();
    if install.status.code() == Some(42) {
        // Offline bare Python CI still exercises the actual embedded pytest hooks.
        let package = PathBuf::from(std::str::from_utf8(&install.stdout).unwrap().trim());
        fs::write(package.join("__main__.py"),r#"
if __name__ == '__main__':
    from types import SimpleNamespace as Record
    import runpy, sys, squeal_pytest as plugin
    import importlib.metadata, os, pytest, traceback
    plugins = [e.load() for e in importlib.metadata.entry_points(group='pytest11', name='demo')]
    path=sys.argv[-1]
    opts = iter(sys.argv[1:])
    for flag in opts:
        if flag == '-p':
            name = next(opts)
            if name != 'squeal_pytest':
                importlib.import_module(name)
    conftest = importlib.import_module('conftest') if os.path.isfile('conftest.py') else None
    pytest.File = Record
    collect = plugin.pytest_make_collect_report(Record(path=path))
    next(collect)
    try:
        tests = runpy.run_path(path)
        report = Record(nodeid=path, outcome='passed')
    except (SyntaxError, ImportError):
        report = Record(nodeid=path, outcome='failed', longrepr=traceback.format_exc())
    try:
        collect.send(report)
    except StopIteration:
        pass
    if report.outcome == 'failed':
        plugin.pytest_collection_finish(Record(items=[]))
        plugin.pytest_sessionfinish(None, 1)
        sys.exit(1)
    sample = next(f for name, f in tests.items() if name.startswith('test_') and callable(f))
    item=Record(nodeid=path+'::'+sample.__name__,name=sample.__name__,path=path)
    plugin.pytest_collection_finish(Record(items=[item]))
    protocol=plugin.pytest_runtest_protocol(item,None)
    next(protocol)
    try:
        for loaded in [*plugins, conftest]:
            getattr(loaded, 'broken', lambda: None)()
        if 'pytestconfig' in sample.__code__.co_varnames:
            sample(Record(pluginmanager=Record(hasplugin=lambda name: name == 'demo' and bool(plugins))))
        else:
            sample()
        error=None
    except AssertionError as e:
        error='E   AssertionError: '+str(e)
    for phase in ['call','teardown']:
        bad=phase=='call' and error
        plugin.pytest_runtest_logreport(Record(nodeid=item.nodeid,when=phase,outcome='failed' if bad else 'passed',duration=.005,location=(path,0,''),longrepr=error if bad else None))
    next(protocol,None)
    plugin.pytest_sessionfinish(None,int(bool(error)))
    sys.exit(int(bool(error)))
"#).unwrap();
    } else {
        assert!(
            install.status.success(),
            "{}",
            String::from_utf8_lossy(&install.stderr)
        );
    }
}

pub(super) fn site(t: &Scratch) -> PathBuf {
    let out = Command::new(t.0.join("repo/.venv/bin/python"))
        .args([
            "-c",
            "import sysconfig;print(sysconfig.get_path('purelib'))",
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    PathBuf::from(std::str::from_utf8(&out.stdout).unwrap().trim())
}

pub(super) const DEMO: &str = "[pytest11]\ndemo = hook_one\n";
pub(super) const OTHER: &str = "[pytest11]\nother = hook_one\n";

pub(super) fn plugin(t: &Scratch) -> PathBuf {
    t.write("hook_one.py", "");
    t.write(
        "test_sample.py",
        "def test_sample(pytestconfig): assert pytestconfig.pluginmanager.hasplugin('demo')\n",
    );
    let dist = site(t).join("demo-1.dist-info");
    fs::create_dir(&dist).unwrap();
    fs::write(dist.join("METADATA"), "Name: demo\nVersion: 1\n").unwrap();
    let entry = dist.join("entry_points.txt");
    fs::write(&entry, DEMO).unwrap();
    entry
}

// Read native evidence separately: an incomplete graph deliberately leaves no
// publishable check states in the engine's ResultBatch.
pub(super) fn raw(t: &Scratch, path: &str, args: &[&str]) -> squeal_hosts::pytest::run::FileReport {
    use squeal_hosts::pytest::{
        Project,
        environment::read_environment,
        run::{RunEnd, run_pytest},
    };
    let reg = native::registration(t);
    let project = Project {
        name: "py".into(),
        args: args.iter().map(|s| (*s).into()).collect(),
        ..Default::default()
    };
    let env = read_environment(&reg.env, &project).unwrap();
    let mut report = run_pytest(&env, &[path.into()], &Default::default()).unwrap();
    assert_eq!(report.end, RunEnd::Completed, "{report:?}");
    assert!(report.failure.is_none() && !report.moved, "{report:?}");
    assert_eq!(report.completed.len(), 1, "{report:?}");
    let file = report.completed.pop().unwrap();
    assert_eq!(file.path, path);
    file
}

pub(super) fn learned(e: &mut WorktreeEngine) -> squeal_json::Value {
    let mut observation = None;
    until(|| {
        e.step(0, 1000).unwrap();
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        let Some((id, write)) = e.pending() else {
            return false;
        };
        if let Write::Results(batch) = write {
            assert_eq!(batch.end, End::Completed, "{batch:?}");
            assert!(
                matches!(
                    batch.files[0].decision,
                    Decision::Unstable | Decision::Stale
                ),
                "{batch:?}"
            );
            assert!(batch.files[0].states.is_empty());
            observation = Some(e.learned().unwrap().clone());
        }
        e.ack(id).unwrap();
        observation.is_some()
    });
    observation.unwrap()
}

pub(super) fn assert_raw(t: &Scratch, args: &[&str], expected: squeal_hosts::pytest::run::Outcome) {
    let file = raw(t, "test_sample.py", args);
    assert!(file.file_error.is_none(), "{file:?}");
    assert_eq!(file.results.len(), 1, "{file:?}");
    assert_eq!(file.results[0].full_name, "test_sample");
    assert_eq!(file.results[0].outcome, expected, "{file:?}");
}

#[derive(Default)]
pub(super) struct Walk {
    pub file: Vec<String>,
    pub project: Vec<String>,
}

pub(super) fn inventory_paths(e: &mut WorktreeEngine, path: &str) -> Walk {
    let mut paths = Walk::default();
    until(|| {
        e.step(0, 1000).unwrap();
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        let Some((token, write)) = e.pending() else {
            return false;
        };
        let inventory = matches!(write, Write::Inventory(_));
        if let Write::Inventory(index) = write {
            let file = e.inventory_files().find(|f| f.path == path).unwrap();
            paths.project = index.projects["py"].walk_files(e.ledger()).unwrap();
            paths.file = index
                .get(e.ledger(), &file)
                .unwrap()
                .closure_paths(e.ledger())
                .unwrap();
        }
        e.ack(token).unwrap();
        inventory
    });
    paths
}

pub(super) fn restart(t: &Scratch, observed: squeal_json::Value) -> WorktreeEngine {
    let seed = Seed {
        observed: Some(observed),
        ..Seed::default()
    };
    WorktreeEngine::start(native::registration(t), seed, 0).unwrap()
}
