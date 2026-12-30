# Beta.258: whole-source review

`git rev-parse HEAD` = `d317669293c3e0690809a51297fe9cada6caa08b` (beta.258).
Control: `7686ae67138dc566fd3e146cbd816ed9da5e5acb` (beta.257).

**PASS. No new blocker under 032 D15.** Three probe runs went red: an extra mutant escaped one seed, a zero-rerun assertion failed equally on the previous beta, and a fixture mismatch prevented an extra comparison. One test-tool note below.

## Verification

My runs used isolated Linux runners, Node 26.13.0 and temporary fixtures. Run numbers identify the probes, not release builds. The probe workflows and drivers were outside the builds. For the CLI probes I checked out each pinned source, checked `git diff --exit-code HEAD` and ran `cargo build --locked -p squeal-cli`. These were two different debug binaries, not two package installs. The stable program was from `squeal--v0.1.812`, checked at `ace84ed8f3eb094a23aca0bf28fb20aa36366dfe`.

`squeal checks` listed no affected Rust coverage. `git diff --check 7686ae6713..d317669293` reported two space-only lines in `tests/hunt/faults/name.patch:11,19`. Both are unified diff context. No local builds or tests.

Read, not rerun: private material 52777231300 passed on this source. On release stamp `73af11115a`, bundles 52780008909 and parity 52780008922 passed; Rust 52780009074 was running and CI 52780008949 queued when checked. These are separate release checks, not passes claimed here.

The parallel load check 52780122827 on the stamp was **red** against stable (256 files, three worktrees, three runs). The first edit still cost 11,563 to 12,131 changed rows against 11,561 to 12,054 on beta.257 and 872 to 881 on stable. For a break, beta.258 changed 421 to 455 rows against 11,385 on beta.257. For a repair it changed 338 against 11,302. Both alerts arrived in 2.1 s on both betas in all three pairs. Lint did not settle by 160 s on either beta, unlike stable. The judge also flagged process counts, commit and import. A warning under process 6d, not evidence that every remote edit now costs less.

## Joins: 52780014393

Both builds, real daemons and Vitest, 12 test files with one source each. Remote planning and remote keys, eager start, no local fallback. An SSH stand-in ran the commands in a separate home. After each scenario settled I copied the files to an empty repository and store, let a new daemon list and run everything, and compared the live keys and outcomes. I also compared every file with `node node_modules/vitest/vitest.mjs run --reporter=json`. **All 8 comparisons matched, 12/12 files each**, counting both sides of the worktree pair. `PRAGMA integrity_check` returned `ok` for the main, code and lint stores on all six original fixtures.

- **1211 + 1207.** With p11 already failing, lock the main database's pending byte, break p0 (slow), run `status --json --wait 330 m0.mjs`, release after 500 ms, then call `PostToolBatch`. During another wait for p0 (800 ms), lock at about 730 ms, break p1 and hold for 550 ms. Both builds returned 3, `unsynced`, `none`, p0 running, at revisions 1 and 2. Neither hook returned a false pass. The first wait took about 600 ms. A read begun before the deadline can outlast it. Only beta.258 recorded the `asked` marker at revision 2; `refined` reached 2. With 15 s available, p0, p1 and p11 returned 1 and p10 returned 0. One FAIL for each new failure, one PASS after fixing p0.
- **1218 + 1211.** Add 1,600 sources and break p2 while stopped. Kill the fixture daemon with 480 file rows staged and 25 published. On restart block the code writer during replay (448 staged on beta.258, 480 on beta.257). Break p3 before releasing it. On beta.258 p2 was still a current failure while p3 was withdrawn. Both waits returned 1 and the hooks reported both failures. No staged file rows remained. All 1,625 file identities and 1,624 function states matched the fresh pass, including blobs, values, thresholds and outcomes, excluding clocks and revisions. Beta.258 kept 23 file rows at revision 0; beta.257 moved all 1,625 to revision 2.
- **1216 + 1211.** Warm one worktree, then start a linked one with a child commit breaking p4. A provider stand-in held its first publish, after the base send on beta.258, before the sole send on beta.257. Break p5 in the first worktree and cut the transfer (exit 255). Neither build had current rows in the first worktree at that sample. The interrupted peer gave 3, `runner-failed`, unlisted. On beta.258 its target had no resolvable HEAD or refs. Stop/start allocated a fresh destination and repeated both sends. Only the first worktree failed p5, with one alert. Only the peer failed p4. Completed destinations matched the intended HEAD and index and passed `git fsck`.

**Second cut, 52782898846.** First change a passing module and wait. While the peer's publish is blocked, break p5, let it settle, then break p7. This time beta.258 wrote `asked` for revisions 2 and 3. At the cut p5 was a current failure, p7 not current and the peer had no current rows. Both builds reported each new failure once. All four fresh-store and plain Vitest comparisons matched (12/12 each).

**Why the joins fit.** The daemon records `asked` with the withdrawal (`journal/batch.rs:112`). The hook cannot prove a kept machine key just by checking local files before the new listing (`hook_read/own_proof.rs:225`). A named wait needs the checked revision; a kept timeout cannot turn into a verdict (`status_wait/kept.rs`, `decision.rs`). Code rows kept across a restart are not that proof. In the two-send copy, the base pack alone publishes no target refs. These were the boundaries I checked against the individual row records.

## Random hunt: 52778293748 and 52782141624

