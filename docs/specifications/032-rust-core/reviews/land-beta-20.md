# Landing review: beta.19 and beta.20

**PASS `9db9c1ef01df909f03ebdcb10ad2ed2042843fb5`. Zero new proven blockers.** Merge and coverage checks pass. Row 032-510 is review-closed for this combined landing. Beta.20's failed Linux startup tests are explicitly dispositioned as an older defect, row 032-542, with source checks and coordinator-supplied measurements below. This is not a silent waiver or an exact-candidate CI pass. The landing candidate's Linux CI still needs its own disposition before any push.

## Verification

23 December 2026. All Git inspection used `export GIT_NO_REPLACE_OBJECTS=1`. Review branch: `cez/ca57c294-l20`. The tree was clean at entry. Commands and actual results:

```text
$ git rev-list --parents -n 1 HEAD
9db9c1ef01df909f03ebdcb10ad2ed2042843fb5 69e9d8128bec0d72084a6bbdc0b5903dd1f8f18b 844e6ef79df9f19ce8bfad1ac65bb4e92081b37b
$ git rev-parse origin/main
69e9d8128bec0d72084a6bbdc0b5903dd1f8f18b
$ git merge-base 69e9d8128b 844e6ef79d
a8a73318ccc417cc7ff82c0506b65e03ab5ec7b2
$ git merge-base --is-ancestor 69e9d8128b 9db9c1ef01
[exit 0]
$ git diff --check 69e9d8128b 9db9c1ef01
[empty; exit 0]
$ git diff --quiet 69e9d8128b 9db9c1ef01 -- plugins docs
[exit 0]
$ git diff --name-status 844e6ef79d 9db9c1ef01 -- src rust
[empty]
```

Scope: the merge, all six commits after beta.18, their prior reviews, row 032-510's disposition, and current beta pins. Read `beta-19.md`, `beta-19-r2.md`, `beta-20.md` including Round 2, the task/publication records and the relevant board row. This is coverage and merge review, not another full review of the implementation. No tests, builds, benchmark, install, full suite or Boat sandbox were run. No product file, installed Squeal, live checkout or main was changed. The user's bounded scope replaces the generic reviewer build commands. Squeal's session registration reports tests not listed on a dormant remote; no affected-test pass is claimed.

Before committing, `pnpm --config.verify-deps-before-run=false run check:private origin/main` returned exit 0: `private: 1537 added lines in 48 files over origin/main, ok`. It warned that the private denylist was empty and that rule was skipped locally. This precommit invocation checks HEAD, not uncommitted report text. No absolute home path is included in this report. CI owns the private-denylist evidence.

## Merge: PASS

The parents are exactly main and the published beta.20 specified in the brief. Main can fast-forward to this candidate. `git show --remerge-diff --format= --name-only 9db9c1ef01` contains only version fields and generated bundles, matching the prior landing pattern. No unexpected resolution appears.

Excluding docs, beta.20 to candidate changes 29 paths: six version fields and the rebuilt Claude Code, OpenCode and Pi bundles. The fields are `install.sh`, root `package.json`, Claude Code's plugin and package manifests, and OpenCode/Pi package manifests. Each changes beta.20 to 0.1.812. There is no Rust or TypeScript source difference from beta.20. The existing frozen-version gate omits `enableOnlyYarn` from the 0.1.812 bundles, as in the previous landings. The entire plugin tree equals main, including every manifest and bundle. The entire docs tree equals main.

Main changed 120 paths since the common beta.18 base. Comparing each path's blob and mode, 119 match main exactly. Only `install.sh` differs: current-beta comments, its two exact-beta exceptions and the opt-in native fallback advance from beta.18 to beta.20. Its stable stamp remains 0.1.812. Beta.19–20 contain no docs changes. Together with the complete beta-to-candidate diff, these comparisons establish that neither side loses content beyond the stated version and bundle overrides.

Current-beta pins consistently say beta.20 in the installer, Rust updater's `BETA`, and Antigravity builder's `NATIVE_BETA`. Both installer exceptions remain false at 0.1.812. Default install remains stable. `--prerelease` and the existing explicit native fallback select beta.20; an explicitly requested version still wins. The sole TypeScript source change relative to main is Antigravity's exact-beta constant/comments; plain stable builds retain their behavior.

