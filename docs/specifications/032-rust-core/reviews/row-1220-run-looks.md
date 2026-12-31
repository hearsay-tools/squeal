# 032-1220 part B: the looks after a run

Round 3 comes first. Rounds 1 and 2 follow unchanged.

## Round 3 (2026-12-31)

| Commit | Verdict | Why |
| --- | --- | --- |
| Part B: `a4ea008847`, head `b430fea2c9e3b12f6802ecdc96a74ddc449b49f5` on base `33b838b728` | **FAIL**, one proven blocker | After some runs a new mount is noticed 12 to 26 s later than on the base |
| Mounts commit alone: `805e05874311cab6780bcaa0078d742e667219ca` on its parent `ce00903059` | **PASS** | As its parent in every mount case, and the same by reading |
| Recovery repair `8ef4b11072`, put on `ce00903059` | Correct, optional | That base has the fault in the engine test. I could not show it with a real daemon |

All probes ran on GitHub Linux runners. Read counts as counts, not as a speed benchmark.

### Blocker: a mount that comes during a run is noticed late

`squeal-watch/src/native.rs:115` `told_all()` calls `tells_all()`, which uses the list of mounts kept since the last look that was due. A mount that came since then is not in it. So `look_first()` and `regrow()` (`squeal-engine/src/assembly/scan/cache.rs:145,159`) skip the look at which the base compares the mounts and makes new watches. The look that closes the listing reads the right bytes, but the watches stay on the hidden folder until the next regular look, up to 30 s later.

To repeat it, with node:test, in a mount namespace of its own:

1. `a.test.mjs` imports `src/v.mjs` and `c.mjs`. While it runs, mount a folder or a tmpfs with the same bytes over `src/`, and edit `c.mjs`.
2. Let the run end and all settle.
3. Edit `src/v.mjs` under the mount, so that the test has to fail.

Time until the failure is stored:

| Version | Run 52974033528 (6 each) | Run 52976972863 (4 each) |
| --- | ---: | ---: |
| Base `33b838b728` | 0.25 to 0.93 s | 0.24 to 0.33 s |
| `a4ea008847` | not run | 18.57 to 25.72 s |
| `824441504f` | not run | 18.55 to 25.46 s |
| `b430fea2c9` | 11.98 to 25.48 s | 17.81 to 25.80 s |
| `b430fea2c9`, asking for the mounts of now | not run | 0.29 to 0.41 s |

- **It breaks** the rule of this review: what the base sees, the candidate sees at most about half a second later.
- **How bad it is:** the news comes late. No old pass was given to anybody who asked. `status a.test.mjs` and `status --wait 20000 a.test.mjs`, 3 s after the edit, gave "not current" or the new failure in 24 of 24 tries on the three part B versions.
- **How narrow it is:** the run has to be listed again without having read something new. If it read something new, the candidate is as fast as the base (0.24 to 0.29 s, 4 of 4). A mount at rest is seen as late on the base.
- **Fix, if part B comes back:** `told_all()` also compares `/proc/self/mountinfo` with the kept list, does not replace the list, and answers false if a mount that counts moved. It is asked only after a run. I tried this only for the case above.

### The mounts commit alone

Run 52977096946, `805e058743` beside `ce00903059`. By reading: `seldom.regular` has one reader, `is_regular`, which answers false without a batch. `may_wait()` changes nothing. With a batch the value is the one of before.

48 pairs (bind mount and tmpfs, three moments each), 0 missed on either side. Each pair mounts, edits under the mount, takes the mount away and edits again.

| Case | Mount seen, base | Mount seen, commit | Test runs of `a`, base / commit |
| --- | ---: | ---: | ---: |
| At rest | 14.56 to 27.31 s | 14.48 to 27.42 s | 45 / 45 |
| At rest, watch limit | 14.72 to 27.50 s | 13.18 to 27.49 s | 48 / 48 |
| Edits each second | 0.86 to 2.07 s | 0.82 to 2.41 s | 50 / 47 |
| Edits each second, watch limit | 0.86 to 2.49 s | 0.78 to 2.48 s | 50 / 51 |
| Other bytes, during a run | 0.16 to 0.63 s | 0.20 to 0.43 s | 57 / 56 |
| Other bytes, during a run, watch limit | 0.16 to 0.47 s | 0.16 to 0.51 s | 59 / 60 |
| The blocker's case (first edit under the mount) | 0.25 to 0.29 s | 0.25 to 0.33 s | 39 / 39 |
| The same at the watch limit | 27.90 to 28.27 s | 28.07 to 28.27 s | 42 / 42 |

