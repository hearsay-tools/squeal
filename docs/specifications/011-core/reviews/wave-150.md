PASS 5b09be4e5b2255e27bfb7a8d9abafab6e0cff540

Row 011-488, issue #363. Range `1e904c2852..5b09be4e5b`, candidate `cand/011-488-0.1.755`. Reviewed 2026-12-05. **0 blockers, 0 should-fix, 1 plausible nonblocking note, 0 nits.**

## Verification

All checks below preceded this review-file edit. Local HEAD was the pinned candidate and `git status --porcelain` was empty. The boat.dev verification copy fetched the exact candidate commit and had a clean tracked tree before and after the checks. No full suite was requested or run locally.

```text
git rev-parse HEAD
5b09be4e5b2255e27bfb7a8d9abafab6e0cff540
git status --porcelain
(empty)
pnpm install --frozen-lockfile
Lockfile is up to date, resolution step is skipped
Packages: +325; Done in 337ms using pnpm v12.15.0
```

On boat.dev sandbox `bx_vbpujzgq`, Node 26.13.0, at the same clean commit:

```text
timeout 120 pnpm install --frozen-lockfile
PASS (exit 0; lockfile unchanged)
timeout 120 pnpm run lint
Checked 4886 files in 3s. No fixes applied.
Found 3 warnings. Found 2 infos. (exit 0)
timeout 120 pnpm run typecheck
tsrs --fast --noEmit (exit 0)
timeout 300 pnpm run build
tsrs --fast -p tsconfig.build.json && pnpm run build:plugin (exit 0)
git diff --exit-code
(empty; exit 0)
test -z "$(git status --porcelain)"
(exit 0)
```

The focused command, run once on Node 26.13.0 and once on the exact floor Node 22.19.0:

```sh
timeout 120 pnpm exec vitest run test/daemon/private-dir-parent.test.ts test/daemon/socket.test.ts test/daemon/scratch.test.ts test/slow/slot.test.ts test/harness/user-dirs.test.ts --maxWorkers=2
```

```text
Node 26.13.0: Test Files 5 passed (5); Tests 59 passed (59); Duration 9.77s; exit 0
Node 22.19.0: Test Files 5 passed (5); Tests 59 passed (59); Duration 9.32s; exit 0
Final git status --porcelain: empty
```

The task explicitly requires both Node versions; these focused direct runs supply that evidence beyond Squeal's inherited results. The sandbox was deleted after verification.

Squeal was initially dormant without dependencies. After installation, `squeal checks` reported the default edit-triggered test check. Commands used the session's launcher at `~/.codex/plugins/data/squeal-hearsay/bin/squeal`:

```text
squeal status --wait 60000 src/core/daemon/paths.ts test/daemon/private-dir-parent.test.ts test/daemon/socket.test.ts test/daemon/scratch.test.ts test/slow/slot.test.ts test/harness/user-dirs.test.ts test/harness/bundle-helpers.ts
Revision 0: 1718 selected; 200 current/pass, 1518 unknown; exit 3
squeal status --wait 60000 test/daemon/private-dir-parent.test.ts test/daemon/socket.test.ts test/daemon/scratch.test.ts test/slow/slot.test.ts test/harness/user-dirs.test.ts
Revision 0: no known failures; 5 test files, each with a current result, after 1.7s; exit 0
Worktree: known failures 0; not current: 1520 of 2632 test files (1520 unknown).
```

The broad affected set remains **unverified**, not a full-suite pass. It was not queued wholesale.

Regression evidence:

```text
squeal proof test/daemon/private-dir-parent.test.ts --base 1e904c2852 --timeout 120 --source src/core/daemon/paths.ts
not comparable (budget); 0 runs; exit 3
squeal proof test/daemon/private-dir-parent.test.ts --base 1e904c2852 --timeout 240 --source src/core/daemon/paths.ts
red: fail, run by this command; green: pass, stored result
missing parent, umask 002: Expected "700", Received "775"
missing parent, umask 022: Expected "700", Received "755"
session-root path without XDG_RUNTIME_DIR, umask 002: Expected "700", Received "775"
repair cases: old code throws for modes 711, 750, 755, 775
file verdict: red for another reason; 1 run in 14.2s; exit 3
```

The file-level proof is qualified: its predicate test also throws `TypeError: currentGid is not a function` on the old code, which has no such export. This is not a tool-certified `proven` verdict. The separately reported parent-mode assertions do demonstrate the requested regression, including the session-root case at `test/daemon/private-dir-parent.test.ts:113`. Independent candidate runs above supply green evidence.

