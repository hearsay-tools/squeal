FAIL 1e51dc9a560899ea5a76a4e3db2dfc3a9ba69a59 (row 032-888 parts 2 and 3, 4b95a6aad5..1e51dc9a56): one blocker, B1
PASS 9ff7d40aa0 (row 032-980, 1e51dc9a56..9ff7d40aa0) for its own change; it contains B1 of 888, so it cannot land before that repair

Reviewer: Claude Opus 5.6, reading Claude code. The invariants were written down before the range, its tests and its notes were read.
Runs: real Docker, release builds, a sandbox with 8 CPUs, node:test, Jest 30 and pytest in one image. Controls: base 4b95a6aad5 and stable 0.1.812.
"Right" means: the told result carries the edit just made, the Node or Python version, the image, a file of the installed package, the container's id and the env, and equals what the plain runner says in that container.

## B1 (888, blocker): Jest tells an old result when a test leaves its server running

A Jest test starts its server as an ordinary child process, asks it, and does not end it. The next edits change the server's source.
Now the warm Jest worker lives on in the open host, and the child with it. The next run's own server cannot take the port, and the test talks to the old one.

| source after the edit | base 4b95a6aad5 | stable 0.1.812 | 1e51dc9a56 | 9ff7d40aa0 |
|---|---|---|---|---|
| ok2 | PASS | PASS | PASS | PASS |
| bad1 | FAIL | FAIL | **PASS** | **PASS** |
| ok3 | PASS | PASS | PASS | PASS |
| bad2 | FAIL | FAIL | **PASS** | **PASS** |

- The other order (bad1, ok2, bad2, ok3) gives the wrong FAIL: ok2 and ok3 told FAIL with "bad1" in the message. Base and stable: 4 of 4 right.
- Cause: on the base the runner host ended with each run, its worker with it, and the worker's process group was killed (`src/runners/jest/run/warm.ts`, on the worker's exit). Now the worker stays, so nothing ends what a run's tests started.
- Stable keeps the worker too and is right: its daemon stops, after each run, every process with the mark `SQUEAL_DAEMON_CHILD` (`src/core/daemon/escaped.ts`). The Rust hosts start tests without that mark and have no such sweep.
- node:test is right here: each run has a process group of its own.
- Wanted: what the tests of a run started ends with that run, before the next one, also in a container.

Same cause, for the repair to cover or to leave out knowingly:
- Jest without a container has it already on the base, as a wrong PASS (row 032-990). Stable is right. Plain Jest also leaves the server running, and its next run passes wrongly.
- A child started `detached`: wrong for node:test and Jest in a container, on the base too. Stable is right. Such processes gather in the container until it goes.
- A server or a timer inside the Jest process (not a child) also reaches the next run. A port left open: FAIL on this range and on stable, PASS on the base. A timer that throws 0.9 s later hits the next file: 5 of 5 edits here, 1 of 5 on stable, 0 of 5 on the base. Stable has this fault, so not counted as a blocker.

## Run (a), changes of the container: right

- 9 changes while nothing runs (restart, rm -f and a new container with the same name and labels, rm -f, image moved, package changed, other Node, kill, `sh` killed, env in the settings), 3 runners, base and candidate: all right.
- 6 kinds per runner at 7 moments from 0 to 1.6 s after the edit, so in the questions and in the run: 126 on the candidate, 126 on the base, all right.
- Consent taken away, idle and in a run: no result is told, host, shell and container are gone after the next edit; without an edit they stay until 120 s of rest, as on stable. Given back: right.
- Pause, idle and for 6 s in a run: no old result, right after it. Stop while paused: under 1 s (stable about 30 s).
- 12 kinds of edits against the open host (transitive import, file removed and back, runner config, ten quick edits, 400 new files, a file changed inside the container without a package): all right.
- 13 more kinds of leftovers (globals, process.env, cwd, patched built-ins, umask, module cache, exit, kill of itself or its parent, 3 MB of output, closed stdin, endless loop): no worse than the base.

## Run (b), nothing left and nothing stuck: right

- SIGKILL of the docker client, the host, the shell and its client, idle and in a run: right, in 0.5 to 4 s. A stopped (SIGSTOP) host: right after 32 s.
- Three losses in a row in a run: the old way, right, with the remark in status.
- SIGKILL of the daemon: after 3 s no process of ours outside or inside; the bare container stays, as on the base. The next start is right with one container.
- dockerd restarted idle, early, twice in a run, and down for 6 s: right each time, no client left.
- Update to a next version twice and rollback to 0.1.812, idle and in a run: no container and no client left at once, the next edit right.
- 5 worktrees with 3 runners each at once (paths with a space, a quote and a non-ASCII letter): 75 results, no mix-up. After 125 s of rest: 0 clients, 0 containers; the first edits after it as quick as on the base.
- `sh` silent, endless noise or a banner: right. No `sh` at all: refused with a reason, as on the base.

## Run (c), speed, 20 edits each in turns, edit to told, p50 / p90 in ms

| | stable | base | 1e51dc9a56 |
|---|---|---|---|
| node:test, 1 file | 464 / 529 | 1520 / 1813 | 563 / 623 |
| node:test, 61 files | 477 / 1545 | 1513 / 1920 | 511 / 697 |
| Jest, 1 file | 453 / 540 | 2034 / 2415 | 579 / 765 |
| Jest, 61 files | 525 / 614 | 2420 / 3171 | 634 / 921 |
| pytest, 1 file | 480 / 1537 | 891 / 1142 | 894 / 980 |
| pytest, 61 files | 535 / 1601 | 1053 / 1373 | 1014 / 1285 |

No runner is slower than on the base.

## Row 980

- All daemons killed, then a container started in the main worktree: gone are the containers of the two worktrees whose git record is gone, and only those. Kept: a live worktree, one moved with `git worktree move`, one moved by hand, another clone, a removed worktree of another clone, a container of the user with a name like ours. A start in the other clone then removes that clone's own leftover. On 1e51dc9a56 all of them stay.
- A disk unmounted and mounted again, with a repository, a linked worktree, and a worktree outside whose repository is on it, daemons killed: nothing removed while it is away or after; all three right afterwards, one container each.
- Not the sweep, but new with this row: while the daemon LIVES and a worktree's path vanishes (moved, or its disk is away), the daemon now also removes that worktree's own idle container. Before, its docker command could not start, because its folder was gone. The next edit gets a new container and is right (about 3 s). Read strictly this is "a worktree that lives"; nothing wrong is told and nothing of the user is touched, so it is not a blocker. The coordinator can decide otherwise.
- Docker runs from the temp folder only when the worktree's folder is gone, and then only with container ids, no compose files. Read, not run.

## Not tested

macOS, rootless Docker, Podman, a remote Docker context, more than one user on one Docker, memory over days.
