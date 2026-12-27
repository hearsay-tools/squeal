PASS 45a9c7a0e4f6d95819ef35c3dacaac9e74eaf89e

# Container execution, part three

Independent review of `9c9420acff5296a5327ab3f65009a4b7ca8085a2..45a9c7a0e4f6d95819ef35c3dacaac9e74eaf89e`, five commits on `cez/60735288-speed-containers-5`. The reviewer authored none of the change. Review branch: `cez/60735288-rev-containers-three`. No product edits.

**0 proven blockers. 1 plausible test note.** This is the beta correctness verdict under process 6d and spec 032 D15. It does not certify stable performance, macOS, packaging or rollback.

## Verification

`GIT_NO_REPLACE_OBJECTS=1` was set for commit inspection and both release builds. The review worktree was clean at the exact candidate before this findings file was written.

Own [release-build run 52045424276](https://github.com/hearsay-tools/squeal/actions/runs/52045424276), with separate pinned candidate and base checkouts:

```text
pnpm install --frozen-lockfile                 exit 0
pnpm run lint                                exit 0
pnpm run typecheck                           exit 0
pnpm run build                               exit 0
clean-tree check after build                  exit 0
cargo build --locked --release -j2 -p squeal-cli
  candidate                                  exit 0
  base                                       exit 0
```

The comparison used those release binaries, not the harness branch's product tree. The Docker job separately checked out the pinned candidate's Node host. Node was 26.13.0; the container used Node 26 and pytest 9.0.2. Jest was 30. Real Docker ran on GitHub Ubuntu 24.04 runners. No boat.dev machine was allocated for this review.

Squeal's `checks` lists the repository's default Vitest group, not Cargo tests. Its path status for the two changed Rust container directories returned code 3: no listed test file is under either directory. The repository snapshot had zero known failures and one unknown Vitest file out of 2,954. No Vitest or Cargo full suite was hand-run for review. Exact-candidate CI supplies the broader test evidence below.

## Required real-Docker comparisons

[Full counted run 52050195291](https://github.com/hearsay-tools/squeal/actions/runs/52050195291) used probe commit `7b4e90f8a73ce90fb2d50b4ba9dc59d92b48904c`. Its workflow and Python driver are on `cez/60735288-rev-containers-three-ci`. Every recorded answer and hazard was inspected, rather than relying on the workflow exit code. The run contains 656 direct-runner comparisons: 328 per revision, with zero mismatches.

### A: histories in two worktrees

Each revision ran 100 rounds across two linked worktrees, with both worktrees answering concurrently. The fixture used seeded random additions and removals of a second test file. Histories covered test edits, Squeal configuration, conftest, package metadata inside the image, image retagging and container interruption.

| Required evidence | Head | Base |
| --- | ---: | ---: |
| Judged history answers, excluding initial setup | 200 | 200 |
| After config, conftest, package, image or container changes | 120 | 120 |
| Those changes while a run was active | 56 | 56 |
| Inventory mismatches | 0 | 0 |
| Test-outcome or command-verdict mismatches | 0 | 0 |

Plain `python -m pytest` in the selected container was the judge. Its JUnit test names and results were compared with current, nonpending stored check rows. Its test-file inventory was compared separately with `test_file_keys`. The judge's image was compared with the configured target image; no mismatch was recorded. The source fixture changed between answers, so this exercised current-input results rather than repeatedly accepting one cached pass.

### B: interruption, isolation and cleanup

Both revisions completed every required case:

| Injection or payload | Trials per revision |
| --- | ---: |
| Kill the open execution shell during a blocked pytest | 10 |
| Request Docker restart during a blocked pytest | 10 |
| New edit cuts a blocked run | 10 |
| Test leaves a child process | 10 |
| Blocked test ignores TERM, then an edit cuts it | 10 |
| Four million characters of output | 10 |
| Image without grep or bash | 5 |

All 65 final answers per revision matched plain pytest. Every checked interrupted pytest and spawned child was gone. No trial exceeded 8.924 seconds on head or 9.199 seconds on base, including injection, recovery, checkpoint and direct judging.

All 472 hooks per revision exited successfully. Maximum wall time was **615.570 ms on head and 614.893 ms on base**. No hook reached 1.8 seconds.

Docker restart has a qualification: in all 34 restart injections per revision, including the history run, Docker returned that the container was marked for removal. Each injection started with a running container and a live pytest. Recorded Docker events prove a stop, kill or death after the injection began. Squeal's owner removes the stopped managed container before Docker can start it again. The recovery therefore exercises replacement after restart interruption, not a completed same-ID restart. Both revisions behaved alike. The focused host test separately exercises a changed container start under the same ID.

A head-side minimal-image snapshot once saw a Docker scratch directory while validation was active. Later snapshots in the same full run were empty. The [cleanup supplement 52053216000](https://github.com/hearsay-tools/squeal/actions/runs/52053216000), probe commit `de0debe2fc97befeba8e06922e645a50746652a1`, ran five additional minimal-image trials per revision and checked after both worktrees stopped: zero scratch directories, zero processes naming either isolated fixture home, and zero managed containers. All 12 supplement answers matched. This is no demonstrated scratch leak.

### JavaScript runners

The full run also completed **30 judged edits each for Jest and node:test on each revision**, across the two linked worktrees. Inventory, current results and direct-runner exit status agreed in every case. These 120 comparisons are included in the 656 total above.

Earlier pilots failed on harness setup and on treating the restart/removal race as an unsuccessful injection. They are not product failures or passing required-count runs. The final pilot, full run and cleanup supplement retain the failed-path evidence instead of retrying a wrong product answer into a pass.

## Exact-candidate CI

[Rust run 52044248345](https://github.com/hearsay-tools/squeal/actions/runs/52044248345) is at the reviewed SHA. Cargo formatting, builds and Clippy passed. ARM Linux Cargo passed. x64 Cargo was red on:

- `session_roots::raced_invocations_modify_only_their_slot_even_with_different_allowlists`: invocation error assertion, then scoped-thread panic.
- `a_dropped_run_or_runner_is_logged_once_with_its_reason`: two log lines versus one, including an extra slow-start diagnostic.

These are local session-routing/logging fixtures, not container executions. This diff changes none of their routing or logging logic. The shared `GenericProcessHost::report` extraction preserves the old arguments, logs, cancellation precedence and outcome classification. The failures are not evidence of a container regression; they remain red, not claimed passed.

Every job of [Rust parity run 52044250919](https://github.com/hearsay-tools/squeal/actions/runs/52044250919) passed, including floor-first and development-first engine, daemon and native-hook jobs. This supplies Node 22.19 and development-Node coverage on the exact candidate.

The following macOS Rust jobs were red and their failed logs were read:

| Job | Failure observed |
| --- | --- |
| `engine-rest` | `moving_folder::a_folder_that_moves_all_the_time_costs_no_run_and_no_runner`, moving-directory error and cleanup panic |
| `daemon-boundary` | `a_failure_whose_test_was_gone_unseen_is_told_once` |
| `daemon-registration` | `an_edit_states_its_catch_up_at_the_lead_withdraws_on_restart_and_retires_once`, plus nine sleep/wakeup tests under `registration::handle::rests` |
| `daemon-rest` | `a_withdrawn_key_cannot_spend_and_the_new_failure_can`; `a_first_stop_whose_every_read_moves_ends_in_time_and_opens_nothing` |
| `plain-cli` | `a_removed_or_renamed_test_file_leaves_the_checkpoint` |
| `plain-rest` | new `container::open::a_run_whose_shell_dies_has_no_outcome_and_an_idle_one_is_replaced`, unsuccessful `kill` assertion |

The first five jobs exercise noncontainer fixtures outside the changed mechanism. The last is the test note below. This review does not certify macOS. Cargo macOS itself, `engine-files`, `engine-remote`, `waits-and-kit` and `daemon-state` passed.

The four failures on the older head named in the brief were also checked against their fixture paths:

| Older-head test | Can the changed container mechanism explain it? |
| --- | --- |
| `status_and_run_say_at_their_limit_that_the_daemon_is_busy` | No container is configured; it exercises a held daemon route and request deadline. |
| `sessions_that_start_behind_a_held_route_lock_are_registered_and_told` | No container is configured; it exercises session route-lock handoff. |
| `uncovered_edit_is_probed_before_sql_and_checked_again_before_offer` | Local node:test fixture and uncovered-edit offer logic, unchanged here. |
| `a_withdrawn_key_cannot_spend_and_the_new_failure_can` | Local node:test key withdrawal and delivery fixture, unchanged here; still red in the macOS daemon-rest shard above. |

No changed behavior explains those four failures. That is a source-based scope assessment, not an empirical base reproduction or proof that the tests are sound.

## What fits

- The selected container is identified by full ID and start. A selected handle is only a speculative starting point; failed concurrent observation falls back to full preflight and relisting.
- `ask_long` overlaps the listing command and full container look. The returned graph still carries the selected producer and is checked through the existing admission boundary.
- `run_open` borrows a spare shell belonging to that verified container start. Concurrent runs get separate shells. Only an idle, connected shell is reused.
- Each payload executes below a subshell with quoted argv and a restricted slot-variable set. Payload output goes to separate scratch files, outside completion framing. Environment, cwd and signal changes in the child cannot alter the parent shell.
- Numeric regular-file exit evidence is required after completion framing. A missing exit file or dead shell becomes an unconfirmed execution, not a test pass or failure. Marked cancellation freezes event evidence before terminating the Docker client, then the owner ends the marked payload or closes the lost container.
- The asynchronous installed-package read is joined before a kept JS listing can be reused. A mismatch or unreadable observation discards that kept listing. The focused test covers packages that differ at the post-listing observation and return before reuse.
- No new runtime dependency, public CLI setting, schema, key format or runner-host protocol change appears in this range. No public-reference amendment is needed.

## Notes and limits

**Plausible, nonblocking test race:** `rust/crates/squeal-hosts/tests/container/open.rs:157` requires every `kill` to succeed. Its macOS CI failure is in that assertion, after the test has killed a parent shell and then tries to kill the payload. A payload that already exited can satisfy the lifecycle goal while failing the helper. Prefer asserting that the intended process is gone and that the run has no outcome, accepting an already-gone process. The exact race was not independently reproduced on macOS, so this is not a proven product defect.

No full-filesystem/shared-mount exhaustion, arbitrary file-descriptor mutation, every possible package ABA timing window, or cross-product of all hazards with the minimal image was tested. Those remain unverified. The required A and B runs themselves are complete. Same-ID restart is covered by the focused simulated host test, with the real-Docker limitation stated above.

The author's performance measurements are useful context but use other measurement commits and inputs. This review's paired correctness workload and hook bounds do not replace the D17 benchmark. The row's stable 1.1x target and full macOS/package/used-store/rollback qualification remain coordinator work; timing does not block this beta verdict.

## Inputs for the next change

Keep the final admission check even when a concurrent container look succeeded: the configured image can change after that look. Keep completion evidence separate from payload output. Preserve the event cutoff before client termination, and end only the marked run before reusing its container. Do not retain a listing until its post-listing install observation has joined. No product repair is requested by this review.