A small plain-Node probe using `--import ./test/store/child/register-ts.mjs` created a regular file at 0755, called `preparePrivateDir`, asserted the `is not a directory` error and unchanged mode, then removed its temporary directory. Output: `PASS regular file refused and mode left 0755` (exit 0).

CI: [run 47509893436](https://github.com/hearsay-tools/squeal/actions/runs/47509893436) reports the exact pinned SHA. At the final inspection, Node 24 lint/typecheck/version-sensitive, Node 26 version-sensitive, and Node 22 shards 2/6, 3/6 and 4/6 succeeded. Node 22 shards 1/6, 5/6 and 6/6 were still running. Full-suite CI is **pending/unverified**. The bundle-version and nightly jobs were skipped. Do not treat this report as release evidence for the unfinished jobs.

Benchmark: **unverified/missing**. No base/candidate comparison for row 011-488 or 0.1.755 appears in the row notes, `bench/results/TREND.md`, or candidate range. Process step 6c calls for the relevant subset for daemon/hook changes. This absence is not a blocker or a finding against the implementation.

## Blockers and should-fix

None.

## Nonblocking note

**N1, plausible: pathname replacement during repair when a parent is writable by another uid.** `src/core/daemon/paths.ts:95` checks an inode through `lstatSync`, then calls pathname-based `chmodSync`. An actor allowed to replace that entry in its parent could substitute a symlink between these calls; chmod would follow it before the final `checkPrivateDir` rejects it. No concurrent exploit was reproduced.

The sticky `/tmp` prevents an unrelated uid from replacing the user's top-level `/tmp/squeal-<uid>` entry. Newly created session-root parents are 0700. An existing group-writable parent can permit replacement by another member of that group, including the approved primary-group case. That is the remaining condition, not a reason to reverse the human's repair policy. The existing creation branch also uses pathname chmod. If hardening this boundary becomes a separate row, keep ownership/type validation and chmod on one no-follow directory descriptor and test entry replacement. This is optional hardening, not a fix wave required by this review.

## What fits

- **Honesty and interfaces:** the change alters filesystem preparation, not revision, status or delivery payloads. Function signatures used by callers remain compatible. The new predicate has explicit uid/gid inputs; no parallel-module seam changed.
- **Mode arithmetic:** `mode & 0777` isolates permission bits; `mode & 077` detects permissions outside the owner; `002` rejects world-write independently of gid; `020` requires the primary gid only for group-write. Directory type and uid are checked before any repair. Existing already-private directories retain the old check behavior.
- **Parent creation:** recursive mkdir now receives 0700 for every missing component. The child still gets its explicit chmod. Tests cover umasks 002 and 022 and the fallback session-root path without touching the actual user's fallback directory.
- **Callers:** `sessionRootFiles` prepares `<runtimeDir>/squeal-sessions`; the daemon's socket path outside XDG calls `preparePrivateDir` before bind; `prepareScratch` repairs an eligible user directory before preparing its temp subtree, or retains refusal and fresh-directory fallback. Slow-slot preparation and dormant-listing permits also use this helper. The slot tests now distinguish 0755 repair from 0777 rejection. The existing XDG socket-directory trust rule is unchanged.
- **Rejections:** real symlinks are refused without chmod of the target; a different expected uid is refused without mode change; 0777 is refused; the predicate also tests world-write without group-write (0757), group-write with a different gid, and a non-directory stat. The separate regular-file probe covers the filesystem branch too.
- **Repair tests:** real 0755, 0750, 0711 and primary-group 0775 directories become 0700. Socket, scratch and slot tests check the changed behavior through their caller interfaces; scratch still tests the 0777 refusal and private fallback.
- **Test isolation:** `testProcessEnv` supplies `XDG_RUNTIME_DIR: testRuntimeDir()` before spreading the explicit `env`, so callers retain their own override. `testRuntimeDir` is cached per process, lives beside the private config/state paths, is created at 0700, and shares their exit cleanup. `user-dirs.test.ts` checks the child environment, its directory mode, and an explicit `/r` override.
- **Spec:** C1 states missing parents are created at 0700. C9 states the exact uid/type/world-write/primary-gid repair policy and keeps refusal/fallback for rejected directories. The 2026-12-05 amendment in `status.md:404` agrees with both and records the settled human decision. No board/status drift requiring repair was found in the candidate's in-progress review state.

## Inputs for the next wave

No repair wave is required. Keep all private-directory callers on the shared helper; do not restore the superseded 0755 rejection tests. The coordinator still needs the remaining exact-commit CI results before claiming full-suite success and should record the missing performance comparison under process step 6c. N1, if taken, is a separate hardening row with a deterministic replacement test, preserving the approved reset-to-0700 policy.