## Coverage: PASS

Every commit in `git log --reverse --oneline a8a73318cc..844e6ef79d` is named below. No uncovered product, test or stamp commit remains. A later composite PASS supersedes the earlier FAIL; the earlier failed versions are not independently approved for landing.

| Shipped commit | Prior coverage and closing disposition |
| --- | --- |
| `f8c12f503f` | Identical patch to 510 fix `828121d56c`. `beta-19.md` initially PASS; retained by `beta-19-r2.md` and the whole-row PASS in `beta-20.md`, Round 2. |
| `7a8664273e` | Identical patch to repair `efd16cfa40`. Reviewed in `beta-19-r2.md`, FAIL on waiter handover; that blocker is closed by the two beta.20 repairs and whole-row Round 2 PASS. |
| `28c9668b30` | Beta.19 stamp, all 43 paths explicitly reviewed in `beta-19-r2.md`; retained by the final whole-row PASS. |
| `2d216a00df` | Identical patch to `810526e619`. Reviewed in `beta-20.md`, Round 1, FAIL on delayed refusal acknowledgement; closed by Round 2. |
| `b79ae49f2f` | Identical patch to `1360286a36`. `beta-20.md`, Round 2, explicitly reviews both worker and shipping patches and gives PASS on exact shipped tag `844e6ef79d`. |
| `844e6ef79d` | Beta.20 stamp, all 43 paths explicitly retained as version substitutions, fixture vectors and generated versions by Round 2 PASS. |

Complete-patch comparisons used `git show --format= <commit> | git patch-id --stable`. Each pair returned the same ID:

```text
f8c12f503f = 828121d56c  d5ec6accc8d9533f6e8a1dd4834ed9a90530474b
7a8664273e = efd16cfa40  bca39ffa6f43a0974867653ceb46378484fdb8c3
2d216a00df = 810526e619  d41e247d541adc0f5a70f1eefafaa2bd3c8f680e
b79ae49f2f = 1360286a36  9fad93c289eefed7b2c2919a43e61119a0a17172
```

Both stamps also normalize to version substitutions except Antigravity test comments and neighboring-beta controls. Read those exceptions: the positive current-beta case and nonmatching neighbors advance together; stable expectations remain 0.1.812. No assertion is removed or weakened. This agrees with the prior stamp reviews.

## Row 510 and remaining findings

**Row 510 is review-closed for this combined landing.** `beta-20.md`, Round 2, says: “Row 510 as a whole, beta.19 plus beta.20, may land.” The board records the same PASS and awaits landing. This closes the earlier condition requiring a passed review before the idle-alert repair could reach main; it does not retroactively change beta.19's FAIL.

The evidence chain is explicit. The initial repair recovers a lost Fast End from the Stop waiter; the first review's eight focused cases included six that failed over beta.18 production. The beta.19 repair fences admission/commit and output against resumed activity. Beta.20 then retains a silently suppressed waiter through same-turn activity and reenters after an unprinted Wake refusal. Round 1's delayed-refusal blocker is closed by a 100 ms refusal call before output, preserving the original deadline, exact report identity and owed news. The candidate contains those reviewed source bytes unchanged.

Round 2 records five keeper tests and 31 daemon invocation tests passing, plus a removed forced-overlap probe: the old waiter leaves without its refusal reply, the contender owns the lock, and the next failure wakes it once. These are historical review results, not tests rerun here. Real output retains its existing vote path and cannot enter this retry.

No remaining finding in these reviews is a product condition for main. Inherited slow Ping/Stats/Admit/Poll handover risks are explicitly notes. Clock/start uncertainty, invisible continuation, recorder lifetime, filesystem and hook-latency limits remain disclosed; the reviews do not require them repaired before landing. The source compatibility/rollback audit remains valid because this merge changes no implementation. Review closure is ready to become closure on main when the landing gates below are satisfied.

## CI failure and explicit disposition

