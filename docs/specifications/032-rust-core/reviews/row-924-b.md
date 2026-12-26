# Row 032-924: second review of the update that takes the launch locks first

**PASS on `9e323b2a07028694adf7cdbf59d38eeb86ca73ce`** (range `f1752c1d2d..9e323b2a07`; beside it the bases `f1752c1d2d` and `df51663a62`). The blocker of the first review is gone. No new blocker. One thing asked for is not fully met and existed before: right after an update from an unpatched beta, `squeal stop` can miss the old daemon; that state ends by itself after about 60 s (see 2).

Reviewer: Claude Opus 5.6, because Codex wrote the code and a review comes from the other model family. I read the code first and made my own runs.

## 1. Patched to patched

Two sessions, hooks started as in a real turn: pre and post tool call, two tool calls at once every third time, Stop as `stop` and `stop-slow` together, for Claude Code also the waiter. One operation per round at a random moment, then a red test. Each number is 54 rounds, half Codex and half Claude Code.

| Pause between hooks | Update: good rounds | Rollback to stable: good rounds |
| --- | --- | --- |
| none | 54 of 54 | 54 of 54 |
| 0.2 s | 54 of 54 | 54 of 54 |
| 1 s | 54 of 54 | 54 of 54 |
| 2 s | 54 of 54 | 54 of 54 |

Good means: the operation ended with code 0, both sessions heard the red test exactly once, and no daemon of another version ran. So 0 deaf sessions and 0 beta daemons beside stable in 432 rounds. No operation was refused, no hook failed, and the longest hook that a turn waits for took 0.77 s. 24 rollbacks to stable after two updates in a row, 24 updates to an older version and 20 updates from stable were good too.

The bases in the same runs, at 0.2 and 1 s, 32 rounds each: `f1752c1d2d` had 13 deaf updates and left 5 beta daemons after a rollback; `df51663a62` refused 11 updates and 13 rollbacks after it had stopped the daemon, and left 2 beta daemons.

## 2. From an unpatched version into this one

The installed version does the update, so the old daemon can still come back. 80 rounds for each start version, all four pauses, both harnesses:

| Update from | Good | Refused by the old code, a later try works | Old daemon came back |
| --- | --- | --- | --- |
| beta.134 | 44 | 36 | 0 |
| `df51663a62` | 43 | 34 | 3 |
| `f1752c1d2d` (never published) | 49 | 0 | 31 |

In all 34 rounds with the old daemon each of the two sessions got the line exactly once, also with two hooks at the same moment:

> SQUEAL · not running: the daemon of this clone is Squeal 0.2.0-beta.81, not 0.2.0-beta.901: run `squeal stop` in each worktree of the clone and end the sessions that use 0.2.0-beta.81, then `squeal start`

An agent can act on that. What `squeal stop` then did:

* 16 of 34: it stopped the old daemon, and both sessions heard the next red test at once.
* 18 of 34: it said "No daemon running" and ended with code 0, while the old daemon ran on. `squeal start` then refused with the same sentence as above. This is an old daemon without a registered worktree. It leaves by itself after 60 s, and the next hook starts the right one.

I followed the advice to the letter in 11 further rounds. All 11 healed, 4 at once and 7 after 60 to 61 s, and both sessions then heard the red test made in the deaf time, once each. Left alone, 8 of 10 healed after 60 to 62 s; 2 did not in 100 s, so the advice is needed.

Not a blocker: the delay is at most about a minute, once, on the way out of an unpatched beta, the session has been told, and no failure is lost. Both bases have the same `squeal stop` answer, without the line. For a row and the notes: `squeal stop` should end, or at least name, a daemon of the clone that has no worktree registered.

## 3. Two installations, two clones, two worktrees

Installation A (.81) served clone one, installation B (.901) clone two, each with a linked worktree.

* Both daemons stayed the same processes; neither installation ended the other's daemon, also after hooks, `start` and `status` of B in A's clone. The first hook of B there says the line once and later ones are silent. The base was silent from the start.
* `squeal update` and its rollback in A refuse while B's daemon of another version runs, and stop nothing. The base does the same with the same words.
* `squeal stop --until-start` held against hooks, `squeal start` brought the daemon back, and after a plain `squeal stop` the next hook did.
* Downgrade by hand, with the `current` link set to the older directory: the newer daemon left and the older version served and spoke after 1.8 s. The daemon looks every 3 s. A hook in that short time prints the line although nothing needs to be done. On the base the newer daemon stayed.
* A native home behind a symbolic link, and a copied binary outside any installation: the daemon starts and stays.
* The binary of a version that is no longer selected, called by its own path: `start` now refuses with "operation would block". Correct, but the words do not say why.

Starting costs nothing extra, 40 turns each in alternation (median): `squeal start` 62.8 ms against 63.0 ms on `f1752c1d2d`, the first hook without a daemon 34.6 against 34.5 ms, a hook with a daemon 22.3 against 22.2 ms. Processor time at rest was equal.

## Rust tests

`squeal-cli` `update` and `other_version`, Node 26.13.0: 72 passed, 4 failed; the base 72 passed, 3 failed. Three failures are the same on both ("no worktree Node executable" on this machine). The fourth, `one_execution_through_both_switches`, met a second stable daemon of a worktree before any native daemon ran; alone it passed 3 of 3 on both commits. `squeal-daemon` launch, waiter lock, service, lifecycle, hook and socket: 659 passed, the same single test failed on both. The three `waiting` tests and the touched `other_version` test pass on Node 26.13.0 and 22.19.0. On the red commit `f442e53e09` the two new cases fail, so they test the repair.

`squeal-cli` `lifecycle` and startup tests: 50 and 6 failed on this machine, the same ones on both commits. They say nothing about this change; the candidate's CI must.

`pnpm run check:private` fails on this commit: it takes the hook input in the new test (`waiting.rs`, line 130) for a recorded agent session. It is made up, so no harm, but CI will be red until the test is written differently.

## Builds

One own machine, 8 processors. Release binaries, first 16 digits of the SHA-256: `df51663a62` `2f8afebbcb308e12`, `f1752c1d2d` `19162d44bf62e45b` (both as in the first review), `9e323b2a07` `0d8c38e8dd8756fc`. The second version is the same source with the version .901: `f1291da9c7f5496a`, `5a3fb0a01ad72345`, `9cab9afd44622185`. beta.134 is the published archive.

## Not tested

* macOS. By reading: the program path there keeps `current/bin/squeal`, so the new look counts every program as selected. A waiting old hook would start the new version by that path, and could print the line once without need.
* Real Codex and Claude Code sessions: the hooks were started by a script with their inputs. Pi, OpenCode and Antigravity not at all.
* A hook killed between its mark and its print: by reading, that session then does not get the line again for this daemon.
* Large repositories, slow disks, more than two sessions, and an update while a long test run is under way.
* The full suite, and most `lifecycle` tests, as said above.
