# Released code: a walk whose input changed and was restored while it ran

Brief: `../tasks/released-walk-provenance-brief.md`. Background: `../reviews/025-58-r2.md` (B1, "What fits and caller audit"). Examined: main `429157e2ce` (0.1.793 content: `f2ff4f02be` plus docs). Every source file read below is byte-identical at tags `squeal--v0.1.791` and `squeal--v0.1.793` (`git diff --stat` empty); `walk-view.ts`, `list-walks.ts` and `proven-walks.ts` are also identical at `squeal--v0.1.785`. Package records (row 025-59) first shipped in 0.1.791, own-walk records (row 025-49) in 0.1.785. Experiments: the throwaway tests in `probes/released-walk-provenance/`, Node 26.13.0, three runs with the same keys and counts each time.

## Verdict

**Package records (row 025-59): affected on all three walk paths.** A walk that reads intermediate bytes stores its packages with the view of the restored bytes. The next start attaches them without a walk and keys differently from a walk here. An older pass then reads current. Only one guard stops this: the change feed's next batch or pass, which re-walks a file whose stat moved with no content change (task 001-159, "touched"). The exposure therefore lasts until that batch applies. If the daemon stops first, it lasts across restarts, because a start's scan drops the touch.

**Own-walk records (row 025-49): written only by the startup walk. Not affected in any tested case.** A raced walk does record its intermediate list. At restart, though, the record's key holds no result, so the miss is walked again. The only run that could store a result there is guarded by the tier's stability check.

**Outside the two rows (found on the way):** a plain stored list proven by a stored walk at its key (rows 023-46 and 011-487, since 0.1.595) is affected across restarts when the runner reports walk entries (vitest, node:test). See P5b.

| Path | Package records (025-59) | Own-walk records (025-49) |
|---|---|---|
| Startup `resolveClosures` (`revision.ts:385`) | **Affected** (P1) | Written; not affected (P4, P4b) |
| Refinement `applyRunnerPart` (`refinement.ts:374-375`) | **Affected** (P2) | Not written (source) |
| Retry `storeRunnerRetry` (`revision.ts:318-341`) | **Affected** (P3, `run --all` retry) | Not written (source) |

## Questions answered

| # | Question | Answer | Tag |
|---|---|---|---|
| 1a | Stored packages trusted without a walk at the next start? | Yes, on every path; the old pass reads current while a walk here keys differently | verified by experiment |
| 1b | Stored list with its own-walk record trusted? | The raced record is written, but the restart still walks: its key holds no result, and a miss needs a stored walk at the key | verified by experiment |
| 2 | Which guards apply? | Only the feed's "touched" re-walk, and the tier's touch check for a run. The lock, `bindWalks` and `refineChanges` cover only a reconciliation that lands between the edit and the restore. The restore's mtime is dropped at the next start | verified by experiment, read in source code |
| 3 | Per path | Table above | verified by experiment |

## Q1a: package records

How it is recorded (read in source code). `storeClosures` (`revision.ts:450-486`) writes each walked list's packages with `views(ref, closure.paths)` computed at write time (`:476-481`). The view comes from the stat cache, which a restore before reconciliation leaves at the original hash. Released code takes no view before the walk. A start attaches the packages wherever the current view equals the stored one (`list-packages.ts:252-264`, via `storedOf`, `bootstrap.ts:162,170,681-683`). The stored list proves itself by row 011-487's rule when it names no absent path (`proven-walks.ts:114`), so no walk runs.

