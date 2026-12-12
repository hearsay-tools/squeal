# Wave 3c, round 3: PASS

Candidate: `cand/032w3c`, `e731bc83f77a4c97f027632d516bd7b4cd0575f7`.
Base: main `f28afe9fcf`. Repair range: `943eb21b8b..e731bc83f7`.
Verdict: **PASS**, zero remaining blockers. B3 is fixed. N2's write/fork race and false-pass gap are fixed. One new nonblocking note, N3, records the macOS marker-control failure. This is a narrow re-review of `wave-3c-r2.md`; new delta findings are notes under the reviewer skill's re-review rule.

B2 is the human's accepted exception, documented by `943eb21b8b` in `rust/crates/squeal-code/NOTES.md`. It is not re-opened. The decision line in `status.md` is due at landing, as the brief states.

## Verification

`git rev-parse HEAD` returned the candidate above; `git status --short` was empty. Local `pnpm install --frozen-lockfile` exited 0 without tracked changes. Heavy checks ran on an isolated boat.dev sandbox, cloned from a bundle containing this exact commit, with Node 26.13.0, pnpm 12.15.0 and Rust 1.100.1. Cargo ran from `rust/`, with `nice` and `-j 2` where applicable. The sandbox's `/usr/local/cargo/bin/cargo` is the equivalent of the brief's `~/.cargo/bin/cargo`.

The baseline checks below ran before throwaway probes or mutations, with unchanged candidate sources and no tracked build drift. Negative proofs used a separate checkout with the actual round-2 collector substituted. Only test diagnostics referring to its absent `terminated` field were adapted; no old collection behavior was changed. A second mutation raised the default limit. These are counterfactual evidence, not clean-candidate passes. The candidate sources stayed unchanged throughout.

