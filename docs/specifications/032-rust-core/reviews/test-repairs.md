FAIL 63e6089a9b2a40de2a18f9be95dfddf2f5fec412

## Scope and verdicts

Independent review of the two test repairs and the ten row-558 commits, followed by the bounded re-review of the installer cleanup repair. Only a test losing its intended fault, cleanup crossing ownership, or a test disappearing from CI blocks this review.

| Candidate | Verdict | Blocking findings |
| --- | --- | --- |
| `63e6089a9b2a40de2a18f9be95dfddf2f5fec412` on `51bc9f82c0` | FAIL | B1 and B2 below |
| `76523475ab6bd26585861dd19fa571354c45fe75` on `b64b942d66` | PASS | None |
| `c0d058930eb1ea41f5f97de6bc2c68d277ab7ef3..5601031c3577c471bbcbe2b2b6a406d38ec2fc23` | PASS | None |
| `63e6089a9b2a40de2a18f9be95dfddf2f5fec412..ff5e228fdca13ea9911086b49f019db19a846fae` | PASS | B1 and B2 repaired |

## Verification

All commit inspection used `GIT_NO_REPLACE_OBJECTS=1`. Execution used an isolated disposable sandbox, with synthetic Git HEAD and index checked against each candidate's full commit and tree objects before its gates. No installer ran against the review host's HOME. No full suite, push, committed product edit or benchmark was run. CI results for these unpushed candidates were unavailable. Squeal's review worktree supplied no candidate validation: `checks` showed zero test files, and the documentation-path status timed out with the remote dormant and tests not listed. The task's isolated focused runs supplied the evidence instead; that unknown is not a pass.

- At `76523475ab6bd26585861dd19fa571354c45fe75`: `pnpm install --frozen-lockfile`, `pnpm run lint`, `pnpm run typecheck`, and `pnpm run build` exited 0; tracked tree stayed clean. Lint reported three existing warnings and two informational diagnostics outside this diff.
- At that same SHA, `pnpm exec vitest run test/ci-shard.test.ts test/runners/observe/promises.test.ts`: **2 files, 22 tests passed** on each of Node **26.13.0** and **22.19.0**.
- Direct `runCase` execution of the three `OBSERVED_PROMISES` cases and the one `NODE_TEST_PROMISES` case succeeded on both Nodes. Observed/kept inputs were respectively `gone/in.txt`, `in.txt`, and `log.txt`; the adapter completed both tests as passes with no withheld file or load error. This was focused execution of the new cases, not a claim that the full release comparison ran.
- At `5601031c3577c471bbcbe2b2b6a406d38ec2fc23`: frozen install, lint, typecheck and build exited 0, with no tracked drift. The explicit five-file run of `hold-code-wait`, `exec-permit`, `dormant-listing-host`, `dormant-listing`, and `status-at-now-daemon` passed **36/36 tests** on each Node.
- At that same SHA, `step-down.test.ts -t 'cancels its tier in flight'` passed its selected test; two other tests were filtered out. `cargo test -p squeal-cli --test cli lifecycle::leaving -- --nocapture` passed six tests. With both explicit Node pins and `--ignored --nocapture`, the `hook_process` cases `expired_after_prepare_cannot_claim_an_active_registration` and `private_waiter_trims_a_rekey_then_reselects_for_timeout_seen`, and `store_and_engine`'s `real_typescript_store_is_current_without_rerunning_either_file`, each passed once. Earlier commands naming nonexistent Cargo targets did not run tests, and an initial invocation without `--ignored` skipped the paired-Node cases; only the corrected executions count here.
- Independent temporary fault replants at the row-558 head were rejected: suppressing repeated permit status failed its minimum count; reporting at every poll failed its maximum count; moving the code-store wait into a real main-store write transaction failed the **800 ms** hold assertion. The three controls exited 1 at the intended assertions and the source was restored. These deliberately dirty controls are fault-discrimination evidence, not clean-candidate gate results.
- Two Rust fault replants also failed as intended (exit 101 each): disabling retry after the stand-in owner leaves populated the test's required-empty failures list with all five scenarios; disabling the forced expiry after prepare produced registration text instead of the required empty watchdog output. Both selected tests reported FAILED, and their source was restored.
- Original-cleanup probes used the exact helper bodies, with only TypeScript parameter annotations removed to load them independently. The final corrected probe exited 0 and reproduced both blockers. An earlier directory probe used an eight-character temporary suffix and therefore did not exercise the guard's six-character path rule; that attempt is not evidence for B2.
- At `ff5e228fdca13ea9911086b49f019db19a846fae`, an independent probe importing the exact new helper passed on both Nodes: the owned process received SIGTERM; the metadata-only and prefix-HOME processes survived; a replacement folder survived silent and `done` guard closure and normal `close()`.
- At that repaired SHA, frozen install, lint, typecheck and build exited 0 with no tracked drift. `pnpm exec vitest run test/helpers/made-home.test.ts test/cli/install-sh-loaded-writers.test.ts` passed **2 files, 16 tests** on each Node. The entire removed-worktree installer file and Rust `update::loaded` were not rerun; their remaining assertions were inspected in the source review.

