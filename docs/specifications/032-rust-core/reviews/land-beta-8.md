# Landing review: Rust through beta.8

**FAIL `dcc085ec501846c070bd7dc7bc56bcb34cd25441`. One proven landing blocker: R9 B2 remains open.** An uninterrupted installed Stop missed its idle notification. The beta-release acceptance explicitly excluded main. This review grants no waiver. R9 B1 also remains open, but the established timing miss alone is outside the process 6d blocking list. R13's wrong-result blocker is closed.

This is the requested bounded coverage and merge review, not another prosecution of the previously reviewed Rust implementation. No product files changed. No builds, tests, installations, live checkouts, installed Squeal changes, pushes or main changes were made.

## Verification

Every Git inspection used `export GIT_NO_REPLACE_OBJECTS=1`. At entry:

```text
$ git rev-parse HEAD
dcc085ec501846c070bd7dc7bc56bcb34cd25441
$ git status --short
[empty]
$ git rev-parse origin/main
05bd2e938a160113ffd64c00c66b5b4e95cfeaaf
```

Read candidate process steps 6 and 6d, vision, styleguide, board, spec 032 and its amendment log, the named prior reviews and the complete four-file `src/` delta. Read coordinator-only reviews with:

```sh
git show a4b5733c11:docs/specifications/032-rust-core/reviews/beta-7-r9.md
git show 6472badd39:docs/specifications/032-rust-core/reviews/beta-7-r13.md
git show a11a16d9ff:docs/specifications/032-rust-core/reviews/beta-8-r3.md
```

R9, R13 and beta.8 R3 are absent from this candidate tree. Their records remain available at those commits. The coordinator's explicit reply `bdbe99fd-f71c-4e4b-8e5f-a637225a2237` supplies the open-finding and decision dispositions below. Do not mistake absent review files for passing reviews.

Exact-candidate CI was queried with `gh api repos/hearsay-tools/squeal/actions/runs/<id>` and `/jobs`. All five runs name the full candidate SHA. At inspection on 23 December 2026, approximately 01:55 Europe/Warsaw:

