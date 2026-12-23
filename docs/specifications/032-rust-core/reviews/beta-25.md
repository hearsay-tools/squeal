PASS a2dd53086e289dcda3c669acbec3c33131a4d059

## Blockers

None. Reviewed only
`9d303d6df54b0899d75b1fbf82169469d71f0d81..a2dd53086e289dcda3c669acbec3c33131a4d059`:
032-553 (`a53c9f9653`) and its version stamp (`a2dd53086e`). The fetched
candidate and clean checkout matched the requested full SHA with
`GIT_NO_REPLACE_OBJECTS=1`. No lost reached test, stale current result,
unbounded successful deferral or lost failure transition was established.

## Verification

All checks used this review worktree and disposable fixture roots. No live
checkout, installed Squeal, daemon or guest was used or changed. Every Cargo
command used `nice -n 19`, `--locked`, `-j 4` and `--test-threads=4`.
No full suite, stress run or benchmark ran locally.

`pnpm install --frozen-lockfile` reused 325 packages, exit 0. `pnpm run lint`
passed: 5,555 files, 3 warnings, 2 informational diagnostics, no fixes.
`pnpm run typecheck` and `pnpm run build` passed. `git diff --exit-code`
confirmed no tracked build drift.

For `cargo test -p squeal-engine --test assembly`, all these focused filters
passed with `--include-ignored`; no selected test remained ignored:

| Filter | Result |
| --- | --- |
| `remote::routing::edit_cut::` | 3 passed |
| `remote::routing::discovery::` | 6 passed |
| `remote::routing::proof::` | 2 passed |
| `remote::routing::regrow::` | 8 passed |
| `discovery::edit::` | 5 passed |
| `discovery::second_edit::` | 3 passed |

Those are **27 focused Rust tests on the clean candidate**, with Node 26.13.0
as `SQUEAL_NODE` and Node 22.19.0 as `SQUEAL_PEER_NODE`. After removing every
probe, the three new edit-cut tests passed again on Node 26.13.0, then all
three passed with Node 22.19.0 as `SQUEAL_NODE`.

With Node 22.19.0 on PATH, this explicit Vitest invocation passed **46 tests
in four files**:

```sh
pnpm exec vitest run test/version-sensitive.test.ts test/keys/key-format.test.ts test/harness/antigravity/plugin-version.test.ts test/harness/codex/packaging/runtime-version.test.ts
```

The new cut regression was also checked red: removing only the insertion
of the routed `reached` answer into `scan.affected` made
`an_edit_on_a_lane_runs_its_own_files_and_the_shortest_importers_first` fail.
It counted all 22 files as Edit instead of the expected eight. The restored
candidate passes. This confirms that the new tests exercise the edit cut,
not just collection of an affected answer.

Five temporary probes passed on a test-modified tree:

1. Unequal importer durations keep the four shortest other direct importers,
   alongside the edited test, namesake and both bare-source direct importers.
   All 22 expected files complete exactly once, with Accepted decisions and
   remote proof attribution; the other 14 remain catch-up. This also passed
   with a refresh after publication, and with a pause/reopen before admission.
   A catch-up test's pass-to-fail transition appears once; a forced repeat
   at the same key retains the failure and emits no duplicate transition.
2. The pending index still selects all 20 readers of the changed source,
   including catch-up. A named request promotes that complete set, and no
   completion is claimed until every selected file is current. The two
   unrelated files remain outside that selection.
3. Hold the first aggregate affected reply, make a second edit to another
   source and a test, then release the old reply. Only the replacement scan's
   combined edit determines the cut; all 22 latest-revision results are
   accepted with the expected eight Edit files.
4. A malformed partial affected object, missing `transitive`, leaves all
   22 reached files as Edit, with no silent demotion from that answer.
5. With no kept walks, hold the new post-listing affected call. It fails
   under the ordinary 500 ms call budget, not the startup window; readiness
   stays withdrawn. Release it and advance through the ordinary retry
   deadline: rediscovery succeeds and all 20 source readers settle.

The fifth probe initially held its synthetic engine clock at zero after
the expected timeout. Recovery was then correctly waiting for the 1,000 ms
retry deadline, so the probe's own 12-second polling limit failed. Advancing
that clock to 1,001 ms made the corrected recovery probe pass. The other
four probes had already passed. This was not classified as a product defect.

Temporary changes to the peer, test module and production red-check condition
were restored byte-for-byte. `git diff --exit-code <candidate>` and
`git diff --check` passed before this report. Own dependency/build directories
were removed. The delivery commit contains this report alone.

## Safety and parity arguments checked

- A cut changes scheduling origin, not inventory membership or key inputs.
  `enqueue_edits` enqueues every eligible miss as either Edit or EditCatchUp;
  it does not discard the remainder. The latter becomes CatchUp in the
  scheduler. Same-key pending work preserves earlier priority and named-wait
  promotion. A new key re-enqueues the miss, and holds pause admission rather
  than deleting queued work. The probe checked exact identities and accepted
  decisions, strengthening the committed test's aggregate count.
- The affected answer belongs to one `Discovered` value. Acceptance checks
  the listing's projects, environment, producer and closures before inserting
  it into that scan. Interrupted scans preserve reusable walks, not affected
  replies, cuts or bare pending calls. Accumulated invalidations are replayed
  by the replacement scan. A late reply cannot mutate its successor. Cuts
  move into the pending inventory and apply after its acknowledgement; disk,
  publication and completion fences still apply.