| Command / evidence | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` on boat | Exit 0; lockfile unchanged |
| `pnpm run lint` | Exit 0; 5,359 files checked, three warnings, two infos; no fixes |
| `pnpm run typecheck`; `pnpm run build` | Both exit 0; no tracked build drift |
| `nice cargo fmt --check` | Exit 0 |
| `nice cargo clippy --locked -j 2 --all-targets -- -D warnings` | Exit 0 |
| `nice cargo test --locked -j 2` | Exit 0; 271 passed, zero failed, one ignored, including every golden replay |
| `nice cargo build --locked -j 2` | Exit 0 |
| `SQUEAL_BIN=$PWD/rust/target/debug/squeal timeout 600 pnpm exec vitest run test/contracts/` | Exit 0; 19 files passed, one skipped; 290 tests passed, four skipped. Includes main's new `path-bounds` contracts. Optional host-probe binary not supplied |
| `SQUEAL_BIN=$PWD/test/contracts/cli/squeal-ts.sh SQUEAL_BIN_KIND=typescript timeout 600 pnpm exec vitest run test/contracts/cli/` | Exit 0; four files, all 258 tests passed |
| Public Docker counterexamples, `SQUEAL_BIN=$PWD/rust/target/debug/squeal timeout 180 pnpm exec vitest run test/contracts/cli/zz-review-r3.test.ts` | Exit 0; both pass. EOF-UTF-8 lists `[]` on each side; SIGTERM-exit-0 at 3 s lists `["squeal-fixture"]` on each side. Both stubs record that they ran, with exactly `psArgs({})` and the supplied PATH |
| New committed git CLI case in the baseline | Pass; byte-identical no-daemon notice names `new.ts` and `src/gone.ts`, at the real 1 s git deadline |
| Round-2 collector: new Docker Rust tests, selected separately with `cargo test --locked -j 2 -p squeal-cli --test ps <name> -- --nocapture` | Expected exit 101 for each of `an_incomplete_utf8_end_of_dockers_stderr_counts_against_the_buffer` and `a_docker_that_exits_0_on_sigterm_at_the_deadline_is_listed` |
| Round-2 collector: `cargo test --locked -j 2 -p squeal-status a_git_that_exits_0_on_the_deadlines_sigterm_answers -- --nocapture` | Expected exit 101; `None` instead of `Some(["new.ts"])` |
| Round-2 collector: new `squeal-exec --test collect` EOF and SIGTERM-exit-0 tests, selected separately | Expected exit 101 for each; accepted EOF tail and discarded successful post-SIGTERM exit reproduce B3 |
| Round-2 collector: CLI parity filter `-t dead-daemon-git-sigterm-exit-0` | Expected exit 1; stdout differs at byte 0: TypeScript prints the notice, old collector starts with `Revision: 2` |
| Round-2 collector: both public Docker probes | Expected exit 1; two failed. Old collector lists the EOF-tail container and omits the SIGTERM-exit-0 container |
| Default-limit mutation, 1 MiB to 2 MiB: pinned stderr, stdout and notice limit tests | Expected exit 101 for each. The collector tests receive `Some("ok")` / `Some(1048577)`; the notice gets `Some(["a"])`. The added sleeps do not make a missing limit pass |
| Restored candidate: `cargo test --locked -j 2 -p squeal-exec --test collect`; selected notice combined-limit test; CLI rebuild | Exit 0 for each; all 12 collector tests pass, notice test passes |
| Node 22.19.0 floor: public Docker probes and committed git CLI case, explicit Vitest files and `-t 'round-2 public docker\|dead-daemon-git-sigterm-exit-0'` | Exit 0; three selected tests pass, 244 skipped |
| Independent Node 26 controls, direct `execFile` / `spawnSync`, no shell | Pass; EOF replacement boundary, exact/one-byte-over boundary, immediate and delayed SIGTERM-exit-0, inherited-pipe deadline, closed-pipe write failure, and `spawnSync` status 0 with `ENOBUFS` all agree with the collector policies below |
| `squeal checks`; path-specific `squeal status --wait 60000` | After startup waits, all four selected TypeScript files current, no known failures. Rust has no selected tests; Cargo supplies its evidence. CLI parity needs the explicit binary runs above. Worktree-wide: 1,574 of 2,855 files unknown; no full-suite claim |
| Exact-head [Rust CI 48995142694](https://github.com/hearsay-tools/squeal/actions/runs/48995142694) | Ubuntu x64 and ARM pass fmt, clippy and Cargo tests. macOS fails the new marker control; N3 below. Overall run fails |
| Exact-head [Rust parity 48995142710](https://github.com/hearsay-tools/squeal/actions/runs/48995142710), [Private material 48995142687](https://github.com/hearsay-tools/squeal/actions/runs/48995142687) | Both pass |
| Exact-head [TypeScript CI 48995142762](https://github.com/hearsay-tools/squeal/actions/runs/48995142762) | Pass on attempt 1; all six Node 22 shards and Node 24/26 jobs pass. No failing TypeScript test or rerun on this candidate |

No local full TypeScript suite was run or requested. The exact-head TypeScript full-suite result is green; the Rust run is red for N3. Earlier reviews' missing benchmark comparison remains unverified, not a blocker; this repair changes neither store implementation, daemon, scheduler, hooks nor delivery. Local `pnpm run check:private` exits 0, with its empty-denylist warning; the candidate's Private material CI passes separately.

Round 2's unrelated `test/scheduler/dormant-listing.test.ts:150` failure is not reproduced by this candidate's CI: [Node 22 shard 6, job 150698439616](https://github.com/hearsay-tools/squeal/actions/runs/48995142762/job/150698439616) passes all 12 tests in that file. This is fresh evidence at the rebased commit, not a same-input rerun of round 2's failed commit.

Auxiliary setup/probe failures were resolved before relying on their results: rustup's install command needed the sandbox's `CARGO_HOME`; the Node inherited-pipe probe needed to unref its grandchild, and its intentional exit-0 overflow child needed an EPIPE handler. Reusing Cargo's target directory across mutation checkouts also reused a mutated artifact on an attempted restoration; `cargo clean -p squeal-exec` followed by the restored checks above removed it. None is claimed as a clean-candidate failure or pass. All throwaway tests were removed; the final candidate tree on boat is clean.

## Previously blocking findings

### B3: fixed

The three round-2 counterexamples now pass through the production runners and fail with the old collector, as recorded above. The Docker fixtures use executable Node stubs, direct argv and the same environment for both binaries; no shell invocation substitutes for either production command.

`DecodedLen::finish` in `rust/crates/squeal-exec/src/utf8.rs:53` flushes an incomplete sequence to one U+FFFD. The collector calls it at each stream's real EOF, then checks the decoded limit. Node 26 controls with 1,048,573 / 1,048,574 / 1,048,575 ASCII bytes plus `E2 82` respectively accept / reject / reject. The committed collector test covers the same boundary and stdout too. Deadline destruction does not flush a decoder that received no EOF, matching Node's destroyed stream.

The shared collector now owns pipe closure, termination and reaping on one thread. Its policies match Node 26's `lib/child_process.js` `execFile` handlers and `src/spawn_sync.cc` `SyncProcessRunner::Kill`, checked against that exact version's source:

| Rule | Candidate and Node 26 |
| --- | --- |
| `execFile` limit | 1 MiB per stream, counted as decoded UTF-8 bytes, including EOF's replacement; any overflow is an error |
| `spawnSync` limit | 1 MiB combined raw stdout and stderr bytes; `ENOBUFS` does not erase the real exit status |
| Signal/close order | `execFile` closes pipes, then signals; `spawnSync` and `execFileSync` signal, then close |
| Running child at deadline | Send SIGTERM; close pipes in the caller's order; wait without bound for its actual exit |
| Child already exited, inherited pipe still open | Retain its status; close inherited pipes at the deadline; no wait for the grandchild's EOF |
| `execFile` predicate | Exit 0 and no overflow; a successful SIGTERM handler can answer despite the deadline |
| Git's `spawnSync` predicate | `status === 0`, including after `ETIMEDOUT` or `ENOBUFS`; ignores the error field |
| `execFileSync` predicate | Timeout or overflow throws, even with exit 0 |

The direct Node control with a 200 ms deadline and a handler delayed 400 ms takes about 605 ms and accepts `good` for `execFile`; `spawnSync` keeps status 0 plus `ETIMEDOUT`. The candidate's delayed-exit test passes too. A grandchild keeping a pipe open ends the Node calls at about 200 ms; the corresponding candidate test passes for all three policies. A handler that writes to the closed stdout fails on both sides. A child that deliberately ignores EPIPE and exits 0 on SIGTERM retains `spawnSync` status 0 with `ENOBUFS`, while `execFile` still rejects the overflow.

No production caller introduces a shell. Docker and the on-PATH Node version probe retain `execFile`, 3 s and the default limits. `run_command` retains `execFileSync`, 2 s, 16 MiB stdout and ignored stderr. Git retains exactly `status --porcelain=v1 -z --untracked-files=all --ignore-submodules=all`, worktree-root cwd, inherited environment with all five repository variables removed, and `GIT_OPTIONAL_LOCKS=0`. The notice refactor only exposes collection diagnostics; its answer still reads the shared policy's status predicate before UTF-8 decoding and porcelain parsing.

A child ignoring SIGTERM can hang both implementations. The brief explicitly accepts exact parity here, and `squeal-exec/NOTES.md` records the later fix in both. This is not a blocker or a new exception invented by the review.

## Previous notes and regression coverage

**N2: fixed.** Read the complete exact-head [Ubuntu ARM job 150698438930](https://github.com/hearsay-tools/squeal/actions/runs/48995142694/job/150698438930): checkout is `e731bc83f77a4c97f027632d516bd7b4cd0575f7`; the git argv test, all notice tests, all seven CLI ps tests and the collector tests pass. Ubuntu x64 passes too.

The locks cover the diagnosed race. Each stub write holds a write guard until its write descriptor is closed. Every process started by these test executables takes the read guard across spawn, so no child fork can inherit another thread's open writer. The ps guard can end when spawn returns after exec: that child cannot inherit a later writer. Notice tests conservatively hold the guard for collection too. All relevant starts in these two executables use the guarded path. This adds synchronization without changing production execution.

The argv, cwd, optional-lock and removed-variable expectations remain exact. Replacing `unwrap` with equality against `Some(...)` strengthens the failure diagnostics without accepting `None`. Every executable Docker fixture now requires its marker before checking containers; failure to execute no longer passes tests expecting `[]`. The negative control also checks that a nonexecutable stub produces no marker, though its PATH setup breaks on macOS, N3.

**Pinned over-limit tests: sound.** `STILL_RUNNING` keeps the collector's over-limit children alive after writing; the notice's two over-limit children likewise sleep, while its exact-limit child exits normally. This removes the legitimate status-0 race without altering the measured byte counts. The notice still checks both exact combined limit and over-limit results, with an under-2-second assertion against a 5-second timeout; a timeout alone cannot satisfy it. Raising the default limit makes all three selected tests fail, and restoring it makes them pass.

**B1, B4, B5 and N1 remain fixed.** Their production code is unchanged by this repair. All candidate golden replays pass, including the portable home-cache fixture and eager malformed-value rejection; the latter also passes in ARM CI. All owed/exclusion JSON and text cases pass in the explicit CLI runs. The shared `squeal_text::posix` helpers remain the path owner. B1's macOS proof from round 2 remains applicable to its unchanged fixture/replay; round 3's macOS run stops at N3 before reaching the golden replays, so it supplies no new macOS golden result. These settled areas were not re-prosecuted.

## Nonblocking notes

### N3 [proven]: the new marker negative control hides macOS's host commands

`rust/crates/squeal-cli/tests/ps.rs:262` calls `ps_with_stub(..., alone=true)`. Lines 218 to 226 then set PATH to only the fixture directory. This prevents falling through to a real Docker, but also makes `env` unavailable. `DarwinSource::table` (`rust/crates/squeal-ps/src/darwin.rs:84`) runs `env -u LC_ALL LC_TIME=C ps ...`; its failed spawn becomes a table error and `ps --json` returns no snapshot (exit 3). The helper requires exit 0 or 1 at `ps.rs:230`, before testing the marker.

Exact-head [macOS job 150698438917](https://github.com/hearsay-tools/squeal/actions/runs/48995142694/job/150698438917) proves the new control fails there: five other ps tests pass, including both new Docker B3 regressions; `the_marker_tells_a_docker_that_never_ran` fails at that assertion. This is a test-fixture regression introduced by `e731bc83f7`, not renewed evidence against the home-cache fix or the repaired collector. Under the narrow re-review rule it is a note, not a new blocker. Rust CI is still red and this review does not override it.

**Fix, one test worker:** preserve the isolated Docker search while supplying the host commands macOS needs, for example a controlled directory with the necessary system-command symlinks. Keep `names == []`, `ran == false` for the nonexecutable control, and `ran == true` for every executable case. Retain the successful-snapshot assertion; do not make a failed host snapshot count as an empty Docker list. Require the exact-head macOS job to pass after repair.

No separate nits.

## What fits and inputs for the next turn

Keep the single collector, its explicit Node policies, UTF-8 EOF accounting and caller-specific termination order. Keep the write/spawn locks and marker assertions. The public counterexamples and their old-collector failures close B3; ARM CI and source inspection close N2.

Repair N3's fixture before claiming green Rust CI. Carry the accepted B2 decision into `status.md` at landing. Preserve the documented later fix for SIGTERM-ignoring children in both languages. Existing future-wave gaps and prior accepted exceptions remain as recorded; this review adds no product-scope expansion.

## Round 3 addendum: N3

Candidate: `cand/032w3c`, `2f64e8a9423d50dad07e25fbd3d4ab018c4b1c7f`.
Verdict: **PASS holds on this SHA. N3 is fixed**, with no new findings. This follow-up covers only `2f64e8a942`, the test/NOTES repair after the original review was added as `9cc2c239bb`; earlier findings and the accepted B2 exception are not re-opened.

`git fetch origin && git checkout --detach origin/cand/032w3c` selected that exact commit on a clean tree. The addendum is written on a new review branch from that detached head. Read the complete repair diff and the exact-head CI logs below.

The negative control still proves that its nonexecutable stub neither runs nor falls through to another Docker. `source_dirs()` adds only the directories holding macOS's `env`, `ps`, `vm_stat` and `sysctl`; Linux adds none. Before starting `squeal`, it asserts with `symlink_metadata` that no added directory contains a `docker` entry, including a symlink. The first directory contains only this fixture's `docker`, written with mode `0o644`. Thus the expanded PATH restores the process source's commands without supplying another Docker candidate.

The assertions remain intact: the control requires `names == []` and `ran == false`; every executable Docker case still requires `ran == true`. The shared helper continues to require exit 0 or 1, valid JSON and a containers array. An unavailable process snapshot cannot satisfy the control. The only other assertion change adds the exit code and stderr to failure diagnostics. The write/spawn lock is unchanged. No production source changed.

| Exact-head CI | Result |
| --- | --- |
| [Rust 48997068878](https://github.com/hearsay-tools/squeal/actions/runs/48997068878) | Pass, attempt 1; each platform passes `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo test --locked` |
| [Ubuntu x64 job 150704696384](https://github.com/hearsay-tools/squeal/actions/runs/48997068878/job/150704696384) | 271 tests passed, zero failed, one ignored; `the_marker_tells_a_docker_that_never_ran` passes |
| [Ubuntu ARM job 150704696682](https://github.com/hearsay-tools/squeal/actions/runs/48997068878/job/150704696682) | 271 passed, zero failed, one ignored; the control and git argv test pass |
| [macOS job 150704696698](https://github.com/hearsay-tools/squeal/actions/runs/48997068878/job/150704696698) | 269 passed, zero failed, one ignored; all six ps integration tests pass, including the formerly failing control; golden replays complete successfully |
| [Rust parity 48997068819](https://github.com/hearsay-tools/squeal/actions/runs/48997068819) | Pass, attempt 1; four CLI files, 258 tests passed; host probes: one file, four tests passed |
| [Private material 48997068840](https://github.com/hearsay-tools/squeal/actions/runs/48997068840) | Pass, attempt 1 |

Every run above reports head `2f64e8a9423d50dad07e25fbd3d4ab018c4b1c7f`. No check is pending. The N3 CI regression recorded in the original review is resolved. `squeal status --wait 60000 rust/crates/squeal-cli/tests/ps.rs` reports no test closure for that Rust file; the exact-head Cargo CI supplies its validation. No broader local checks were repeated for this test-only follow-up.

**TypeScript evidence:** no TypeScript CI run exists at this SHA. `ci.yml` intentionally excludes Rust-only pushes; the delta since `e731bc83f7` is this Rust test, NOTES and the review document. Per the coordinator's explicit follow-up, no workflow dispatch was requested. The applicable prior [TypeScript CI 48995142762](https://github.com/hearsay-tools/squeal/actions/runs/48995142762) passes on `e731bc83f7`, attempt 1, including all six Node 22 shards and Node 24/26 jobs. This is prior-commit evidence, not an exact-head TypeScript pass. There is no new TypeScript failure or rerun to report; main's push CI will run the full TypeScript suite at landing. No local full suite was run.
