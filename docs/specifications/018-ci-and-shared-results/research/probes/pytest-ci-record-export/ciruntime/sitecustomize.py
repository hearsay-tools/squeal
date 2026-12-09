"""Throwaway probe runtime (topic pytest-ci-record-export). Not product code.

A CI-mode start-up hook for every Python process of a recorded command, put
first on PYTHONPATH by the probe scripts, beside a copy of Squeal's committed
`squeal_pytest.py` and Squeal's `sitecustomize.py` (copied as
`_squeal_site.py`). With `SQUEAL_PROBE_CI` (a directory) set:

1. Each process writes its own events file, `<dir>/events/<pid>.jsonl`, so
   pytest-xdist's controller and workers do not interleave in one file.
2. The plugin is requested through `PYTEST_PLUGINS` from inside this process
   (appended to the project's value), never through `PYTEST_ADDOPTS`: a
   process that ignores PYTHONPATH (`python -I`, `-E`) never runs this file,
   so it never asks pytest for a module it cannot import. `squeal_ci_pytest`
   removes the name again once loaded, so children inherit the project's own
   value and decide for themselves.
3. With `SQUEAL_PROBE_EVIDENCE=1`, a `sys.addaudithook` hook records read-time
   evidence in `evidence.cjs`'s line format (`{"e":{path:blob|null}}`,
   `{"w":[path]}`, `{"t":[path]}`) into `<dir>/evidence/<pid>-py.ndjson`.
4. Then Squeal's own `sitecustomize` runs (spawned and written records, and
   the chain to the environment's own `sitecustomize`).
"""

import os
import sys

_ci = os.environ.get("SQUEAL_PROBE_CI")
if _ci:
    os.makedirs(os.path.join(_ci, "events"), exist_ok=True)
    os.environ["SQUEAL_PYTEST_EVENTS"] = os.path.join(_ci, "events", f"{os.getpid()}.jsonl")
    # SQUEAL_PROBE_VIA=plugins: append to PYTEST_PLUGINS (read after entry-point
    # plugins load). Default `addopts`: prepend `-p squeal_ci_pytest` to
    # PYTEST_ADDOPTS in this process only (read before entry points, as the
    # daemon's own `-p`). Either way the plugin gives the project's value back.
    _via = os.environ.get("SQUEAL_PROBE_VIA", "addopts")
    _var = "PYTEST_PLUGINS" if _via == "plugins" else "PYTEST_ADDOPTS"
    os.environ["SQUEAL_PROBE_PROJECT_VAR"] = _var
    os.environ["SQUEAL_PROBE_PROJECT_VALUE"] = os.environ.get(_var, "<unset>")
    if _via == "plugins":
        _names = [n for n in os.environ.get("PYTEST_PLUGINS", "").split(",") if n.strip()]
        os.environ["PYTEST_PLUGINS"] = ",".join([*_names, "squeal_ci_pytest"])
    else:
        _own = os.environ.get("PYTEST_ADDOPTS", "")
        os.environ["PYTEST_ADDOPTS"] = ("-p squeal_ci_pytest " + _own).strip()

    if os.environ.get("SQUEAL_PROBE_EVIDENCE") == "1":
        import _squeal_evidence

        _squeal_evidence.install(_ci)

_here = os.path.dirname(os.path.abspath(__file__))
_site = os.path.join(_here, "_squeal_site.py")
if os.path.exists(_site):
    with open(_site, encoding="utf-8") as _f:
        _code = compile(_f.read(), _site, "exec")
    exec(_code, {"__file__": os.path.abspath(__file__), "__name__": "sitecustomize"})
