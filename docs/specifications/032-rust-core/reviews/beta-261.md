# Beta.261 combined review

Source `e6b193722ba68d9a1725c12d48eca93bfcf4ff0f`, base `e33e32e0183bfba429ee4fe4d2be26fa885dd7e8`.
`git rev-parse HEAD` in the supplied review checkout gave `d9324486e7` (beta.10), not this source. I read the pinned objects instead. `git rev-parse ea46eb68f4^` gave the full source above. `git diff --stat` from source to that probe: `.github/workflows/random-hunt.yml | 2 ++` (only `max-parallel: 5`). Linux runs only. No local builds or tests. Candidate CI, installer and release checks are separate.

**PASS under process 6d.** Zero proven new wrong passes, lost check failures or endless waits relative to beta.260. This is not a clean bill for old results. The direct-reader takeover and external Vitest preload in sections 3 and 4 give real wrong answers on the previous beta too. The early-session diagnostic gap also predates this candidate.

## Invariants

- After the first saved look, a current state must have the cold key and the disk verdict. An unresolved alias must not authorize another worktree's walk (`assembly/shared_walks`, walk format 2). A `.git` reader needs the corresponding repository inputs. A first recursive walk with links cannot certify its own expansion (`outcomes/selection.rs`).
- Failed listing withholds its files. A moved row under the write lock needs another look, not a verdict (`assembly/gap.rs`, `status_wait/one_run.rs`). A start may retry a refusal but not an uncertain Open or an observed session end (`hook/provider.rs`).
- Older stores must preserve good results and pending work without presenting unverified keys as current. A normal edit should cost the tests that depend on it.

## 1. Random hunt: timing note (032-1258)

`gh workflow run random-hunt.yml --ref probe/review-261-hunt -f seeds=16 -f steps=28` (repository selected explicitly), run **52875449637**. `gh run view 52875449637 --log`: 15 `HUNT CLEAN` with one test passed each. `clean 12` failed at step 25:

```text
HUNT FOUND OLD KEY list.test.mjs: says pass=true, the files give Some(false), directly after the step. HUNT_SEED=12
```

In the first tree, after a write of the existing build output, the hunt restarted the engine as killed, then removed `e0` from `.build/listed`. The directory went from `vx.js` and `e0` to just `vx.js`. The test requires an even count (`rust/crates/squeal-daemon/tests/hunt/world.rs:64-67,145-148`). `hunt/life.rs:120-143` saves the next non-watch look. `hunt/mod.rs:240-283` rejects an unlooked store as evidence and selects only `known_states.validity='current'`. The saved pass had a different key from a new engine on the same files with the same observations. This is a flat listing, not the known import-shadow or link case. The first run did not show how long it lasted or whether a hook delivered it.

Reported immediately under D15 with base not yet known. **Reclassified as a hunt note**, not a proven product verdict. I read the timing change (`31904aa239`) and the raw logs of **52877221238**. The first non-watch revision to finish is not proof of when that comparison began. The harness checks the stored rows directly, not the daemon's freshness fence. Continuing to turn the same engine, without another request, cleared this mismatch in all ten seed 12 trials per side: base 135–222 ms, head 126–179 ms from the first check. On restart/folder alone, seeds 1–8, 60 steps each, the same 22 late comparisons on each side, no `HUNT STAYS`, all 16 runs reached `HUNT CLEAN`. Row 032-1258 should fence `Life::look` on a comparison begun after the edit, not tolerate a wrong pass with a delay.

**52877157736**, test-only extension `c9330cc721` on the same product. Four fixed first-step orders (1–4), then those orders with catch-up on both trees (5–20), 16 steps each. All 20 raw logs show `HUNT CLEAN` and `1 passed`, a commit, new file, branch checkout and engine restart each. 320 sibling prompt/Stop/session cycles and 26 catch-up steps. This run was already underway before the timing diagnostic was supplied. It used the stricter immediate check and had no mismatch to diagnose. The hunt restarts journals and engines, not the process.

**52880845523**, extension `f74a74d5e1` with the timing check from `31904aa239`. Seeds 21–24 with the four orders, 25–40 with catch-up, 20 steps each. All 20 finished `HUNT CLEAN` and `1 passed`. Raw logs: 400 sibling session cycles, 32 catch-ups, 34 commit steps, 34 new files, 27 checkout and 27 restart steps. Seed 29 after restart, build and adding `e2` saw the same `OLD KEY list.test.mjs` directly and on two later comparisons, then `HUNT LATE 79 ms: folder` without another request. No `HUNT STAYS`. No other mismatch.

## 2. Git reads, alias and recursive list

