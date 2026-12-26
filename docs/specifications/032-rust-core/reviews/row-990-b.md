PASS adbcb87187828f4a7fc3a0cd56658f8c94052dfc

# Row 032-990, half B: containers, and the damage part 1 could do

First pass on `ab6178010a` (base `e63cce4cd2`): FAIL, two blockers. Both are repaired. The re-review on `5b688e2528` and on the final head `adbcb87187` covers repairs (1) and (2). Repair (3), the stop, belongs to another reviewer. Release builds on rented sandboxes, Node 26.13.0.

## The three required runs

### 1. The fault in containers

A test asks a server and starts it only when nobody answers. 5 bad edits, each followed by a good one, 3 test files per runner in one run, 9 files. Squeal runs node:test, Jest and pytest in a container; Vitest has no container setting. "Wrong" counts test files over the 10 edits.

| Image, child | base wrong | head `ab6178010a` wrong |
|---|---:|---:|
| Debian slim, detached | 45 | 0 |
| Debian slim, child | 15 | 0 |
| Alpine (BusyBox), detached | 45 | 0 |
| Alpine (BusyBox), child | 15 | 0 |
| Debian, image user not root, detached | 45 | 0 |
| Debian without `grep`, detached | 45 | 45 |

- Squeal starts every container with `--init` and the user of the host, so "without `--init`" and "root" do not occur.
- A server that starts itself again on TERM (Debian) and one that ignores TERM (Alpine): 10 edits each on `adbcb87187`, 2 test files for each of node:test, Jest and pytest, 0 wrong. A first run on `ab6178010a` was spoilt by my own cleanup and does not count.
- Real programs on `adbcb87187`: a fastify server and a Flask server of the repository's own source, 4 test files, child and detached, 10 edits, in a container and outside. Final head: 0 wrong of 40 edits. Base: 20 wrong of 40, every bad edit. No server left when a setup ran alone (Flask).
- Edits every 0.4 to 1.5 s while container runs were under way (`adbcb87187`): 8 rounds, the last edit of each was judged right in 8 of 8.

### 2. Nothing else is ended (invariant 2)

- 12 trees at once (Vitest, node:test, Jest, pytest; each as a repository, a second worktree and a clone), 193 edits in 60 s. Every test keeps a child and a detached process and fails when one ends early. 0 ended early. A control kill by hand was seen by all four runners. After `squeal stop` head left 0 of these processes, base 915.
- Beside them, all alive at the end: a plain process, one with a mark of the stable, one with the mark of another live process, one with the mark of a dead daemon of another tree, and a container of the user.
- Vitest with a server from `globalSetup` and an esbuild service in its main process, pools `forks` and `threads`: 6 of 6 edits right each, the server lived until the stop.
- A daemon that already ran in another repository is not touched by a test that calls `squeal` there.
- The two blockers below.

### 3. Real projects in Docker, base beside head `ab6178010a`

| Project | Edits | Results | Median base / head | Sum base / head |
|---|---:|---|---|---|
| click (pytest, 19 files, about 1,470 tests) | 20 | the same in 20 | 11.7 / 11.9 s | 316 / 325 s |
| fastify (node:test, 27 files) | 10 | the same in 9 | 19.3 / 16.5 s | 222 / 266 s |

The 10 breaking edits of click were judged again by plain pytest in a fresh container: base and head agree with it in all 10. The one fastify edit that differs makes tests hang: head had not settled after 120 s, base after 67 s. Repeated alone, neither settled and both kept 4 files as "unknown", so I do not count it against this change.

## Blockers of the first pass, both repaired

1. **A warm Jest worker lost a service it still needed.** Jest in ESM mode with a transformer that calls `esbuild.transform()`: from the second edit on, right code failed with "The service is no longer running" (4 of 6 edits; base 0 of 6; the stable fails too, 5 of 6). `899278f275` shuts a worker down whose batch left a process. `5b688e2528` and `adbcb87187`: 6 of 6 right. 16 Jest files on up to 4 workers, each with a child and a detached helper from its own batch until its `afterAll`: no helper lost, a bad edit found in all 16 files (`5b688e2528`, 5 edits; `adbcb87187`, 4 edits before my time limit ended the run), about 23 s per edit on base and on head.
2. **A run ended the runner hosts of another repository's daemon.** A test that calls `squeal start` in a repository without a daemon handed its mark on. With node:test outside, that daemon said "no runner here can list test files" for good, also after more edits and a second `squeal start`. With Vitest outside, each later run ended the host again. `90fb3775ee` removes the mark in `validation_env()`. `5b688e2528` and `adbcb87187`: right after every edit, with both outer runners.

## Also run

- Invariant 6: results of base stay with `ab6178010a` and with `adbcb87187`, also after a restart (5 runs in the store before and after; four runners).
- The row's own tests on `adbcb87187`: `test/runners/jest/warm.test.ts` 29 passed; squeal-engine `leftovers` 19 passed, the ignored ones included; squeal-hosts `wrapper` 1 passed; squeal-cli `outer_run` 1 passed; the squeal-wire library 39 passed, 4 ignored, in 6 of 6 runs. One squeal-wire test fails when its neighbours run at the same time, see the first note.

## Notes

- **A test of repair (3) can turn CI red.** `a_stop_beside_a_run_is_no_error_for_a_detached_child_that_it_ended` (`squeal-wire/src/client/tests/leftovers.rs:124`) uses the same mark, Jest with run `one`, as `a_run_without_an_answer_leaves_nothing_either`. `cargo test` runs both in one process, so the sweep of one ends the process of the other, before the stop is called. The two together: 8 of 8 failed. The filter `leftovers`: 20 of 20 failed. Alone 20 of 20 passed, one thread 3 of 3, whole library 6 of 6. It is a fault of the test; a different run id for each test repairs it.
- An image without `grep` keeps the fault, and nothing says so. Debian, Alpine, Red Hat's minimal Node and Python images and Chainguard's `-dev` images all have `grep`.
- A daemon whose host dies during its first listing never lists again. Seen in blocker 2, where the sweep ended the host; I did not look into whether base does the same after another cause of death. Repair (2) takes this one cause away.
- A stable `squeal ps` does not know a beta's marks and may name a beta's long test process as an orphan (read in the code, not run).
- `plugins/*/dist` is not rebuilt on the branch; `pnpm run build` changes it. It has to be in the landing.

## Not tested

- Repair (3), `squeal stop`, a settings change and an update during a run: the other reviewer.
- A real Claude Code session that a test starts, with a dev server in its shell. By the code such a server has the mark and is ended, as in the stable.
- The container matrix, the 12 trees and the click and fastify timings on `adbcb87187`: they ran on `ab6178010a`. On the final head I ran the real programs, the servers that are hard to end, the edits during runs, both blocker repros and the restart check.
- Podman, rootless Docker, Compose networks, macOS, a remote machine, Node 22.19.