Experiment (the review's install graph: `ext@1` depends on `ext2@1`; direct `ext2` moves to v2). Main's `src/a.ts` imports `ext` and `ext2`. A pass is stored at K1 under the first install. After the install moves, a walk is forced. Inside the runner's awaited closure call, `src/a.ts` is rewritten to import `ext` alone and then restored to identical bytes. Next comes a restart with a failing runner. The control deletes only `test_file_list_package_views` and starts again.

| Case (path) | Raced session | Next start | Control (package rows deleted) |
|---|---|---|---|
| P1 startup | 1 walk, key = K1 (`3131…`), current | **0 walks, K1, current** | 1 walk, `ce8d…`, stale |
| P2 refinement | 2 walks, K1, current | **0 walks, K1, current** | 1 walk, `ce8d…`, stale |
| P3 `run --all` retry | 2 walks, K1, current, 0 runs | **0 walks, K1, current** | 1 walk, `ce8d…`, stale |
| P1-clean (no race) | 1 walk, `ce8d…`, stale | 1 walk, `ce8d…`, stale | n/a |

A pass stored under another install reads current in the raced session and after a restart. A walk here gives `ce8d…` and reads it stale. The raced walk's revisions show no `src/a.ts` change at the start (P1: only `node_modules/.pnpm/lock.yaml`), so the cache held the original hash before and after.

The false-current outcome needs a result already stored at the intermediate key, as in this construction (an install that moves a direct package another import still reaches at its old version). With no result there, the start finds a miss. The run that follows tests the current bytes but stores them under a key that leaves out the intermediate walk's missing packages; any install change then moves the view and drops the record (`walk-view.ts:47-50`). Inferred from source; this second case was not run.

## Q1b: own-walk records

Read in source code. Only `resolveClosures` passes `own` to `storeClosures` (`revision.ts:412`); refinement (`refinement.ts:375`) and retry (`revision.ts:335`) do not. `ownWalksOf` (`walk-view.ts:79-103`) compares the stored list and the view before the walk with those after it. The view comes from the same stat cache, so an edit and restore inside the walk leaves both equal (the case B1 of the review names). An own walk proves only a list that `unprovenBy` leaves unproven (`proven-walks.ts:150-159`). For a miss, `provenWalks` also needs a stored walk at the key (`:228-232`), and a runner without walk entries never stores one.

Experiment. `src/a.ts` first imports `./gone` (absent), so the list `[T, src/a.ts, src/gone.ts]` names an absent path and there is no writer walk. It then imports `./b`. The raced start walk reads the old bytes.

- P4 (a run in the raced session): the own-walk record is written with key `b7df…`. The run's stability check found `src/a.ts` touched. No result was stored at `b7df…` (`atOwnKey: []`), a refinement walked again, and the list became `[…, src/b.ts]`. The next start, after an edit of `src/b.ts`, walks once and reads stale, the same as the control. Not affected.
- P4b (no run in the raced session): the record holds the intermediate list. The next start proves it by the record and keys `b7df…`, a miss, so the recheck walks (1 walk) and corrects it. Not affected.

The record is wrong, but in this worktree no path puts a result at its key without first passing a touch check. Not tested: a runner with walk entries whose writer walk names a resolved target absent here.

## Q2: guards

| Guard | Effect on this race | Evidence |
|---|---|---|
| Scheduler lock across the startup walk (`scheduler.ts:478-479`) | Defers a batch until after the walk; rejects nothing itself | P1-between: the batch fired mid-walk applies after the restore |
| `refineChanges` + `bindWalks` (`batch.ts:81-82`, `fresh-walks.ts:48`) | Drops a walk only when a reconciliation records the intermediate bytes as a content change during the runner phase. `run --all`'s retry runs under the lock and passes no `changedMeanwhile` (`checkpoint-requests.ts:153-160`); only outage recovery does (`request-intake.ts:250-255`) | P2-between-await: revisions 3 (`2e50→946b`) and 4 (back), 4 walks, next start keys as the control |
| Change feed events after the restore | Reconciliation drops an unchanged hash (`reconcile.ts:81-84`), but the stat moved, so the path is `touched` (`batch.ts:32-34,62`, `stability.ts:64-77`). The runner part re-walks the files whose closures name it (`refinement.ts:228`), rewriting list and packages. sameStat compares mtime, ctime, size and inode (`stat-cache.ts:17-21`); a write always moves ctime | P1-after, P2-after, P3-after: one extra walk, next start keys `ce8d…` as the control |
| Feed start pass in the daemon | The daemon starts the scheduler (baseline walk) first, then the feed and its start pass (`daemon-loop/index.ts:74-77,132-160`). That pass is the "after" batch for a startup walk | read in source code; modeled by P1-after |
| The restore's mtime at the next start | The start's scan reconciles cached paths with no touched handling (`keying.ts:338-343`), so the touch is lost | P1, P2, P3 next start: 0 walks |
| Tier stability check (task 001-168) | A run whose key names a touched path is withheld and the file walked again | P4: 2 runs, no result at the own-walk key |

So in a live daemon with a working watcher, the false key lasts from the raced walk's commit until the next batch or pass applies. During that window, status reads the old pass current. It becomes durable only if the daemon stops inside that window; the next start then trusts the package record.

## Outside the brief: plain lists with walk entries (P5b)

`src/a.ts` imports `./b`; the raced start walk reads `import "./c"`. The stored list is `[T, src/a.ts, src/c.ts]`, with no absent path. With walk entries (`imports`), the raced walk is stored at its key, so a later start's miss is proven without a walk (`provenWalks`, row 023-46) and runs at the intermediate key. After `src/b.ts` changes, the next start walks 0 times and the pass reads current; the control (list deleted) walks and reads stale. Without walk entries the miss is walked and corrected (P5b-false). This predates 025-49/59 (`proven-walks.ts` since 0.1.595). The walk entries carry `sha1`, "the sha1 of the bytes the runner read and walked" (`types/runner.ts:108-116`), and no publication compares it with the cache's hash today. Verified by experiment; the sha1 point is read in source code.

## Recommendation for Squeal

1. Treat released 0.1.791 to 0.1.793 as affected for package records on all three paths, in a narrow window: an edit restored during a walk, the daemon stopping before its next batch or pass, and a result already stored at the intermediate key. Own-walk records in 0.1.785 and later are not shown affected.
2. Both repair options in `025-58-r2.md` apply to released code too. The signal released code already has is the touch; it is lost only at a restart. Two options, inferred and not designed here: a start that treats the touched closure paths its scan found the way a batch does, or that drops the proof records naming them; or, for runners with walk entries, comparing each entry's `sha1` with the bytes keyed.
3. Any regression for the 025-58 repair should include P1/P2/P3 without a batch (affected today) and P1/P2/P3-after (the guard).

## Open questions

- Not run: Node 22.19, and a real daemon with its feed (the feed is modeled by explicit batches here).
- Not determined: how often a daemon stops between a walk and its next batch in practice. No probe or benchmark measures it.
- Not tested: an own-walk record with a writer walk that resolved a target now absent (`resolved-target-absent`).

## Sources

- Source at `429157e2ce`: `src/core/scheduler/{revision,refinement,walk-view,proven-walks,bootstrap,fresh-walks,batch,stability,keying,scheduler,checkpoint-requests,request-intake}.ts`, `src/core/store/{list-packages,list-walks}.ts`, `src/core/revision/reconcile.ts`, `src/core/hash/stat-cache.ts`, `src/core/daemon-loop/index.ts`, `src/core/types/runner.ts`.
- Probes and raw output: `probes/released-walk-provenance/` (`results-node26.txt`).