Single pairs differ by more than half a second in both directions, mostly while edits go on: there a change waits for the run before it. The largest is one edit under a tmpfs, 3.18 s against 0.92 s. The base's own largest time in that scene is 2.77 s, and the means over the six pairs, commit against base, are 1.29 against 1.02 s for that step and 0.89 against 1.51 s for the step before. I read that as noise, since the code gives no way for it.

On `805e058743`: `cargo test --locked -p squeal-watch` 40 passed, 0 failed. `cargo test --locked -p squeal-engine --test assembly -- --include-ignored seldom::` 10 passed, 0 failed.

### The recovery repair without part B

Does the base have the fault? **Yes in the engine.** With only the test of `8ef4b11072` on `ce00903059`, `a_look_asked_for_in_the_pause_after_a_loss_is_not_owed_for_ever` failed 3 of 3, still not settled at its limit of about 12 s. With the two lines of the repair it passed 3 of 3 in about 3 s. By reading, the next regular look frees it, so at most about 30 s; I did not measure that.

**Not shown for a user.** With a real daemon and Vitest I broke the configuration, or killed the runner's process, asked `status --wait 300 a.test.mjs` for 4 s, and repaired it. The answer was current after 0.36 to 1.53 s on the base and 0.36 to 1.40 s with the repair (6 each). Without questions in the pause it was 0.37 to 1.06 s and 0.35 to 1.07 s. By reading, each new question asks for a look of its own, which frees it.

So it is a real but small repair, worth taking when convenient, not a reason to hold a beta. I did not run the tests of a lost machine with it on this base.

### What part B passed

- **Round-2 case**, run 52965732165. Nine changes of membership (external ignore list both ways and back, `info/exclude`, `core.excludesFile`, forced index entry, `.gitignore`, a new file, none), with and without a lost event, at six moments between the end of the run and the closing look: 108 cases on each version. Final keys agree with a new engine in all. A hook wrongly got "stands" once on the base, once on the candidate and twice on the known-bad `e0a33e8bf9`, so the probe finds the old fault and the candidate does not have it. The author's two tests passed.
- **Limit that both have:** a file that becomes ignored through the external list just before the closing look. The hook gets "stands"; the final keys are right.
- **End of a run**, run 52974033528. 13 changes at six delays, node:test and Vitest, local and on a loopback machine, 336 cases on each version. Store, `status`, `status <file>` and `why` beside a fresh store. No difference that only the candidate has. Runs of the test: 907 on the base, 917 on the candidate; the difference of 10 is spread over the kinds of change, half of it at restored bytes, and the no-change cases ran equally often (48 each).
- **Limits that both have there:** node:test does not record plain file reads, so those edits leave an old answer. A change of an ignore list right after the first run can leave files queued for longer than 115 s (`gitignore` and `info`, 7 cases on the base, 6 on the candidate). They are shown as not current.
- **Random test**, run 52968017061, `HUNT_STEPS=40`. Local seeds 73111 to 73114, 7,378 results compared. Second machine, seeds 73121 to 73124, 7,215 compared. All eight `HUNT CLEAN`.

### Faults of my own probes

- The first run of the end-of-run and mount probes (in 52968017061) read the row of the file instead of the row of the test. I threw its results away and ran both again.
- The first planted fault did nothing. In the second one Vitest never learned one read: it never settled, locally and on the second machine, while the candidate settled with the right failure. That is a fault caught, but as "no answer" and not as a wrong pass. That the comparison also catches a wrong pass is shown by the node:test limit above.
- On the second machine the test failed also without a change, since ignored files do not go there. Those cases compare the values that the failure names, not pass against fail.

### Not tested

macOS, a physical second machine, the Node floor, pytest and Jest, lint calls, the full suite, `cargo fmt` and `clippy`, a benchmark, a mount on the second machine, mounts below folders outside the worktree. Mount cases used node:test only. CI for both heads showed only the private-material check.

## Rounds 1 and 2

**FAIL `e0a33e8bf99c15e83e1761cb9d112f765b475ed5`** against `33b838b7281962ac48bcb89e53108be067111ac3`. One proven blocker in step 2, no other blocking findings, one wording nit. Do not land this range as it stands.