- With no aggregate answer, no cut is installed. Invalid or incomplete wire
  objects fail decoding; retained walks are invalidated conservatively and
  the final query may recover an answer. Missing bare-only answers keep the
  aggregate direct set as fallback. Routed bare-query rejection, timeout or
  loss uses that fallback rather than pretending the direct set was empty.
  A lost lane still encounters the existing environment/admission/run-proof
  gates. No new path accepts its results merely because an answer once
  existed.
- Compared `edit.rs` with TypeScript `edit-cut.ts`, `edit-select.ts` and
  `namesakes.ts` against 011 C4 step 4. The routed answer now enters the
  existing local rule: edited tests; reached namesakes; direct importers of
  bare sources; then K other direct importers, shortest known duration first,
  followed by transitive/runtime readers when slots remain. Declared-only
  reach spends no such slot. Unknown durations sort last, with UTF-16
  project/path tie-breaking. Mixed named/bare edits ask about bare sources
  separately. The new duration probe verifies this beyond lexical ties.
  The local branch's response/error behavior is unchanged by the Bare enum.
- Without kept walks, the added aggregate query follows listing, environment
  and every closure. Normally this adds one RPC per edited scan; mixed
  named/bare sources may add the second, narrower RPC. It does not rewalk
  files. Projects are populated, so the aggregate uses the call budget.
  A held call cannot advance or publish after that budget expires. Bare
  reply budget includes worker-queue time; the underlying transport remains
  bounded. A superseded read-only bare task can delay the next task but its
  dropped receiver cannot install an old cut.
- All tiers still use the same `finish_after` selection, disk, producer,
  environment and remote-machine proof checks. Scheduler origin does not
  authorize a current result. The accepted catch-up probe and existing
  remote proof/loss regressions exercise that boundary.
- Failure transitions are generated from prior states at accepted keys;
  their writer appends notifications without filtering on Edit versus
  CatchUp. The probe verified one named-check pass-to-fail transition and
  deduplication of its unchanged failure. This was an engine transition
  probe, not a live harness-delivery measurement.
- `status --wait <source>` selects from every current keyed walk in
  `registration/analysis/checkpoint.rs::select`, independently of the cut.
  All source readers remain in the index. Misses are requested from that
  complete selection, with narrow waits promoted and broad waits releasing
  catch-up. The 20-reader probe verifies index membership and promotion.
  No new end-to-end CLI wait or live delivery experiment ran in this review.

## Notes

**N1, proven pre-existing test race, not a blocker for this delta.**
`discovery::second_edit::an_edit_during_the_first_listing_goes_on_from_the_walks_it_has`
uses local Vitest, not `Host::Routed`. At `second_edit.rs:108`, `asked(32)`
counts logged requests, not completed and polled closures. `scan/window.rs`
submits a window of 32 before polling; interruption retains only Ready
slots, dropping Pending requests whose replies may still arrive later.
For example, 32 requests with only 18 reusable replies can legitimately
need at least 18 further requests to finish the 36-file inventory, making
50 total. Keeping the early `a.test.mjs` walk is compatible with that count.
Holding `b9` near the end of lexical order does not establish a completion
barrier for the first 32 requests. The strict `< 50` assertion therefore
does not follow from the fixture's synchronization.

This delta does not change the local closure window, retention logic or
the local affected response handling. Its new post-listing RPC runs only
on routed discovery. It cannot directly cause the reported local count
failure; changed machine scheduling can expose the existing test race.
The test passed here in the focused three-test filter. The coordinator
reports independently reproducing the race by delaying replies on untouched
code and fixing its synchronization in `6f2ff29a04` for the next beta; that
repair is outside this verdict.

**N2, verification and latency limits.** A failure of the added post-listing
query can now hold up that scan before falling back or reporting its timeout.
This is bounded and does not lose pending validation. The committed tests
cover absent aggregate and bare-only answers; the probes add malformed and
superseded replies. No exhaustive interleaving campaign, real machine
migration or separate installed TypeScript differential ran.

## CI and release evidence

Exact-SHA CI observed:

- CI `51417942986`, Private material `51417942939`, Rust release bundles
  `51417943026`: success.
- Rust `51417942889`: both Linux Cargo jobs succeeded; macOS failed three
  local `status_wait` tests: `boundary::a_slow_plain_status_still_settles_a_result_in_the_last_second`,
  `movement::an_expensive_first_refresh_that_moves_still_leaves_a_whole_plain_pass`,
  and `pace::a_result_in_the_last_second_settles_the_wait`.
  Their fixtures and CLI wait implementation are outside this delta. The
  first two logs show expired refreshes with no completed proof pair; the
  third explicitly observes the stored result only after the 2.5-second
  wait deadline. These failures do not establish a new routed edit-cut or
  reader-selection defect; no macOS reproduction was attempted here.
- Rust parity `51417942967`: hook-process pairings, kit and both daemon
  pairings succeeded. CLI parity/engine failed the local walk-count test
  described in N1. Its source race was assessed rather than treating this
  run as a green full-suite result.

The coordinator explicitly applies the beta policy in `docs/process.md` 6d
at `671364f45b`, which replaces stable 6c benchmark gates for betas:
**no benchmark; owner: the coordinator**. The used-store check on one real
remote guest is pending for this exact candidate. The coordinator's prior
beta.23/.24 observations were 23 to 36 seconds from edit to confirmed fix,
versus about 12 seconds on stable; those are not beta.25 measurements.
Made-store local-host runs do not measure this remote edit-cut change.
This review's PASS does not claim that pending release exercise completed.