`cargo test --locked -p squeal-daemon --features dev-harness --lib --no-run`, then `hunt::random_steps --exact --ignored --nocapture` on that test executable. Beta.257 took only the hunt and its test-only module registration from beta.258. `HUNT_MACHINE=0` and `1`, `HUNT_SEED=1..6`, `HUNT_STEPS=15`, shadow off. Each row had 6 `HUNT CLEAN`, 90 steps done, 196 cold engines and 17 deliberate overlaps before final settling. Plain Vitest checked the independent expectations at start and end.

| Source | Machine | Results compared | Narrow steps | Narrow edits |
|---|---|---:|---:|---:|
| beta.257 | false | 4,656 | 16 | 4 |
| beta.258 | false | 4,656 | 16 | 4 |
| beta.257 | true | 4,369 | 0 | 0 |
| beta.258 | true | 4,609 | 11 | 3 |

`machine.patch` on beta.258: seed 1 failed with `HUNT FOUND OLD KEY out.test.mjs` directly after the step, even though both verdicts still said pass. The first run was **red** because the extra local `readers.patch` escaped mixed seed 1. In 52782141624, `HUNT_ONLY=edit HUNT_SEED=4 HUNT_STEPS=5` ran clean with four narrow edits; the same seed with `readers.patch` failed with `HUNT FOUND OLD KEY p19.test.mjs`. All 24 unmodified hunts passed on the first attempt.

## Way back

One store per sequence, `stop --until-start` then `start` at each switch. Compare beta.258 → beta.257 → stable → beta.258 with beta.257 → beta.257 → stable → beta.257. `lookup-then-run-missing`, no explicit suite request. Keep p0 failing, check p11 still passes, break one more file per stage and finally repair all five.

**Local, 52778718832.** The strict “no new run on any switch” assertion failed. Both sequences retained 12/12 keys and started zero runs at the first beta switch. Both changed all 12 keys and ran one batch at each crossing of stable. Across the eight stages p0 stayed red (exit 1), p11 green (exit 0). The 2, 3, 4 and 5 failures, then zero, matched plain Vitest on each sequence. Registration could recap existing failures. Each newly broken file produced one FAIL on the tool hooks and the final fixes one batch of five PASS, then silence. All 24 integrity checks passed.

**Local with installation marker, 52782898846.** Removed the runner-host override and compared the stored environment descriptors. Same counts on both sequences. Only `adapterVersion` differed: `4+observe.10` on both betas, `3+observe.7` on stable. This key change predates the range (`src/runners/vitest/version.ts:7-12`, 032-590). It explains why stable keys differ, not why a second upgrade cannot reuse every earlier result. See the second-upgrade note in `row-590-raise.md`. No *new* full run relative to beta.257.

**Remote.** 52782898846 was red because I put the installation marker on only the local side of this extra fixture. Both versions refused to list and reported missing remote dependencies. Neither crossed versions in that arm. In 52784351233 I removed the unmatched marker. Both remote sequences completed with exactly the local key and batch counts, all ten plain Vitest comparisons matching and all 24 integrity checks clean. New failures reached the hook once each; all five recoveries arrived. The beta.258 `asked` row at revision 1 survived beta.257 and stable, but `refined` advanced to 6. The old row did not suppress later news. This tests an already confirmed marker, not a downgrade mid-listing.

## Test-only review

- `2a2b00fa5d`: `tests/update/live.rs:69` now runs the Pi TypeScript entry without native handoff. The test still counts two TypeScript daemons and a store process, checks the native clone, the original store inode and the one-execution sentinel through the switches. `tests/update/stopped.rs:40` uses the real installed binary made from the test build. The stopped harnesses still check no execution while held and delivery after start. This fixes which program the tests drive. It does not prove that the checkout launcher dispatches correctly, or that today's TypeScript is the stable tag. These cases still depend on the packer being available.
- `5a378329d7`: `tests/status_wait/pace.rs:196-203` accepts one more displayed value, 1499. The pending branch checks whole milliseconds remaining (`src/status_wait/mod.rs:443`), and `report.rs:115` drops the elapsed fraction. `decision.rs:25` compares full durations before printing. Exit 3, timeout, no verdict, release at 1800 ms, upper bound below 2500 ms and both passing controls remain. No late pass is excused.
- `2305267470`: `tests/hunt/machine.rs:37-70` configures the remote engine and requires it to exist. Both live and cold engines use that lane. Git includes the build outputs in this mode; imports still come from a local donor. It tests remote selection, not ignored-output transport or a separate operating system. The machine-only fault above distinguishes it from local selection.

**Proven note, not a product blocker.** `random-hunt.yml:145-152` checks the exit code for a clean run but credits **any** `HUNT FOUND` to a mutant. For example `NO NEWS` on a read error or `NO ANSWER` at the end (`tests/hunt/mod.rs:166,414`) can satisfy the machine fault without observing a stale key. Require the expected failure class per patch, a failing exit and a clean comparison for the same seed and mode. My controls required a nonzero exit and `OLD KEY`.

## Not tested

- Live SSH, a real provider, containers, recovery on the very same interrupted machine, or independent changes to the remote environment.
- Locking only the second read, pathless waits, lint contention, large used stores, other runners, macOS or the Node floor. The hunt did not enable shadow or plant the other three mutations.
- Release packages, update installation, a full suite or load measurements in this review. The load judge compares paired runs with stable, not with the previous beta.

PASS d317669293c3e0690809a51297fe9cada6caa08b