| Commit | Verdict on its change | Scope |
| --- | --- | --- |
| `a4ea008847eb93aaabbcf7036529056153a920f3` | PASS with the recovery repair | Skip the early look, register new directory reads before the closing look. Do not ship alone: removing the look exposed the lost-machine readiness problem reported by the author. |
| `539ce30fa9606c1c15ec4243860733dac70b9cd3` | FAIL | Git membership reuse also reaches a hook comparison. |
| `e0a33e8bf99c15e83e1761cb9d112f765b475ed5` | PASS for the repair only | Transfer the request to the deferred full pass. The range still contains step 2. |

## Proven blocker: a hook confirms an old pass as current

`rust/crates/squeal-engine/src/assembly/writer.rs:463-465` selects the shortcut by engine state, not by who asked. At `State::Fence` with a covered run, `confirm.rs:286-299` drains a whole look but calls the same `observe`. `listing/git.rs:147-180` compares the common Git config and `info/exclude`, not an external excludes file's contents or `config.worktree`. No worktree event tells of either change. The comparison can return true at `confirm.rs:329-333` before `complete.rs:464-466` makes its separate check. That later check protects the save, not the answer already given. `squeal-daemon/src/registration/drive.rs:183,246` steps before finishing a refresh; `drive/refresh.rs:77-85,126-144` permits a hook comparison during settlement when `standing` is `Yes`.

Linux 52959281988, `HUNT_MACHINE=1 cargo test --locked -p squeal-daemon --features dev-harness --lib hunt::review_compare_in_fence -- --exact --ignored --nocapture`. Probe commit `27078b68f2`, `.github/compare.rs`. I added a read-only predicate to observe the fence on each build, no change to the decisions. The test logs answers, not a red assertion. This exercises the real engine and journal with loopback Vitest, not the last hop to a harness.

1. Declare `inputs: ["data/**"]`. Track `data/keep`. Leave `data/x.extra` ignored by `*.extra` in an external `core.excludesFile`. B checks the count of `fs.globSync('data/*.extra')` is even. The machine initially gets zero matches. Both tests pass.
2. Edit `pick.txt` so A reads `d1.txt` instead of `d0.txt`. At the fence for A's ended run with `Standing::Yes`, empty the external list. In a separate run, enable `extensions.worktreeConfig` at setup and instead run `git config --worktree core.excludesFile /dev/null` at the fence. Check `git ls-files --others --exclude-standard data` now says `data/x.extra`.
3. Call `confirm_inputs` and read `hook_view` in that turn. Then settle and restart. In the control, unignore by clearing `.git/info/exclude` instead.

| Comparison | Base and step 1 | Step 2 and repaired head |
| --- | --- | --- |
| External list or worktree setting | `confirmed=false pending=true`, B not current | `confirmed=true pending=false`, B current PASS `160a439e` |
| `info/exclude` | Refused, B not current | Refused, B not current |
| Settlement and restart, all cases | B current FAIL `c519d10b` | B current FAIL `c519d10b` |

**Fix:** remove step 2, as the coordinator chose. If revisiting it, opt in only at the closing listing, never from a hook confirmation. Keep both cases as regression tests: require refusal and no current B before the later failure. The former pause was for the separate lost-machine report. On the next head check the removal, regression test and a short random series.

## Verification on the repaired head

- `GIT_NO_REPLACE_OBJECTS=1 git rev-parse HEAD`: `e0a33e8bf99c15e83e1761cb9d112f765b475ed5`. `git status --short` and `git diff --check 33b838b728 HEAD`: no output. `gh run list --commit` showed Private material 52954744552 passed, no full-suite CI result.
- `squeal status --wait 60000` on `assembly/drive.rs` and `tests/assembly/recovery.rs`: exit 3, revision 4, partial list, 2,965 unknown. The remote refused different installed dependencies, `whenLost "not-run"`. No Rust coverage there.
- Linux 52955056497: `pnpm install --frozen-lockfile`, `pnpm run build`, `cargo build --locked -p squeal-cli`, clean tree. `pnpm run lint && pnpm run typecheck`: 5,680 files, 16 warnings, 2 infos, `tsrs --fast --noEmit` without diagnostics. `SQUEAL_NODE` set, `cargo test --locked -p squeal-engine --test assembly -- --ignored --test-threads=2 a_look_asked_for_in_the_pause a_lost_guest_must_prove the_machine_comes_back a_lane_that_stays_away a_connection_lost_while`: 5 passed, 0 failed.
- Same run, `hunt::random_steps` as below with `HUNT_STEPS=20`, no shadow, two linked worktrees per seed, 418301 through 418312. All twelve `HUNT CLEAN`. Six even seeds locally, 6,053 results compared. Six odd on loopback, 6,172 compared.
- Linux 52956682253: `cargo test --locked -p squeal-cli --test cli a_lost_machine_is_tried_again -- --nocapture`: 1 passed, 0 failed. Real node:test on loopback lost its machine, reported the retry and recovered on request, with one and two pools. Only the test temp root changed.

