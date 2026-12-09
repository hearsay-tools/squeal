# Probes: pytest-ci-record-export (throwaway)

Throwaway experiments for `../../pytest-ci-record-export.md`. Not product code, not tests, not maintained. Each runs against fixture clones under `$TMPDIR` (a copy of `test/fixtures/pytest/small`, or `gen-big.py`'s output, synced with `uv sync --locked` plus `uv pip install pytest-xdist pytest-cov pytest-split pytest-shard`). Never run them in the repository: pytest writes `__pycache__` beside the files it imports.

| Path | What it does |
|---|---|
| `ciruntime/` | A CI-mode runtime: `sitecustomize.py` (per-process events file, asks for the plugin through its own process's `PYTEST_ADDOPTS` or `PYTEST_PLUGINS`), `squeal_ci_pytest.py` (registers the committed `squeal_pytest` hooks, records a `ci` record and per-file `selection`), `_squeal_evidence.py` (a `sys.addaudithook` evidence writer in `evidence.cjs`'s line format, optional import-candidate probes). |
| `setup-runtime.sh <out> <dist/pytest>` | Assembles the runtime from `ciruntime/` and a copy of the bundle's `squeal_pytest.py` and `sitecustomize.py` (copy the bundle's `dist/pytest` to `$TMPDIR` first, so no `__pycache__` lands in the repository). |
| `attach/attach.py` | Question 1: each CI-shaped invocation plain and recorded; compares output and exit code. `ATTACH_MODE=addopts` (the daemon's attach), `plugins` or `site` (the runtime above). |
| `results/results.py` | Questions 2 and 3: one CI invocation against the daemon's batches of 5, per file. |
| `results/merge.py` | Question 3: every group of a pytest-split or pytest-shard split, merged per file. |
| `evidence/certify.py` | Question 4: certifies each closure input of a daemon export under the endpoint, audit and combined rules. |
| `evidence/cost.py` | Question 4: wall and CPU time per recording level. |
| `out/` | The outputs the findings cite, paths relative to the fixture. |