All five landing runs name the full candidate SHA. At the final inspection with `gh api repos/hearsay-tools/squeal/actions/runs/<id>`, CI `51286848980`, parity `51286848965` and Rust `51286848979` were in progress; packages `51286848935` and private material `51286848970` had succeeded. Both Ubuntu jobs of the landing Rust run were still in progress. No exact-candidate full-suite or Linux Rust pass is claimed.

The supplied brief says beta.20's isolated Cezar check passed and that a failed prerequisite stops this landing. On querying beta.20's own runs, packages `51284221458` and private material `51284221385` had succeeded. CI `51284221423` and parity `51284221621` were still running. **Rust `51284221505` had failed on both Ubuntu targets.** This gate failure was reported immediately to the coordinator.

Read completed job logs through `gh api repos/hearsay-tools/squeal/actions/jobs/<job>/logs`:

- Ubuntu arm64 job `158419075466`: `hooks_of_the_same_turn_beside_the_restart_do_not_end_the_waiter` failed at `tests/daemon/restart/handover.rs:87`, during `squeal start`, with `Connection reset by peer`. CLI total: 446 passed, one failed, three ignored.
- Ubuntu x64 job `158419076008`: `the_daemon_restarts_between_the_cut_off_stop_and_the_failure` failed at the same start assertion, with `unsafe clone layout` naming the socket. CLI total: 446 passed, one failed, three ignored.

The coordinator supplied measurement and disposition in reply `2f64430c-d46b-4624-bc5b-9113d2135476`. No parallel runtime investigation was done here. The requested independent diff and source checks establish:

- `git diff --exit-code bcbec8b419 844e6ef79d -- rust/crates/squeal-daemon/src/scratch rust/crates/squeal-daemon/src/launch rust/crates/squeal-cli/src/lifecycle rust/crates/squeal-wire/src/client/launch.rs` returned exit 0. `bcbec8b419` is the published beta.7 tag. A separate comparison of the daemon socket and wire-client directories also returned exit 0. The startup, socket and lifecycle paths are byte-identical across beta.7–20 and are already on main.
- `squeal-daemon/src/launch/mod.rs:108`'s `observe` treats only `NotFound` and `ConnectionRefused` as absence. `ConnectionReset` is returned as an error. `ensure_inner` propagates it rather than continuing startup. `socket/client.rs:11` validates the path, connects and reads the greeting before a service request. This path does not call the changed unprinted-Wake refusal.
- `squeal-daemon/src/scratch/socket.rs:18` requires an observed socket's link count to equal one. A socket observed during unlink with zero links fails that check; `scratch/mod.rs:258` turns the failure into `unsafe clone layout`. This verifies the error handling, not the exact metadata sampled by the failed CI job, which was not captured in its log.
- Both failures occur in the helper's `squeal start` assertion, before continuation of their restart scenario. The late-end case has paused its waiter before kill/stop and does not resume it until after this assertion. The beta.20 diff changes waiter-hook/mark/refusal behavior, not these launch or leaving-owner paths. No source evidence links the two startup failures to the new repair.

**Coordinator-supplied public-package measurements:** overlapping start and stop failed on beta.19 in 3/5 trials; on beta.20, in two groups of 2/5 and a further 13/60. Reported messages were `No such file` and `refused request: Unavailable`. The next start always worked. Starting after stop returned failed in 0/60 on each version. The exact two CI messages were not reproduced by those loops. Their age is supported by unchanged source and the error paths above, not a claimed baseline reproduction of those exact messages. This review did not execute those measurements or inspect new raw logs.

The coordinator explicitly classifies this as the older startup defect already on main, assigns 032-542 for its own beta, and makes it no condition of this landing. That disposition, the unchanged error paths and the older-version measurement support the review PASS without pretending the checks succeeded or calling the failure test-only. It does not erase the Linux failures or approve an eventual repair to 542.

**The exact landing still has a separate CI gate:** Rust run `51286848979` decides its Linux result. If either Ubuntu job fails, the coordinator must disposition that result afresh before any push. The other exact-candidate checks and process 6 landing turn remain coordinator-owned. If main moves, renew the merge check. Row 510 closes on main when this reviewed repair lands; 542 remains separate.