## What still needs a whole look

I added two disposable tests to the daemon's hunt fixture on Linux in 52956682253. `cargo test --locked -p squeal-daemon --features dev-harness --lib hunt::review_ -- --ignored --test-threads=2 --nocapture`, real Vitest locally and on loopback, base and repaired head. Both head pairs passed. Both base pairs had one failure, allowed to continue so the matrix could run.

- **Failed listing.** I broke `vitest.config.mjs`, waited for `problem`, set `asked` and asked for reconciliation on three turns during the pause. I restored the bytes, once alone and once with a failing edit to `src/m2.mjs`. No further explicit look. On base, both placements stopped at the first arm: after 15 s, `ready=false running=false problem=None`. On head both arms settled in 1.46/1.60 s locally and 1.55/2.16 s on loopback. Cold keys and plain Vitest agreed. In `assembly/drive.rs:118-131,189-193,242-253` the request passes from `reconciling` to `deferred`. Merging keeps paths and loss, bars the periodic shortcut and still blocks publication and standing (`status.rs:184`, `standing.rs:50,119`). `writer.rs:359` retains the full batch on a retryable error.
- **Quiet peer.** Tree A switched `src/pick.txt` to read `.build/d57.txt`. B received shared growth while quiet (`updated=true missed=true`); I changed B's `.build/d0.txt` to 5 before `look_after_rest`. Both placements on both commits woke once, cleared `missed`, reached revision 1 and agreed with cold and plain Vitest. 149 comparisons per pair. `learn.rs:347`, `later.rs:153,209,218` mark a miss; wake asks for its own reconciliation. Publication resets the peer requests (`writer.rs:314`), not the preceding look.
- **Withdrawal and debts.** `withdraw_next` is set during staging or with its own request (`confirm.rs:170,193`, `first_look.rs:99`, `folders.rs:102`, `install_wait.rs:257,266`) and consumed by `writer.rs:400`. Gate changes, invalid reports and changed folders still reconcile (`run.rs:65,205,211`). `owed.rs:179-211`, `plan.rs:436`, `second.rs:137` settle inherited or queued debt by file and key. Remote retry and `remote.owed` are drained on readiness outside settlement (`remote/mod.rs:262-289`). No dependence on an extra scan found there.
- **Waiting callers.** `registration/drive.rs:298,311,346,429` queues callers, wakes the next and updates `set_asked`. `drive/refresh.rs:13,129-154,229` handles deadlines and comparison. `gather` ends on acknowledgement of the last proven flight (`run.rs:220`), not a whole look.

## Repaired daemon matrix

Linux 52956682253, same fixture and comparisons as the original matrix below. `python3 -u "$TMPDIR/driver.py"`, unmodified base and repaired binaries, 140 fresh head controls. Each lane caught the planted wrong pass. Recorded placements all matched. 204/204 overflows per binary traced loss then reattachment after mutation, including 68/68 at the fence. The nine shared wrong passes below recurred, no new same-key wrong pass in the sampled stores.

- Added four concurrent `status --wait 7000 a.test.mjs` calls just after each edit, rename, glob and environment change at the fence. Per binary all 64 named waits exited 1 with the new sample and current failure.
- Added one such wait after 800 ms in each Git case. On both binaries, 12 of 120 interim snapshots still held the old key as current (late exclude, settings or index change without overflow). All 120 waits per binary exited 0; final keys, rows, status, file status and why agreed with fresh stores. The test did not read the file whose membership changed.

| Per binary | Base | Repaired |
| --- | ---: | ---: |
| Matches of 429 | 420 | 419 |
| Stored rows before final CLI queries | 1,042 | 1,060 |
| Test executions | 1,066 | 1,061 |
| Consecutive identical samples, including failure retries | 421 | 417 |
| Of those, passing pairs | 197 | 196 |
| Executions in 12 no-change controls, no loss | 15 | 15 |
| Executions in 12 no-change controls with overflow | 22 | 21 |
| Git status calls after first sample, including waits | 3,555 | 2,382 |

