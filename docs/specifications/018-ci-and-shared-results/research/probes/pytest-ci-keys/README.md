# Probes for `research/pytest-ci-keys.md` (throwaway)

These scripts are throwaway. They answered one research question on 2026-12-09 and are kept only as evidence. Run them only in a scratch directory under `$TMPDIR`, never in a checkout you care about. They used the CLI bundle committed at `cdace24fe0` (`plugins/claude-code/dist/cli/squeal.mjs`, 0.1.782), Node 26.13.0 and 24.21.0 (nvm), uv 0.12.2 and 0.11.0, uv's CPython 3.13.14 and 3.12.3, and the system CPython 3.12.3.

- `inputs.py`: dumps the inputs Squeal's pytest environment hash reads (`src/runners/pytest/environment/hash.ts`), with the worktree root written `<worktree>` as `portablePaths` does, and build facts a narrower key could read (SOABI, sysconfig platform, libc, prefix), the parsed `pyvenv.cfg` and each distribution's `INSTALLER`.
- `diff_inputs.py`: prints the leaves two dumps differ in.
- `normalize.py`: which dumps key equal under the candidate normalizations N0 (today) to N3 (header of the file).
- `setup-variants.sh`: builds a developer clone of `test/fixtures/pytest/small` and CI-shaped clones (`home/runner/work/small/small`) whose environments differ in one way each, then diffs their dumps. Needs `BASE`; `UV_OLD` and `PY312_UV` for two of the variants.
- `run-import.sh`: on those clones, the developer daemon runs and exports; each CI-shaped clone imports that export with no daemon, starts, restarts, runs and exports; then `compare.py` compares keys and descriptors. `CI_VARS=1` adds `CI=true GITHUB_ACTIONS=true` to the B side; `NODE_VERSION` picks the Node the daemons run on. Needs `BASE` and `SQ_CLI`.
- `container-parity.sh`: one throwaway image (debian:bookworm-slim, a copy of uv's CPython 3.13.14, uv), two containers, one checkout at the host path and one at `/__w/small/small`, each with `.venv` built offline from a wheelhouse made on the host. Removes its image. Needs `BASE` and `WH`.
- `optimize/`: three files that show `PYTHONOPTIMIZE=1` turning a helper-module assertion failure into a pass and `PYTHONWARNINGS=error` turning a pass into a failure.
- `out/`: the outputs these runs printed, with `$TMPDIR` and `~` in place of real paths.

Every script stops the daemons it starts. Afterwards, check `/proc/<pid>/cwd` under the scratch dir and remove the dir.
