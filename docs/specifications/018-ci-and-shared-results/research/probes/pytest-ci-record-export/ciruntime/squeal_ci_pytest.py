"""Throwaway probe plugin (topic pytest-ci-record-export). Not product code.

Loaded through `PYTEST_PLUGINS` by the probe `sitecustomize`. Gives the
project's own `PYTEST_PLUGINS` back to `os.environ` (so a child decides for
itself), registers Squeal's committed `squeal_pytest` hooks, and writes one
`ci` record per process: what `ci export` would need to match the process to a
`pytest` entry and to refuse runs that are not whole.
"""

import os
import sys

_var = os.environ.get("SQUEAL_PROBE_PROJECT_VAR", "PYTEST_ADDOPTS")
_project = os.environ.get("SQUEAL_PROBE_PROJECT_VALUE", "<unset>")
if _project == "<unset>":
    os.environ.pop(_var, None)
else:
    os.environ[_var] = _project

from squeal_pytest import *  # noqa: E402,F401,F403  (registers Squeal's hooks on this module)
from squeal_pytest import _write  # noqa: E402

import pytest  # noqa: E402

_OPTIONS = (
    "keyword", "markexpr", "exitfirst", "maxfail", "lf", "failedfirst", "stepwise", "usepdb",
    "deselect", "ignore", "ignore_glob", "override_ini", "inifilename", "rootdir", "confcutdir",
    "importmode", "numprocesses", "dist", "maxprocesses", "splits", "group", "splitting_algorithm",
    "shard_id", "num_shards", "cov_source", "no_cov", "basetemp", "capture", "runxfail",
    "strict_markers", "pyargs", "continue_on_collection_errors", "xfail_strict", "count",
)


@pytest.hookimpl(trylast=True)
def pytest_configure(config):
    options = {}
    for dest in _OPTIONS:
        try:
            value = config.getoption(dest)
        except (ValueError, AttributeError):
            continue
        options[dest] = value
    workerinput = getattr(config, "workerinput", None)
    _write(
        {
            "type": "ci",
            "pid": os.getpid(),
            "ppid": os.getppid(),
            "worker": os.environ.get("PYTEST_XDIST_WORKER"),
            "workerinput": None if workerinput is None else {k: workerinput.get(k) for k in ("workerid", "workercount", "testrunuid")},
            "argv": sys.argv,
            "executable": sys.executable,
            "flags": {k: getattr(sys.flags, k, None) for k in ("isolated", "ignore_environment", "no_site", "safe_path", "optimize", "dont_write_bytecode")},
            "cwd": os.getcwd(),
            "rootpath": str(config.rootpath),
            "inipath": None if config.inipath is None else str(config.inipath),
            "args": list(config.args),
            "invocation": list(config.invocation_params.args),
            "project_env": {_var: None if _project == "<unset>" else _project},
            "options": options,
            "plugins": sorted(
                {getattr(p, "__name__", type(p).__name__) for p in config.pluginmanager.get_plugins()}
            ),
        }
    )


@pytest.hookimpl(wrapper=True)
def pytest_collection_modifyitems(session, config, items):
    """Per file, the items collected before every plugin's selection and after it.

    `-k`, `-m`, `--deselect`, pytest-split call `pytest_deselected`;
    pytest-shard and others drop items silently. A file whose two counts
    differ did not run whole. (Replaces `squeal_pytest`'s focused-run hook,
    which is a no-op without `SQUEAL_PYTEST_CHECKS`.)
    """
    before = {}
    for item in items:
        path = os.path.realpath(item.path)
        before[path] = before.get(path, 0) + 1
    result = yield
    after = {}
    for item in items:
        path = os.path.realpath(item.path)
        after[path] = after.get(path, 0) + 1
    _write({"type": "selection", "before": before, "after": after})
    return result
