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
    # The files follow the last option, as the engine writes the command.
    last = max(i for i, a in enumerate(sys.argv) if a.startswith('-'))
    paths = sys.argv[last + 1:]
    opts = iter(sys.argv[1:])
    for flag in opts:
        if flag == '-p':
            name = next(opts)
            if name != 'squeal_pytest':
                importlib.import_module(name)
    conftest = importlib.import_module('conftest') if os.path.isfile('conftest.py') else None
    pytest.File = pytest.Item = Record
    items, bad = [], False
    for path in paths:
        collect = plugin.pytest_make_collect_report(Record(path=path))
        next(collect)
        try:
            tests = runpy.run_path(path)
            report = Record(nodeid=path, outcome='passed', result=[Record() for name, f in tests.items() if name.startswith('test_') and callable(f)])
        except (SyntaxError, ImportError):
            report = Record(nodeid=path, outcome='failed', result=[], longrepr=traceback.format_exc())
        try:
            collect.send(report)
        except StopIteration:
            pass
        if report.outcome == 'failed':
            bad = True
            continue
        sample = next((f for name, f in tests.items() if name.startswith('test_') and callable(f)), None)
        if sample is None: continue
        items.append(Record(nodeid=path+'::'+sample.__name__,name=sample.__name__,path=path,sample=sample))
    if hasattr(conftest, "pytest_collection_modifyitems"):
        conftest.pytest_collection_modifyitems(items)
    plugin.pytest_collection_finish(Record(items=items))
    for item in items:
        protocol=plugin.pytest_runtest_protocol(item,None)
        next(protocol)
        sample=item.sample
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
        # Real pytest always reports the setup too, and a pass needs it.
        for phase in ['setup','call','teardown']:
            failed=phase=='call' and error
            plugin.pytest_runtest_logreport(Record(nodeid=item.nodeid,when=phase,outcome='failed' if failed else 'passed',duration=.005,location=(item.path,0,''),longrepr=error if failed else None))
        next(protocol,None)
        bad = bad or bool(error)
    plugin.pytest_sessionfinish(None,int(bad))
    sys.exit(int(bad))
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
