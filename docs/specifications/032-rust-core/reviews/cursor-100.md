OPEN squeal--v0.2.0-beta.100

## Scope

Reviewed `squeal--v0.2.0-beta.89..squeal--v0.2.0-beta.100` (`61fc44970a080ed185871bd79ad8892513535968..afa251cac3c969b08a437c707f23af0610f6acd9`), 113 changed files. The range contains the delivery, first-pass, bounded-news, settlement, and writer-rest changes from rows 616, 623, 624, 662, 668, 671, 675 and 677.

## Verdict and the reported 1.8 s state

No correctness fault reproduced on a healthy copied state. Three independent living sessions for each published package all received the 9,617-byte report at SessionStart, and the later hooks were silent after that report had been delivered:

| package | SessionStart (ms; bytes) | PostToolBatch | UserPromptSubmit | Stop |
| --- | --- | --- | --- | --- |
| beta.89 | 788/827/933; 9,617 each | 42/60/61 ms | 685/1,335/685 ms | 1,802/1,310/1,138 ms |
| beta.100 | 607/638/754; 9,617 each | 66/39/45 ms | 459/473/459 ms | 1,803/1,803/1,803 ms |
| beta.102 | 697/1,065/657; 9,617 each | 78/72/47 ms | 378/355/335 ms | 977/931/1,676 ms |

The original five-session anomaly remains a note, not a FAIL. Its exact saved logs (`/tmp/beta-five-1.log` through `beta-five-5.log`, plus `beta-restart-session.log` and `beta-late2.log`) show every SessionStart, PostToolBatch, UserPromptSubmit and Stop cut at 1,802--1,806 ms with zero bytes. At the end of this bounded follow-up the original daemon PID was gone; the store still had 3,000 failures and 11,000 passes, with no consumers or consumer views. Only stale daemon/waiter lock files remained, and no process held them. The daemon had inherited stdout/stderr as `/dev/null`, so no per-hook daemon log survived. The unique-transcript `bedfresh.py` used for that run was no longer present; the saved copies now differ from stock `bed.py` only in `SQUEAL_RUNNER_HOST`.

A direct beta.100 hook against the earlier state completed in about 235 ms under `strace -f -c`; futex accounted for 0.201722 s (85.73%, 15 calls), with readlink 8.913 ms and lstat 8.504 ms. Thread samples showed the main thread in `hrtimer_nanosleep`, the store writer briefly running then waiting on futex, and the engine in `poll_schedule_timeout`; no live lock owner was found. This leaves the original state **not explained** beyond a dead/stale daemon or a moved-path/runner-host setup artifact. It is not evidence of a beta.100 product blocker because the same build and state shape delivered all reports in the 9/9 corrected sessions.

## Required runs

**B (targeted inputs).** The 3,000-failure current state was selected because it exercises the changed bounded-news and first-pass paths. The three-package table above is the result. The SessionStart report contained the failures once per fresh session; no duplicate report appeared on later hooks. This covers the likely breaking input for rows 662/668, 671/677 and 616/623/624.

**C (upgrade/rollback).** Stable 0.1.812 was run through its bundled Claude plugin hooks in five fresh sessions on the same 3,000-failure state: each SessionStart returned 9,788 bytes (0.58--0.68 s), and PostToolBatch, UserPromptSubmit and Stop stayed silent after the failures were told. Beta.100 was then run on the same state and returned 9,617-byte SessionStart reports. The package switch itself was clean; a direct attempt to drive stable through `squeal hook` is invalid because stable's published integration uses plugin scripts rather than that subcommand. The official `bench/beta-check` driver could not be run here: this sandbox has no GitHub CLI credentials and no Node 26.13.0 (exit 3 before setup).

**A (100 random rounds).** Not completed. The required two-worktree, 100-round driver was not available in the retained sandbox during this pass. No result from this missing run is treated as a product pass or failure.

## Review notes

The diff's changed paths are internally consistent with the tests added beside them: `test_news::silence` separates first passes from no-op silence; `Bundle::passes` commits only while its guard still holds; writer-rest keeps its trust only when the file and SQLite data version are unchanged; and `Outcomes::finish_checked` re-observes both original and newly discovered inputs before accepting a result. `git diff --check` is clean. No damage, unbounded work, duplicate delivery, or wrong-session delivery was found in the runs above.

No full suite was run. The missing A run and the unavailable official C driver keep this review OPEN rather than claiming PASS.
