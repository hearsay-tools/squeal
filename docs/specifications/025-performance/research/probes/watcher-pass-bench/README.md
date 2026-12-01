# Probes for `../../watcher-pass-bench.md` (throwaway)

Throwaway scripts that benchmarked the committed `plugins/claude-code` bundles of `squeal--v0.1.733` (before Wave 8) against two commits of `cand/0.1.735` (after rows 025-34 and 025-35) on two boat.dev sandboxes (`large`, 8 vCPU, 16 GB; both deleted after fetch). Never run on a development host.

- `out/e3f1a841c4/`: first candidate (`e3f1a841c4d4a4dac5a43a49239d9218a274b5cc`), sandbox `bx_hd44kbj5`.
- `out/12507db377/`: revised candidate after review repairs (`12507db377a19f6de90c4f33c596a98adc7cfc7a`), sandbox `bx_a4wfc9jt`.

Adapted from `../watcher-cpu/` without `patch.mjs`: both daemons run their unmodified committed `dist/cli/squeal.mjs` bundles with `count.mjs` preloaded via `node --import`.

- `driver.sh <candidate-sha> <out-subdir>`: local driver that archives the repository at `<candidate-sha>`, extracts `plugins/claude-code` from `squeal--v0.1.733` and `<candidate-sha>`, provisions a `large` sandbox with `--no-env`, pushes the inputs, runs `run-all.sh` detached, fetches raw outputs into `out/<out-subdir>/`, records `boat usage`, and deletes the sandbox.
- `run-all.sh`: detached sandbox entrypoint running `setup.sh && bench.sh`.
- `setup.sh`: installs Node 26.13.0 via nvm, records `/proc/cpuinfo` and kernel info to `machine.txt`, initializes the repository as one commit on `main`, and runs `pnpm install --frozen-lockfile`.
- `env.sh`: probe XDG directories, `start_daemon` (preloading `count.mjs`), `stop_daemon`, `mticks`, `pticks`.
- `lib.sh`: `snap`, `wait_quiet`, `window`, `settle`.
- `bench.sh`: 3 alternating rounds (0.1.733 then 0.1.735) of 10 `squeal status --wait 60000` passes; on round 3, one new-ignored-directory rescan (`mkdir -p coverage && echo 1 > coverage/x.txt`) per version; on 0.1.735, the `mmap-write.py` lost-event check on `docs/vision.md` (edit via mmap, `status --wait`, restore to committed bytes via mmap, `status --wait`).
- `count.mjs`, `running.mjs`, `mmap-write.py`: copied from `../watcher-cpu/`.
- `analyze.mjs`: computes per-window and per-kind medians/ranges from `/proc` ticks and `count.mjs` snapshots without requiring `WCPU` log lines.