One additional head sample was **unknown**, not a pass. Loopback Vitest, deletion 420 ms after release plus overflow: three runs saw the old `read/live`, no result saved, file status exited 3 and named the retry. The probe stopped after 9 s stable without a pending phase, before the 30 s backoff ended. Base had settled to FAIL by then. In 52959281988 I extended the window to 56 s. All three new trials per binary reached current FAIL with the cold failure key and file status exit 1. The stricter whole-history comparison printed `False False`: unlike the fresh store all six retained a prior pass at another key and `why` showed that history. These trials did not recreate the original backoff.

## Historical checks before the pause (head `539ce30fa9`)

- `GIT_NO_REPLACE_OBJECTS=1 git rev-parse HEAD` gave the second SHA above. `git status --short` and `git diff --check 33b838b728 HEAD` printed nothing. Private material 52943383530 passed. No exact-head full-suite CI result seen.
- `squeal status --wait 60000` on the changed `writer.rs`, `keying/mod.rs`, `listing/git.rs` and `native.rs` exited 3. No verdict: remote installed dependencies differ, `whenLost "not-run"`. This is not Rust coverage.
- Linux 52943700007, pinned head: `pnpm install --frozen-lockfile`, `pnpm run build`, clean tracked tree. `pnpm run lint && pnpm run typecheck`: 5,680 files, 16 warnings, 2 infos, `tsrs --fast --noEmit` without diagnostics. The job failed in the hunt below.
- Linux 52943880780: `cargo build --locked -p squeal-cli` at each detached commit including base. On head `cargo test --locked -p squeal-engine --lib a_look_takes_the_known`: 1 passed, 0 failed. With `SQUEAL_NODE` set, `cargo test --locked -p squeal-engine --test assembly -- --ignored --test-threads=2 known_files:: rests::peer::`: 11 passed, 0 failed.

## Two old keys, reproduced on the base

`cargo test --locked -p squeal-daemon --features dev-harness --lib --no-run --message-format=json`, then the test binary with `hunt::random_steps --exact --ignored --nocapture`. `HUNT_STEPS=28 HUNT_SHADOW=1`, `HUNT_MACHINE=0` locally or `1` for the other machine. In 52943700007 the head printed `HUNT CLEAN` locally for 413203, 413211, 413221, 413223 and on loopback for 413202, 413204, 413212, 413214, 413222, 413224. In 52945081813 two more local head seeds without shadow, 413231 and 413233, compared 1,452 and 1,400 results, both clean.

**Proven shared observations.** Two local failures on head in 52943700007 also failed on both base and first commit in 52945081813. Both were at the first whole look the hunt counted, not a settled measurement (`squeal-daemon/tests/hunt/life.rs:124`, `mod.rs:281`).

- 413201: `list.test.mjs` said FAIL instead of PASS. An ignored `.build/listed/vx.mjs` had joined `vx.js`, then settings changed and a test was removed. Right after a normal restart, adding `e1` made the directory count even, but the prior failure still counted as current.
- 413213: `name.test.mjs` said PASS instead of FAIL. After removal of `e0`, a new `.build/listed/vx.mjs` exporting 1 took precedence over `vx.js` exporting 2. A normal restart still showed the old pass for the extensionless import. The hunt exempts some such answers before restart (032-1208).

**Present at least as early as beta.260.** Linux 52947786061 kept the beta.260 hunt fixture on all three versions. The beta.261 and beta.262 fixtures add `walk` and `walk-tree` to the weighted choices, so I used beta.260's `mod.rs`, `steps.rs` and `world.rs` to keep both step sequences identical. Only test code changed. At the first mismatch I let the same engine turn without further edits and sampled `known_states` after writes. The original assertion still failed each job. Times are milliseconds of continued engine operation from detection, not from restart. Each cell gives withdrawal of the wrong current verdict / first correct current verdict.

| Source | 413201 FAIL to PASS | 413213 PASS to FAIL |
| --- | ---: | ---: |
| beta.260 `e33e32e018` | 123 / 250 | 111 / 783 |
| beta.261 `e6b193722b` | 166 / 350 | 154 / 1085 |
| beta.262 line `ce00903059` | 114 / 243 | 107 / 808 |

All six corrected themselves before the next explicit look. That look, settlement and plain Vitest agreed. This establishes neither the first affected release before beta.260 nor a root cause. No evidence that part B introduced either discrepancy.

## Original Linux daemon comparisons (before the repair)

