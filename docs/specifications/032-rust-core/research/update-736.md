# 032-736: update from a published version on a used pytest and container store

2026-12-26. Question: after the update, is every answer right, does the daemon start and finish its catch-up, and how much runs again?

**Verdict.** No update gave a wrong pass or a wrong failure, every daemon started, and only what the changed keys explain ran again. One case needs a hand: the installer refuses to update a *running* stable 0.1.812 that has container projects, until the user stops Squeal there; beta.120's installer refuses in the same way.

## Versions and method

| | Version | Commit | Installed by |
|---|---|---|---|
| A, before | 0.2.0-beta.120 | `0e86edd3fe` | its published `install.sh --prerelease --version 0.2.0-beta.120 --claude-code --yes` |
| B, before | 0.1.812 (stable) | `ace84ed8f3` | its published `install.sh` (Claude Code plugin) |
| After | 0.2.0-beta.137, a stamp in the sandbox only | `6a76d9eb54` | the same command with `--version 0.2.0-beta.137 --release-source <dir>`; a musl release build, package check passed |

- Two sandboxes, real Docker 29.7, Node 26.13, Python 3.12, pytest 8.4.2. Default settings, so the baseline is lookup-only: a start runs nothing that is only missing or stale.
- Project **py**: 10 pytest files on the machine. Project **dk**: 24 files in containers, of which **venv** 8 pytest files (mounted `python -m venv`), **img** 7 pytest files (the image's Python), **node** 9 `node:test` files. Each group has a standing failure; `test_env` and `env` fail if one package more is present.
- The old version first did a full pass, break and fix, new content and undo, a branch and back, and a second worktree with its own content and its own failure.
- Each answer was compared file by file with a direct run in the same tree: `python -m pytest -q --tb=no -rfE -p no:cacheprovider` and `node --test <file>`, for dk through `docker run`. Runs are counted from the run records in the store. After the updates and the way back, 218 answers were compared: none wrong; an answer with stale or unknown files names them as such.
- Commands: `squeal status`, `squeal status --wait <file>`, `squeal run --all --wait`, the installed SessionStart and post-edit hooks, `squeal stop`, `squeal ps`.
- "Live": the old daemon still ran at the update. "Stopped": `squeal stop` in each worktree first. "No full run": status, new worktrees and edits came before any `run --all`.

## Daemons

| Trial | Before | After the installer | After the first hook |
|---|---|---|---|
| A live | beta.120: 110639 (py), 111902 (dk) | none | beta.137: 196062, 196145 |
| A stopped | 304083, 305354, then none | none | 390698, 390763 |
| A live, no full run | 490443, 491735 | none | 592107, 592170 |
| A live, package in the third worktree | 577859, 578624 | none | not recorded; no old daemon was left and the installed program was beta.137 |
| B live | 0.1.812: 156965, 157299 (py), 157654, 161236 (dk) | refused, see below; then none | 164851, 164935 |
| B stopped | 25758, 26083, 26463, 30348, then none | none | 33201, 33266 |
| B live, no full run | 267760, 268130, 268510, 272706 | refused, see below; then none | 276388, 276447 |

## 1. Right after the update, no edit (worktrees one and two)

| Case | Expected | Seen | Files run, per worktree | |
|---|---|---|---|---|
| A, status | venv not current, the rest current | live: venv 8 stale, the rest current; stopped: all current, from the store "as of" the stop | 0 | right |
| A, `run --all` | venv once more | venv 8, img 0, node 0; **py 10** | dk 8, py 10 | right |
| B, status | not current where keys differ | py stale if live, current if stopped; dk current from the store (stopped by hand) | 0 | right |
| B, `run --all` | everything once: stable's keys differ | py 10, dk 24 | dk 24, py 10 | right |
| Hook at session start | names the standing failures | named in all four worktrees | 0 | right |
| 260 s without a touch | no wrong answer | stale stays stale and is shown so, as in both old versions | 0 | right |

The py files that run again are not from the update: beta.120 without an update also runs 10 of 10 after a plain restart (row 032-741), stable 0. A stale standing failure is listed under "Earlier failures", not as passed.

## 2. Work after the update

| Case | Expected | Seen | Files run | |
|---|---|---|---|---|
| break, fix | told as failed, then passed | so in each group | break 1 per group and the computed import; fix only the computed import | right |
| new content, undo | undo from the store | undo 0 | 1 per group, then 0 | right |
| content or branch that only the old version ran | right; a run is allowed | runs once (no whole-set digest in the old record), back 0; stale venv files run both ways | 1 per group | right |
| **third worktree over beta.120's results**, before any full run | takes over what has the same key | py takes over 8 of 10, dk 11 of 24; the standing failures run | py 1, dk 2; then `run --all` py 2, dk 13 | right |
| **then one package more in that worktree** | its files run, none stays taken over | py 10 and venv 8, `env`, computed ran by themselves; the other img and node results stay | py 10, dk 10; then `run --all` right | right |
| **another worktree that has the package from the start** | nothing taken over that can see it | py 0 of 10, venv 0 of 8 taken over; `test_env` and `env` fail as in the direct run | py 10; dk 14 of 24 left for `run --all` | right |
| third worktree over stable's results | nothing: keys differ | all unknown | 0; `run --all` py 10, dk 24 | right |
| third worktree after a full run | takes over | py 9 of 10; dk all but venv, the computed import and (A) four files | py 1, dk 2 | right |
| then one package more in it, `run --all` | its files run | py 10, venv 8, `env`, computed; img 0 (its install is the image) | py 10, dk 10 | right |

## 3. Back to beta.120 (A, live and stopped)

It installs, starts (277229, 277309; 467294, 467358) and answers right. venv 8 is stale and runs once, py 10 runs on `run --all`, break and fix are told right.

## To know, none of it new in this version

- **The installer refuses while stable's containers live.** "Squeal 0.1 processes are still running and could write after the switch: PID ... in /", exit 1, nothing changed. The six processes were stable's idle runner hosts inside its containers. `squeal stop` in the worktrees of the container project lets the update through; the message does not say that the processes are in containers.
- A worktree stopped by hand stays stopped after the update. `status` says "No daemon is running for this worktree" and "as of revision N"; `status --wait <file>` gives no verdict (exit 3). Four answers of the last B trial are of this kind and are not counted as right.

## Not tested

- Other agents than Claude Code, macOS, Podman, remote Docker, `uv` environments and coverage. An edit or a run in flight at the moment of the update. A way back to stable.