## Original installer cleanup: two proven blockers

### B1 — a path mention is treated as process ownership

**Proven, blocking.** `test/cli/removed-worktree-fixture.ts:32` (`processesOf`), `:43` (`leftIn`) and `:65` (guard) at `63e6089a9b` select arbitrary substrings from the process command plus environment and signal those PIDs. A separate diagnostic or session process can refer to a fixture artifact while using a different HOME; a different HOME can also merely begin with the fixture's path.

The isolated exact-helper probe started three owned sentinels. The intended fixture child was killed, but so were two unrelated-to-fixture controls: one had a foreign HOME and only a metadata value naming the fixture; the other had a longer HOME beginning with the fixture's path. All three exited by SIGKILL. This is a reachable violation of the assigned cleanup-ownership criterion, independently of empty variables or PID reuse. The detached guard repeats the same selection.

Bounded repair: use exact per-fixture ownership entries and the same user, revalidate process identity immediately before signalling, and use that one rule in both normal and cancellation cleanup.

### B2 — normal cleanup leaves an armed deletion of a pathname

**Proven, blocking.** `test/cli/removed-worktree-fixture.ts:57` (`guarded`), `:68` (unconditional delayed `rm -rf`) and `:139` (normal teardown) at `63e6089a9b`: normal teardown removes the original HOME, then closes the pipe. Closing still starts three process scans and the delayed deletion. No success/disarm message or directory identity distinguishes the fixture from a later directory at that path.

The isolated probe followed normal teardown, recreated the same six-suffix pathname with a new-owner marker, and waited for the guard. The replacement directory was deleted. A pathname reused by another operation is therefore still subject to the old test's cleanup.

Bounded repair: disarm the guard on successful teardown and require the original directory identity before deletion; reject empty, linked and out-of-scope paths.

The remaining installer changes retain their original safety assertions. Explicitly stopping each fixture worktree through both actual builds repairs the packed-stub cleanup. Ignoring the daemon's variable `logs` directory leaves store data-file names and bytes checked. The bounded shell loops alter fixture lifetime, without accepting a writer or rollback outcome that was previously rejected. Full installer integration at this original failing SHA was not run; the ownership probes alone settle its FAIL.

## Validity cases and CI placement

**PASS `76523475ab6bd26585861dd19fa571354c45fe75`.** The cases are additive and leave existing checks intact. Handled failure checks ENOENT; the no-`then` and frozen-handle cases exercise recording fallbacks; the node:test case checks that a made directory is recorded before the caller can use the result. Child failures and graph assertions propagate to the harness's actual outcomes rather than being silently accepted.

The frozen-handle case deliberately installs an unhandled-rejection listener to accommodate the old recorder's failure. Its scope is recording compatibility; the dedicated promise and forgotten-await tests retain rejection-reporting coverage. This is a note, not a weakened replacement for those tests.

`.github/workflows/ci.yml` excludes `test/runners/observe/promises.test.ts` from recorded shards and adds it once to `UNRECORDED`. The unrecorded duration partition in `scripts/ci-shard.mjs` assigns it exactly once across each full normal or nightly matrix, and the unrecorded step remains eligible after a recorded-step failure unless the job is cancelled. The focused shard tests passed. The file remains in CI once per matrix.

The commit message and the new observe-case comment explicitly say the forgotten-await failure differs deliberately from the last release and is omitted from this compatibility comparison. They do not conceal the known same-key outcome difference; this review does not reopen that decision.

## Row 558: fault coverage by commit