**52877341955** checked out the exact source, installed from the frozen lockfile and built `cargo build --locked -p squeal-cli`. The following jobs reuse that executable and the source's committed runner host. The unstamped native binary prints `0.1.812`, so its version string alone is not the build identity.

The first fixture linked to a **directory**. All 21 comparisons returned no result on both sides, not the expected test verdict. The runner said `inputs changed during 3 runs in a row` even at rest. The warm file could reach six selections across two explicit waits. This is not a savable test: `squeal-engine/src/listing/NOTES.md:136-142` refuses a recursive walk that follows a directory link. The generic reason is unhelpful here. No false pass.

**52878568093** used a link to a **file** instead. A Vitest test reads `.git/HEAD` (follows the gitdir pointer in two linked peers), the loose branch file on `next`, recursively lists `walk`, and tries a missing `~/later` alias. Only the main tree changed. At each step `status --wait 16000 --json joint.test.mjs` in each tree, a fresh clone with a new store and the same branch, then the original tree again: **21/21 agree**, `MISMATCHES []`. Walk files had `squeal walks 2`. The peers stayed green. Main, in order:

| State | Verdict | File selections, warm / cold |
| --- | --- | --- |
| initial | pass | 2 / 2 |
| switch to bad | fail | 2 / 3 |
| switch to next | pass | 2 / 2 |
| empty commit | fail | 2 / 3 |
| back to trunk | pass | 1 / 2 |
| add alias target | fail | 2 / 3 |
| fix target | pass | 1 / 2 |

Counts are from `runs.test_files`. Each peer had at most two selections per step. No test needed a fourth selection for a verdict.

## 3. Listing loss, status and registration

**52878933849**, native CLI, two sessions per case. Throwing `LIST_DISABLED` from the Vitest config and starting with a missing required file both stopped listing. `status --wait 15000 x.test.mjs`, `status --wait 16000 --json` with and without a path: exit 3 in **1.08–9.18 s**, `runner-failed`, no test verdict, no full timeout. The config failure named its reason. The missing preload printed the loader location `node:internal/modules/cjs/loader:1607` instead of the missing file. No evidence of an endless wait.

**52881327423**, break the config after a real FAIL and count its imports outside the project. Four consecutive named waits saw 1/1/2/1 imports on the candidate and 1/1/1/2 on beta.260. The two imports were 1006 and 1003 ms apart respectively. These count listing attempts, not internal store reads. Both withheld the test (unknown, exit 3, 0.08–2.01 s) and returned the FAIL again on repair.

- A start after the failure heard the reason once. I stopped the daemon with SIGSTOP, started a session and killed the daemon 95 ms later while both processes were still alive. SessionStart returned in 183 ms with the reason once. A later start heard it too. Both sessions ended with zero consumers left.
- **Proven visibility gap, also on beta.260 (52881083066):** a start concurrent with the initial wait, before listing failed, heard only “still starting”. The following prompt, two PostToolBatch calls and Stop brought no listing reason. With debug enabled, Stop sometimes wrote `hook unavailable` to stderr after 1.8 s. The start header uses the failure already known (`squeal-hooks/src/header/daemon.rs:177-199`); it is not a subscription. Consider carrying the first failed-listing change to an already registered consumer once, then closing it on recovery.
- Repairing the config exposed a test failure. In both the normal and killed cases the two sessions each heard FAIL once on the next prompt, then PASS once after the test fix, no duplicates at the other boundaries. No separate listing-recovery notice. No check failure was hidden in these two cases. Beta.260 showed the same sequence, including successful start during daemon loss (198 ms).

**Pre-existing wrong pass outside the worktree.** In **52879270237**, `NODE_OPTIONS=--require <external-file.cjs>` loaded a regular file, not a link. A Vitest test required `globalThis.booted === 1`. After editing the preload to set 2, plain Vitest exited 1 with `JOINT_FAIL 2`. The candidate returned `0 pass settled` twice (110 ms each), still one file selection, and passed again after daemon restart. Beta.260 and stable had the same wrong answer. Conversely the missing-preload case above went from not listed to FAIL on creating it with 2, but kept FAIL after editing it to 1. The node:test control went from PASS to FAIL correctly on all three versions. `src/runners/vitest/observe.ts:98-105` passes the options to the process; compare `src/runners/node-test/adapter-project.ts:63-70,180-188`, which includes preloads in the environment. Check the inherited preload files as Vitest environment inputs too. Not a new regression.

## 4. Two used stores and return

**52879056441**. Released beta.260 and stable 0.1.812 (`ace84ed8f3`), separately. Each store had 200 ordinary passing Vitest files, two `.git/HEAD` readers, one stored failure and a reader of `input`. I changed `input` to fail, waited for the reader to write its entry marker and stopped the daemon. Both snapshots had the pending key. `git switch -qc broken`, start the candidate and call `status --wait 30000 --json` for each special file. Repair `input`, stop and return to the writer. Both databases ended with `pragma quick_check` = `ok`.