| Workflow | Actual result |
| --- | --- |
| [CI 51211986256](https://github.com/hearsay-tools/squeal/actions/runs/51211986256) | In progress; Node 22 shards and Node 24/26 jobs running. Bundle-version check skipped. No full-suite pass claimed. |
| [Rust 51211985890](https://github.com/hearsay-tools/squeal/actions/runs/51211985890) | In progress on both Ubuntu targets and macOS. |
| [Parity 51211985850](https://github.com/hearsay-tools/squeal/actions/runs/51211985850) | Six jobs in progress. |
| [Packages 51211986241](https://github.com/hearsay-tools/squeal/actions/runs/51211986241) | Four targets in progress. |
| [Private material 51211985851](https://github.com/hearsay-tools/squeal/actions/runs/51211985851) | Success. Added-lines check and board-layout check passed. |

`gh run view 51211985851 --log` confirms the private check used main as base and the private denylist was present:

```text
private: 749603 added lines in 1023 files over 05bd2e938a160113ffd64c00c66b5b4e95cfeaaf, ok
```

The brief supplies beta.8's successful packages, parity, Linux Rust and Cezar check, plus a TypeScript daemon timeout in `leaves no scan mark when the start pass fails` that passed on the preceding commit with identical TypeScript. Those are historical/supplied results, not exact-merge CI certification.

The session launcher `squeal checks` reports `Test files now: 0`; dependencies are absent and the remote is dormant. The absolute session launcher with `status --wait 60000 docs/specifications/032-rust-core/reviews/land-beta-8.md` returned exit 3 after 60.0 s at revision 1: `Selection: unknown`, `remote dormant`, `Named test files have no verdict`. Affected checks remain unknown, not passing. No local test result is inferred. The user's no-host-build/test rule supersedes the role's usual build commands. No new runtime experiment was necessary to establish the open blocker. No Boat sandbox was created. No full suite or benchmark was run or requested. Earlier benchmark failures and limitations remain in their review records; this review supplies no new performance clearance.

## 1. Merge and stable behavior

**The merge is faithful within the stated overrides.** `git show --remerge-diff dcc085ec50` contains only six version fields and the rebuilt Claude Code, OpenCode and Pi bundles. The six fields are root `package.json`, `install.sh`, Claude Code's plugin manifest and package manifest, and OpenCode/Pi package manifests. They reset beta.8 to 0.1.812. No other manual resolution appears.

`git diff --quiet 05bd2e938a dcc085ec50 -- plugins` exits 0: the entire plugin tree, including bundles and manifests, is byte-identical to main. Of the 20 paths changed between fork `5ccbbc7cc1` and main, none differs between main and the candidate. Main's documentation changes are all preserved. Comparing beta.8 to the candidate leaves those main-only documentation paths, the stated version resets and bundles. No other beta content is lost.

`install.sh:49` is 0.1.812. Its no-argument dispatch still calls the stable `install` path; the individual stable harness-install paths also remain stable. Codex provisions `squeal--v0.1.812`; Pi/OpenCode source archives and Antigravity's archive still come from that stable tag. There is no default switch to native beta.

All three beta.8-specific decisions in this installer are harmless at 0.1.812:

- `:285-286`: Codex starts with `SQUEAL_VERSION`; the equality exception for beta.8 is false, leaving 0.1.812.
- `:433-434`: Antigravity follows the same rule, leaving 0.1.812. `unpack` verifies against the selected archive version.
- `:2263-2266`: native selection uses beta.8 as the fallback when the script stamp is stable; an explicit version still wins. The native path requires opt-in flags. `--prerelease` selects beta.8. The already-existing `--native` opt-in also selects that fallback; this is not a new default-install behavior.

There are only four changed source files under `src/`:

| Source | Stable behavior assessment |
| --- | --- |
| `src/harness/build.ts` | The new optional version argument defaults to `rootVersion()` and is passed consistently to manifest writing and bundling. Existing callers retain the same version. |
| `src/harness/codex/build.ts` | Plain root releases return their root version before reading any retained-runtime manifest. The special native-prerelease handling does not affect a stable build. |
| `src/harness/antigravity/build.ts` | Only the exact beta.8 root maps to 0.1.812. A plain release builds at itself, as before. |
| `src/core/runner-host/remote/providers/bootstrap/node.ts` | Bundling at 0.1.812 drops the helper, preserving the frozen installed script. A later stable build and unbundled source enable only Yarn through Corepack, preserving an existing working pnpm rather than shadowing it. Node download/version selection, linking and the tree host's missing-package-manager installation remain unchanged. This is an intentional bootstrap fix, not byte-identical source behavior. |

Existing version tests cover plain 0.1.812/0.1.813 and other roots. The remote bootstrap test checks Yarn/Yarnpkg links and preservation of pnpm. I read these tests; I did not run them. No stable behavior blocker was established in this delta. Stable releases still come from tags; landing main does not publish this source as a stable release.

## 2. Review coverage

Ranges below exclude the left commit and include the right. Coverage is not the same as a passing verdict. In particular, beta.7 R2 through R9 and R13 did not pass. Their closed findings and carried exceptions must be read with their successors, not replaced with a blanket PASS claim.

| Product range | Review and disposition |
| --- | --- |
| `5ccbbc7cc1..121af592d0` | `beta-5-fixes-r1.md`, FAIL. |
| `121af592d0..1e069df9e2` | `beta-5-fixes-r2.md`, FAIL; R1 fixture blocker closed. |
| `1e069df9e2..5b05b619bf` | `beta-5-fixes-r3.md`, FAIL; R2 checked-open blocker closed. |
| `5b05b619bf..6f326fb865` | `beta-5-fixes-r4.md`, PASS; R3 execution-authority blocker closed. |
| `6f326fb865..ac13586755` | `beta-5-fixes-r5.md`, PASS on the delta; later stress/deadline evidence not waived. |
| `6f326fb865..6378196b52` | `beta-6.md`, PASS on the seven-file version/fixture stamp only. |
| `6378196b52..112085c2a8` | `beta-7-r2.md`, FAIL; explicitly reviews the whole repaired release, including R6 work and candidate 1, rather than only its stamp. |
| `112085c2a8..529546820a` | `beta-7-r3.md`, FAIL. |
| `529546820a..4cee595766` | `beta-7-r4.md`, FAIL. |
| `4cee595766..af03e530a8` | `beta-7-r5.md`, FAIL. |
| `af03e530a8..14073f2a77` | `beta-7-r6.md`, FAIL. |
| `14073f2a77..a9ea7ce872` | `beta-7-r7.md`, FAIL. |
| `a9ea7ce872..b20115f15d` | `beta-7-r8.md`, FAIL. |
| `b20115f15d..590d00a501` | `beta-7-r9.md`, FAIL; the final two findings are assessed below. |
| `590d00a501..bcbec8b419` | `beta-7-r13.md`, FAIL; recursive directory evidence produced an obsolete current PASS. |
| `bcbec8b419..9ef5d169c7` | `beta-8-r3.md`, PASS on the bounded repair and R3 delta, explicitly excluding `bench/beta-check`. |

Beta.6 branches at R4, before R5; it is not a consecutive `ac13586755..6378196b52` patch. R5 is nevertheless an ancestor of beta.8 and included in the later broad beta.7 comparison. A `git rev-list` union of these ranges covers all 507 commits between the fork and beta.8; no commit is outside the named ranges. Main since the fork is docs only, already checked for preservation.

**One explicitly unreviewed commit:** `efcbd17e77630944c9bbd8c50031cd3c4b3089de`, the 1,137-line disposable package-check driver under `bench/beta-check`. A focused read of all ten changed files found no proven process 6d blocker. Guest cleanup requires inventory, registry, ownership, marker, name and known-hosts proofs; failed cleanup retains the host lock. Source inspection is the evidence here, not an execution claim. Its README expressly excludes idle wake and the waiter. Its successful Cezar run cannot close B2.

The merge overrides themselves are reviewed in section 1. There is no remaining undisclosed product-commit coverage gap. This does not turn the historical FAIL verdicts into PASS or certify checks those reviews excluded.

## 3. Open findings

### B1 here: R9 B2, uninterrupted Stop misses the idle alert

**Proven, blocking for this landing; open, cause unresolved.** R9's installed package evidence and its B2 locate the boundary at `rust/crates/squeal-cli/src/hook/mod.rs:69,104`, `hook/provider.rs:98-105,237-289,323` and the daemon invocation plan. These are investigation locations, not proof of an introducing line. The final candidate has no claimed repair of this failure.

In the recorded first failure, A and B were active on distinct guests, with ten keys each and zero results. After an edit, an ordinary uninterrupted Fast Stop exited silently. Slow Stop and waiter enrollment followed, but A stayed in-turn and no idle key was observed. The test completed FAIL at 24.947 s; no idle wake arrived. The failure first reached the session on Read at 85.371 s. The repair PASS was then delivered once; B remained quiet. This was not a restart or loss of a previously saved idle debt, and it did not demonstrate a wrong test verdict. It did fail the installed idle-notification check.

Frequency is **one observed R9 miss**, not a measured failure rate. The row 514 minimal and traced controls on a fresh sandbox both woke exactly once. R9 also records 15 armed successful installed setups, including uninterrupted and interrupted controls; they do not erase the first failure. No installed idle-wake check ran on R13 or beta.8. The newer Cezar check covers tool batches, not this idle boundary.

The introducing patch is unknown. Main's TypeScript/plugin tree has not acquired this Rust mechanism merely by landing the source. There is **no known matching stable installed-case miss**, and no proof that stable has the same defect. Rows 392/395 compare restart behavior only. Earlier Rust causes of a similar symptom, rows 458/460/461, were repaired before R9 and do not close this occurrence. The next tool batch can show the failure; an idle session receives no timely notification in the failed case.

Process 6d blocks **"tests or alerts not working in normal use"**. This observation meets that list even though it occurred once and its cause is unknown. Decision 73344 on 22 December accepted the missed idle alert and strict deadline failure as disclosed beta-release limitations and explicitly said **no main**. It is not a landing acceptance. The coordinator confirms no closing commit. I do not waive B2. The human decides whether to accept it for landing; until then this candidate fails review.

Bounded next work: investigate the Fast connection and preflight gap with the original shell/native deadlines, owner, registration and command order preserved. Distinguish cancellation/watchdog/refusal from a committed End; prove the idle alert on the installed path. Do not retry a failing product case until green or treat registration as a successful Stop. Rows 510/514 own this investigation in the coordinator's records; those later sections are not present in the candidate's older task file.

### R9 B1: strict Ubuntu deadline

**Open, proven failed check; not independently a blocker under the requested 6d measure.** `rust/crates/squeal-cli/tests/status_wait/movement.rs:126` requires `< 2500`; R9 reported 2500 with a settled, current PASS and exit 0. R9 did not prove acceptance of a late proof or a wrong verdict. The coordinator identifies repair `2d4edabff7` (rows 511/512, decision 68546), which is **not an ancestor of this candidate** and is planned as a separate beta. There is no closing commit here.

The same Linux job passed on beta.8 (`51204650273`, x64/arm64) and the preceding stamped candidate (`51199721333`). These passes do not close the recorded strict-boundary miss. Related macOS cases still fail. The user can see a wait consume its full budget or answer a few milliseconds late. On the established evidence this is a timing failure, not a wrong result, missing test/alert, machine damage or rollback failure. Retain the row and failed result; no beta-only or main waiver is inferred.

### R13 B1 and beta.8 R2 B1/B2: closed

**Closed by `9136e5ead9` plus `9ef5d169c7`, independently verified in beta.8 R3.** R13 accepted recursive evidence from file ancestors and missed a new directory below an empty descendant, leaving an obsolete PASS current. The first repair walks the reachable tree and checks completeness at selection/completion/currentness. R3 additionally marks skipped `.git`/`node_modules` descendants partial and gives partial historical directories distinct key evidence, preventing absent-listing collisions.

R3 records successful during-run and between-run empty-directory probes, removal/rename controls, routed and container controls, and restart/unequal-worktree tests. Its two newly found R2 wrong-result blockers are both closed on R3. This evidence is at the beta tag; the merge preserves the product implementation. R3's carried legacy stable-observation note N1 remains a separately recorded follow-up, not a claim that every historical stable recursive result was repaired. No new exhaustive parity review was performed here.

## 4. Repository hygiene

The read-only inventory (`git diff --name-only`, `git cat-file`, and blob inspection) found 1,054 changed paths: 718 outside `bench/results`, including 406 new files. New files outside benchmark data comprise ten benchmark-source files, 81 docs, 302 Rust files and 13 test files. No changed file outside benchmark data has a binary NUL header. No release archive, native executable, dependency tree or raw agent transcript was found there.

The largest new file outside benchmark data is the intentional deterministic capacity-policy fixture `rust/crates/squeal-scheduler/tests/capacity_host/expected.json`, 115,529 bytes. The larger changed files are existing specs, status/board records and installer source. No unexpected large artifact needs removal. Benchmark raw data remains intentionally under `bench/results`.

Private-material CI checked the whole main-to-candidate added-lines range with the private denylist and passed. Additional source scans of the new files outside benchmark data found no private-key/token patterns or real absolute home paths. The one match in R1 is prose that lists root, home, git, node and bundle with slashes, not an absolute account path. Email values found were synthetic example domains. No private-data finding was established.

`git diff --check 05bd2e938a dcc085ec50` reports seven trailing blank lines in retained benchmark `run.log` files only. The same check excluding `bench/results/**` exits 0. These raw-log whitespace observations are not product or landing blockers.

## Handoff

The merge and covered code need no new fix from this review. Hold landing on the open idle-alert failure. Preserve R9's failed observation, both successful measurement controls, the absence of matching stable evidence and the beta-only scope of decision 73344 when asking the human. Pending CI must be reported as pending and cannot close an installed scenario it does not exercise. A later landing decision needs the human's explicit disposition or a reviewed repair; this reviewer supplies neither on the human's behalf.

## Round 2

**PASS `8b4f4b921b466e1450303634f5e0bcb2c0f03c1f` for the delta alone. Zero proven blockers in the three-file test repair.** This does not change the first round's whole-candidate FAIL or decide the idle-alert finding now with the human.

### Scope and evidence

Used `export GIT_NO_REPLACE_OBJECTS=1`. The clean documentation worktree starts at review commit `816280479d`, not the product candidate. Inspected candidate files with `git show 8b4f4b921b:<path>` and the complete `git diff dcc085ec50..8b4f4b921b`. The candidate has exactly the reviewed merge as its parent. The delta is three test files, 17 insertions and nine deletions; `git diff --check dcc085ec50..8b4f4b921b` exits 0. No product, build or workflow change is hidden in it. Also read the unchanged relay transport, TypeScript version producer/build definition and native-stop fixture to judge these specific assertions. No build, test, install, full suite or Boat run was performed.

Read run metadata and attempt-specific jobs with `gh api repos/hearsay-tools/squeal/actions/runs/<id>`, `/jobs` and `/attempts/<n>/jobs`; read relevant job logs with `gh api --allow-escape-sequences repos/hearsay-tools/squeal/actions/jobs/<job>/logs`. Every run below names the full Round 2 candidate SHA.

| Exact-candidate evidence | Actual result |
| --- | --- |
| [Rust 51215074928](https://github.com/hearsay-tools/squeal/actions/runs/51215074928) | Both Linux jobs passed, including all three movement cases in jobs `158190959355` and `158190959750`. Workflow overall remains **failure**: macOS has three failed timing cases, boundary last-second settlement, expensive moving first refresh and pace last-second settlement; 349 passed, three failed, three ignored in that CLI target. No all-platform pass claimed. |
| [Parity 51215074918](https://github.com/hearsay-tools/squeal/actions/runs/51215074918) | Success. |
| [Packages 51215074995](https://github.com/hearsay-tools/squeal/actions/runs/51215074995) | Success. |
| [Private material 51215075129](https://github.com/hearsay-tools/squeal/actions/runs/51215075129) | Success. |
| [CI 51215074968](https://github.com/hearsay-tools/squeal/actions/runs/51215074968), attempt 1 | Failed Node 22 shard 2, job `158190962992`: one failed native-stop case and an unhandled fixture `read ECONNRESET`; 465 other files passed, one skipped in the affected test invocation. Retain this failed attempt. |
| Same CI, attempt 2 | Success, including Node 22 shard 2 job `158200924955`, lint/typecheck/version-sensitive jobs and CI result. Native-stop file passed all 13 cases; its previously failing case took 16,280 ms. This is existing CI evidence, not a local rerun or a new full-suite request. |

### TypeScript writer identity

`test/cli/install-ts-writers.ts` launches the absolute committed `plugins/claude-code/dist/cli/squeal.mjs`. It does not launch the packed native beta being installed. That CLI's version is baked from the root manifest by `bundleOptions`; both worktree and Code-store ping producers use `squealVersion()`. The root and Claude Code manifests agree at 0.1.812 on this landing candidate and at 0.2.0-beta.8 on the beta tag. Reading the checkout's root version is therefore the right expectation on either stamp. It remains independent of the ping response being checked.

Only the wrong version source changes in `readyWriters`. The exact schema, root, worktree ID, PID/start identity, ready phase, pinned endpoint, live lock descriptor, distinct Code-store process and common startup budget checks remain. Rechecking the same incarnations after a refused install remains. `drainWriters` still checks the native `current` link against the requested beta version and checks both original writers are gone. Removing the version argument from `lateStore` and its sole caller removes no assertion: its only use was the old ping expectation. There is no wildcard, relaxed version comparison or fallback to an unrelated writer.

### Moving-cut proof

`Call::moved` is set only after the relay writes the complete changed proof to the client. A proof request that expires without a reply, or whose write loses the expired client, is recorded with `moved == false`. It is not evidence that a non-moving proof was delivered. `Call::success()` requires a complete write and a successfully parsed positive response. Selecting the last successful proof corrects that distinction.

The test still demands exit 3, `outcome: timeout`, `result: none`, `2500 <= waitedMs < 2750` and the same maximum pass count. Its shared `wait` helper still requires successful Stats/Refresh, a delayed successful Status, the first actual moved checkpoint pair and unequal pending flags. The all-moving rule still flips every proof; an unexpected non-successful proof cannot be silently accepted by that transform. No successful proof still makes the new `unwrap` fail. Taking a verdict from a moved read still fails the exit/outcome/result assertions and the shared successful-exit freshness guard. The two positive movement cases and their strict `< 2500` / `< 900` limits are untouched. This does not repair or waive the older R9 strict-deadline finding.

### Native-stop rerun disposition

**Accept attempt 2 as evidence for this bounded delta; no additional repair is required to pass it.** Attempt 1's actual message was `cannot verify daemon root for PID 4242: Stats timeout`, not the expected `timed out stopping 4242`. The fake Stats endpoint lives in the Vitest process; the installer is a separate process with its unchanged 2,000 ms identity-query deadline (`install.sh:1154`). A delayed fixture answer can miss that deadline. The log establishes this earlier timeout and the fixture-side connection reset, but does not individually timestamp the fake handler, so precise scheduling attribution remains unverified.

The installer refused at identity verification, before reaching the intended drained-but-still-live stop-budget case. This is not a recorded successful switch, wrong verdict, missed user alert or broken rollback. The first failing message assertion prevented that attempt's later file-identity and shutdown-count assertions from running; do not claim they passed. Attempt 2 reached and passed all 13 cases, including those checks and the intended approximately 15-second stop timeout. No product deadline, assertion or fixture was changed between the two attempts. This is a test-fixture service failure with a valid later check, not a repeat of an established failing product result until green. Retain the flake as a non-blocking fixture follow-up: isolate service timing and handle the socket reset without weakening the native identity or stop budgets. A future repetition is not automatically excused by this disposition.

### Whole-candidate boundary

The first review's B1 here (R9 B2, missed installed idle alert) remains for the human's explicit landing decision or a reviewed repair. This delta has neither. The beta-only acceptance still supplies no main acceptance. The older strict-deadline finding remains open outside this delta; the known macOS timing failures remain failed and disclosed. The coordinator must complete the normal process 6 landing checks and use the exact checked candidate. This PASS approves only the three-file test correction and its CI-evidence disposition.

Final documentation check: the session launcher `status --wait 60000 docs/specifications/032-rust-core/reviews/land-beta-8.md` returned exit 3 after 60.0 s at revision 3, `Selection: unknown`, `remote dormant`, with no named-test verdict. No affected-test pass is claimed. The appended review is the only changed file.

## Round 3

**PASS `6bd5330f98f12fbdb5bf4cd1b1366cfba20b195d`.** Bounded review of the merge with main's later documentation, 23 December 2026. The supplied human decision now explicitly approves landing beta.5 through beta.8 with the once-seen idle-alert finding still open; its fix follows with beta.19. That finding is accepted for this landing, not repaired or independently waived by this reviewer. No additional known finding speaks against landing within the reviewed scope.

`export GIT_NO_REPLACE_OBJECTS=1` was set before inspection. The clean review worktree began at `003f576ff3`. `git show -s --format='%H%n%P'` confirms the candidate's parents, in order, are exactly `8b4f4b921b466e1450303634f5e0bcb2c0f03c1f` and `c97c2bf8144582e427c1ec65d9c90385d557de3a`. `origin/main` resolves to the latter. `git merge-base --is-ancestor <main> <candidate>` exits 0, so that main can take this commit by fast-forward.

The parents' merge base is `05bd2e938a160113ffd64c00c66b5b4e95cfeaaf`. The complete binary-capable Git patch from that base to the new main is byte-identical to `git diff --binary 8b4f4b921b 6bd5330f98`: four docs files, 218 insertions and three deletions. The paths are `docs/board/active/003-node-test-runner.md`, `docs/board/active/011-core.md`, `docs/specifications/003-node-test-runner/reviews/wave-6.md` and `docs/specifications/011-core/reviews/wave-161-r3.md`. Each merged file's blob and mode exactly match new main. `git show --remerge-diff --format= <candidate>` is empty. The diff excluding `docs/**` is empty, and `git diff --check 8b4f4b921b 6bd5330f98` exits 0. Nothing from either side is lost or altered beyond main's own documented changes. The appended reviews concern later betas and do not add their product code to this candidate.

Round 2's PASS carries unchanged to this exact commit: all product code, tests, versions and bundles are identical to the reviewed candidate. No tests or builds were needed or run. Exact-SHA CI was checked with `gh api repos/hearsay-tools/squeal/actions/runs/<id>`: CI `51275446501`, Rust `51275446604`, parity `51275446549`, packages `51275446667` and private material `51275446515` all name the full Round 3 SHA and are **in progress**. This review does not certify their eventual result. The coordinator must read and disposition exact-commit CI before the push and follow process 6's landing turn. If main moves again, this ancestry check must be renewed. No push, main change or release was performed here.

The documentation-only affected-status wait returned exit 3 after 60.0 s at revision 5, `Selection: unknown`, `remote dormant`, with no named-test verdict. No affected-test pass is claimed. Only this review file changed.