Smoke 52944869739, then matrix 52945349947. The latter ran `python3 -u "$TMPDIR/driver.py"` with the three unmodified binaries above, Node v26.13.0 and the same runner host. Each disposable Git project had one `a.test.mjs`, one `probeX`, startup lookup then run missing, runtime inputs on. All recorded execution directories agreed with local vs loopback placement. Loopback used the repository's fake SSH pattern with a separate home and remote planning, not a network outage.

For node:test and Vitest in both places, I changed files outside the runner while the test waited after reading them, at `WorktreeEngine::foresee` before the closing observation, or 420 ms after releasing the test. The last delay is from release, not measured process exit. Repeated all three with more rename events than the inotify queue holds while the daemon was stopped. For each binary 204/204 overflow cases traced `loss` followed by `Watch::attach`, including all 68 at the fence. A trace of `Listing::known` alone would not prove reuse.

The 17 cases were no input change, edit, create, delete, rename, a new nested glob match, a recursive directory addition, an ignored file, `.gitignore`, `info/exclude`, `core.excludesFile`, forced index addition, empty commit, link swap, 20 ms rewrite and restore, input policy and a Vitest define or node:test environment preload. Node used declared input globs and a computed import. Five extra node cases used a bare filesystem read without declaring it.

140 fresh head controls covered the before and after disks. I compared each stored `(check, key, outcome)` with both controls, and the final keys, pending markers, known states and current answers of `status`, `status a.test.mjs` and `why probeX` with the after control. CLI comparison covered exits, counts, identity, outcome, validity, sample and location where printed, not times, revision numbers or past history. I also checked snapshots during settling and after stopping. Each lane caught a planted PASS substituted for FAIL at the same key in a private SQLite copy (`wrong-pass`).

| Per binary | Base | First | Second |
| --- | ---: | ---: | ---: |
| Matched, of 413 comparisons | 350 | 350 | 350 |
| Stored result rows before CLI queries | 902 | 906 | 910 |
| Test executions | 968 | 970 | 967 |
| Consecutive identical test samples, including failure retries | 355 | 357 | 354 |
| Executions in 12 no-change controls, no loss | 15 | 15 | 15 |
| Executions in 12 no-change controls with overflow | 22 | 21 | 22 |
| `git status` calls after first test sample and before CLI queries | 3,111 | 2,559 | 2,058 |

The three repeats without loss were all loopback Vitest, once in each timing arm on every binary. These are counts, not a speed benchmark. A repeated sample need not mean unchanged keys.

**Proven shared limits.** Nine same-key wrong passes per binary: all five bare node:test reads and four local node:test additions of ignored `rows/x.tmp` to a directory read with `readdirSync`. Fresh local execution saw `a,x.tmp` rather than `a`. Node's recorder observes module resolution, not arbitrary filesystem reads (`src/runners/node-test/runtime/recorder.cjs:1-14`). Neither loopback fresh run received that ignored file. Local and remote truth are not interchangeable here.

**Unverified settlement in that run.** The other 54 comparisons on each binary concerned Git membership. 42/43/44 respectively did not settle within the probe's bound (Vitest with `.gitignore`, exclude, settings or index changes). In 12/11/10 the first sample after 850 ms quiet still had the previous key after a late exclude, settings or index change. The store moved over the CLI and shutdown interval in all 54. For example, on head after the late local Vitest setting change, plain status counted one current file, path status exited 3 with one queued and `why` said `PASS, stale`. Do not count these as fresh matches or infer lasting failures. The probe stopped after 3 s unchanged with states and no pending phase, or 12 s overall. The fixture changed membership of a declared input, not a value the assertion read.

## Scope and nit

- `assembly/scan/cache.rs:145-171`, `assembly/drive.rs:533` and `keying/mod.rs:107,197`: the closing reconciliation remains. The early registration of directories defers to the plan when an environment, walk or named glob directory has no observation. The lost-machine and discovery checks above cover the repair.
- `assembly/writer.rs:463`, `listing/subscription.rs:91`, `listing/git.rs:147-205`: the second change needs a covered run at the fence, no doubts, a matching ledger owner, index, common Git config and exclude stamps and HEAD commit. The final comparison in `assembly/complete.rs:403,464` is separate. **Proven wording nit:** `listing/NOTES.md:87` says it asks Git nothing. `squeal-wire/src/tree/mod.rs:150` still executes `rev-parse --verify HEAD`. Say it skips asking Git for membership.
- No claim for writable mappings, every outside root or external ignore list, mount changes, macOS, Node floor, a physical second host, full suite, release benchmark or release qualification. No public command or policy change reviewed here (032 D15, process 6d).