| Commit | Verdict | What still rejects the original fault |
| --- | --- | --- |
| `c66873eddb1b73dcb2ad47efb0dcce976df21484` | PASS | Only teardown's hang allowance changes to the existing slow timeout. The independent 15-second step-down/cancellation bound and persisted queued-file/note/successor checks remain. |
| `79d0c0512e6fe4e8bfc438b47e94924737ca7754` | PASS | A successful real-host fixture uses a clock without the setup deadline, but still requires the complete file/environment listing, released permit and no remaining host. The hung-host deadline and abort cases keep their real deadlines. |
| `bad489aaa17c6663137a6366da440de19ed192e1` | PASS | Only `lost-lock` is accepted as an already-serving start, consistent with the CLI's exit 0. Hook entry, default-wait/setup state, real daemon origin and eventual passing results on both sides remain required; pretending there is a daemon cannot satisfy them. Other start errors remain errors. |
| `1ebe8fd830430a3814d0283f81f1134dd4cced12` | PASS | The held code store is synchronized, rather than released by an insufficient guessed delay. The main store must stay available within 800 ms while the code wait is at least 1,000 ms; omitted news and next-boundary delivery are still checked. Replanting the wait inside the main write fails. |
| `7e6bc8a793cab54b89cafec43f565ebdf108b681` | PASS | The added idle connection retains no transaction. It prevents last-connection WAL recovery caused by fixture polling. Strict snapshot reading and its plain-BUSY-only retry are unchanged, as are no premature seen/delivery, preserved turn/stamp, rekey/reselection and no new daemon assertions. Real exclusive-reader refusal/released-lock coverage remains in `squeal-store/tests/tolerance.rs`. |
| `4e41e981cc3bc2024c6aa46846ca8e42749eac64` | PASS | The stand-in explicitly unlocks only after unlinking its socket and dropping its listener. Five owner-leaving scenarios, the required retry, unknown-registration inventory, confirmed-stop failure and final free-lock assertion remain. |
| `8d1e22cbf30e0012e88344e5dad301d68f126109` | PASS | The fixture establishes Ready before the hook, and both legitimate prepare outcomes still force the real watchdog stall. It requires a join, elapsed at least two seconds, no completion evidence, rejection by `registered()`, and an active registration. Accepting `prepared` does not accept a missing completion as success. |
| `c497634271c6901a3bb2e592be16c3dc4f5612e8` | PASS | Only load-based admission of the slow fixture changes. Stored Pass/Fail plus `cutover-red`, initial counts `x/x`, no rerun at takeover, then only the edited passing file rerunning to `xx/x` remain required. |
| `111d1c8c8821ae9ab4c07f3a742ea153a1c98ae0` | PASS | The supported waiter clock removes dependence on host scheduling and adds minimum inter-report gaps. Both never-repeat and over-repeat negative controls fail. |
| `5601031c3577c471bbcbe2b2b6a406d38ec2fc23` | PASS | The 60-second timeout is a hang limit for process setup. The independent measured wait, main-store hold, expected code news, omitted news and later-delivery assertions remain. |

Nonblocking limits: the idle-connection fixture no longer incidentally exercises final-connection WAL recovery, and a main-store hold under 800 ms is now accepted instead of the former 150 ms. Those are explicit changes in fixture scope/tolerance; the intended lock-across-code-wait fault still fails. These test-only changes make no performance claim.

## Cleanup repair re-review

**PASS `ff5e228fdca13ea9911086b49f019db19a846fae`.** It replaces the selector and guard with `test/helpers/made-home.ts`. Exact HOME or random runtime entries are read from a same-user process's NUL-separated environment; start identity and ownership are read again before signalling. Unreadable identity is not permission to signal. Normal closure sends `done`, and deletion requires a real direct child of the temporary directory with matching device, inode and birth time. Both B1 and B2 are repaired in the independent probes above; there is no new blocker in this bounded delta.

Known limit supplied with the repair: normal `close()` disarms the guard before its final wait. If the run is killed during that wait, no guard remains to clean its leftovers. This does not invalidate either ownership repair and is retained as a note, as requested.

## Inputs for integration

Do not integrate `63e6089a9b` without `ff5e228fdca13ea9911086b49f019db19a846fae`. The original two blockers remain part of its pinned verdict even after repair. Keep the known forgotten-await key decision visible. No new test coverage or product repair is requested by the row-558 review.