| From | Candidate selections | Results on candidate | Back on original |
| --- | --- | --- | --- |
| beta.260 | **2**: pending reader and reader that also called `statSync('.git')`, once each. **0/200** ordinary. Walk format 1 to 2. | Stored FAIL preserved, pending became FAIL, stat reader FAIL. Direct reader incorrectly PASS. | Two selections, pending reader and stat reader. Pending recovered, stored FAIL and stat FAIL retained, direct reader still wrong. Walk format 1. |
| stable | **209**: 200 ordinary once, each git reader three times, pending twice, stored once. Old results marked stale or pending. No prior walk file. Candidate wrote format 2. | All four FAIL. | Two selections, both git readers. Both FAIL, pending recovered, stored FAIL retained. Format 2 file still present. |

**Known 872 limit, proven wrong pass.** The direct reader throws if `fs.readFileSync('.git/HEAD','utf8').includes('broken')`. The wait after beta.260 exited **0**, `pass settled` in 120 ms. With all 204 files current the pass remained. HEAD said `ref: refs/heads/broken`; plain Vitest exited 1. Beta.260 never reported this direct read (`src/runners/observe/inputs.ts:114-119` on the base). The new `looked` condition at lines 86-92 needs an actual run. Replacing the shared walk (`squeal-daemon/src/walks.rs:28`) cannot recreate an unobserved runtime input. A safe migration without prior reader information would have to distrust ordinary passes too. Warn beta users to force a run of such tests.

**Workaround confirmed, 52880838798.** Both versions kept the old PASS on `broken`. On the candidate one `run --all --force --wait 30000` in the one-test project gave FAIL (two more selections), then switching trunk/broken/trunk/broken gave PASS/FAIL/PASS/FAIL both immediately and 700 ms later. Beta.260 stayed FAIL on all four switches after forcing. This is a known limitation (`squeal-engine/src/listing/NOTES.md:366-370`), not a new wrong pass under process 6d. Stable has the one-time adapter invalidation (`src/runners/vitest/version.ts:7-12`).

## 5. Paired edit cost

**52881183911**, both pinned commits printed in the log. Same Linux runner, base then candidate. `cargo build --locked -p squeal-cli`, 200 Vitest files each importing a separate module, 200 initial selections. Change only a comment in each of ten **existing** modules, one at a time, `status --wait 20000 --json` on that input, 650 ms pause. `bench/beta-check/load/recorder.py` and `rows.py` counted changed rows per committed transaction in the edit window, excluding unchanged bytes and secondary indexes. This measures all store writes during the daemon and wait sequence, not attribution to a writer PID.

| Across ten edits | Base | Candidate |
| --- | ---: | ---: |
| Runs, one file each (`p0` to `p9`) | 10 | 10 |
| Changed rows | 12,269 | 12,269 |
| Of which `known_states` / `test_file_keys` | 8,000 / 4,020 | 8,000 / 4,020 |
| Pages logged / generations lost | 884 / 0 | 884 / 0 |
| Named waits, seconds | 0.65–0.70 | 0.64–0.77 |

Both had 400 current passing states before and after. Identical counts down to each table and each edit (1,226 then nine times 1,227). High write volume even without adding files, but no increase. One pair is not a timing benchmark. Earlier probes **52879082942** and **52880776701** stopped during the base build: my sparse checkout omitted the embedded pytest sources and then `schema.sql`. No measurements from those.

## Cross-check and limits

Read the individual records after the combined probes: `row-872.md` (including 1252), `row-1244.md`, `row-1220-first-listing.md`, `row-1232-1238-1248.md`, `row-1255.md`. Their reruns replace the early rejections of the first recursive relaxation and the retry before Open. The old direct-reader case here fills one explicit gap in the 872 review. The earlier visibility finding is consistent with the distinction between status/registration and delivery. Keep 1255's separate pacing follow-up: a writer synchronized to each look bypasses pacing, unlike the bounded listing retries here. First recheck immediately, then pace repeated movement without a committed ask. These are separate reviews, not more measurements on the combined source.

**Not tested here:** full CI or parity, separate lint/typecheck, release packages, installers, non-Linux systems, production remote execution, or a full benchmark. No live user store or daemon, simultaneous versions writing one store, malformed synthetic runner records, forced lockstep key churn, real harness UI or all daemon death points. No local Squeal status used for this unrelated checkout. `git diff --check` from base to candidate printed nothing.

PASS e6b193722ba68d9a1725c12d48eca93bfcf4ff0f
