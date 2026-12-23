# Beta.26

## Round 1: FAIL e76ceb539fb09a549163b3b38516f36f1cc8273b

Two proven blockers. Scope: `a2dd53086e..e76ceb539f`, coverage judgement rest
`de7246827b` (032-552), the second-edit fixture repair `6f2ff29a04`, and the
version stamp. The checkout matched the full candidate SHA with
`GIT_NO_REPLACE_OBJECTS=1`. The coordinator accepted both findings and chose
to drop the rest entirely, leaving incremental judgement to later work.

### B1: a backward clock change extends the deferred judgement beyond its bound

**Proven by source tracing; blocking.**
`rust/crates/squeal-daemon/src/registration/analysis/code.rs:187` returns an
epoch `wake_at`. In `analysis/lane.rs:164`, the lane recalculates the entire
remaining wait against epoch time after every condition-variable timeout.

Concrete sequence:

1. A judgement takes at least 7.5 seconds. A subsequent input is skipped
   during its 30-second rest and returns `pending=true`, `wake_at=T+30000`.
2. With no further inputs, the lane starts its timed wait. The wall clock
   moves back one hour while it sleeps.
3. The original monotonic timeout expires. The lane recalculates the epoch
   difference as approximately one hour and waits again. It never calls
   `Code::run`, so `Rest::ends` cannot execute its rollback guard.

The skipped pass remains pending for the clock rollback duration rather
than at most 30 seconds. `Analysis::nudge` wakes only lint. An edit or restart
can rescue the lane, but neither is required to arrive. Existing lint and
code retry deadlines already used this scheduler; this range newly uses it
to defer otherwise runnable coverage judgements.

A future rest must carry a monotonic bound through the scheduler, including
the interval between returning the deferred status and beginning the wait.
The coordinator supplied repair `7c46b6664d` and its red/green test, then
withdrew the mechanism. That repair was read but **not independently judged
or tested** after the instruction to stop. The narrow before-first-wait
ordering was reported as a note; no separate blocker is asserted for it.

### B2: pending is invisible to stored judgement readers

**Proven by a real CLI probe; blocking.** At `code.rs:187-191`, complexity
has already published, but skipping coverage changes only in-memory
`Progress`. The old coverage states and summary remain measured in
`code.sqlite`. `squeal-cli/src/code.rs:148` reads those stores directly;
`squeal-code/src/named.rs::Measures::coverage` takes the old measured CRAP
state without checking its blob against the newly counted file.
`squeal-sections/src/code.rs:220` similarly counts the old states and old
summary waits.

Concrete sequence, verified:

1. Count `subject.js::score` at CC 4. Its test calls it with 0, 1, 2 and 3.
   Coverage judges all five executable lines covered and CRAP PASS 4, at a
   threshold of 4.
2. During the rest, add an `if(x===3)return 3` branch before the final return,
   keeping the same function identity. Complexity publishes CC 5 at revision
   1; the CRAP row still has the old blob and `counted_at=0`.
3. The completed deferred pass reports revision 1, `pending=true`, no problem.
   `squeal code subject.js --json` exits 0 and prints fresh `complexity:5`
   beside `coverage.crap:{outcome:"pass",value:4}`, five of five lines covered,
   and `files:[]`. It gives no pending or stale reason. A measured CRAP below
   the function's current complexity cannot describe these bytes.
4. `status --json` also prints `code.pending:0`, `coverage.crap:0`,
   `waitingForRuns:0` and `waitingForRecords:0` while the lane is pending.
5. With no further edit, the deferred judgement eventually runs and reports
   CRAP FAIL 5.1157407407407405, five of six lines covered. Exactly one
   pass-to-fail transition is stored.

This violates the requested truthful uncertainty for code and coverage
reports and spec 032 D15's stale/current distinction. It is not a request
to erase the last judgement or its notification history. A replacement
mechanism must expose the deferred state consistently to store readers and
withhold old measured evidence for changed bytes. Merely marking lane
progress pending cannot do that.

### Probe and verification

All heavy checks ran in one isolated boat.dev sandbox. Before testing, its
tracked source tree was verified equal to candidate tree
`0afd5d647c8f707eddbf11fcdb9f76dcfcf4020c`. No user installation, live daemon,
live store or remote guest was used. No full suite or benchmark ran.
No Squeal daemon was used to validate the review checkout; explicit focused
checks supplied the evidence instead.

Clean-candidate checks:

- `pnpm install --frozen-lockfile`: 325 packages, exit 0.
- `pnpm run lint`: 5,561 files; 3 warnings, 2 informational diagnostics;
  exit 0. `pnpm run typecheck`, `pnpm run build` and tracked drift check pass.
- Node 22.19.0 Vitest: version-sensitive, Antigravity plugin-version and
  Codex runtime-version files pass, **34 tests**. The separately selected
  key-format file cannot initialize because the sandbox source copy has
  no release-tag history; its 12 tests are **unverified**, not a product
  finding. The initial Rust command also needed the sandbox's installed
  Cargo home set explicitly before the successful commands below.
- `cargo test -p squeal-daemon --features daemon-allocator --lib
  registration::analysis::code::`: **3 passed**.
- `cargo test -p squeal-daemon --features daemon-allocator --test
  store_and_engine registration::coverage:: -- --include-ignored`:
  **6 passed**, including shared-coverage sibling wake, mapper failure and
  same-revision rejudgement.
- `cargo test -p squeal-engine --test assembly discovery::second_edit::
  -- --include-ignored`: **3 passed**, including the repaired fixture.
- `cargo build -p squeal-cli`: pass. All Cargo commands used `--locked`,
  `-j 4` and `nice -n 19`; selected tests used at most four threads.

The throwaway B2 test extended `tests/registration/coverage.rs` using its
`score_project`, `single_slot`, `summaries`, `settings` and `wait` helpers.
Its disposable repository used `Scratch::ensure_live` instead of
`Scratch::initialize` so the unmodified CLI read the same fixture stores.
It invoked the clean-candidate CLI binary directly for `code` and `status`;
no fixture daemon process was installed or advertised as live. The status
therefore correctly says its daemon is down; the mismatching coverage block
is nevertheless read from the same real store/report implementation.

To make the rest deterministic without a large-store benchmark, only this
fixture's coverage call slept for one second **inside** the timed region:

```rust
let started = Instant::now();
if input.env.root().join("review-rest-delay").exists() {
    thread::sleep(Duration::from_millis(1000));
}
let batch = coverage(db, input, at, policy.coverage_exclude);
```

The test created that marker before starting the owner, refreshed once for
the initial observation, waited for the initial judged PASS, edited the
source, then waited for a successful deferred revision-1 progress with a
wake. It checked the SQL blobs, captured both CLI outputs, waited for the
autonomous FAIL, and checked its single stored transition before asserting
that the deferred CLI output must not still contain measured CRAP 4.
That assertion failed exactly as B2 describes. Initial probe setup errors
(reading before the first observation, then pointing the CLI at a development
namespace) were corrected before this result; neither was a product finding.

The comparator had already completed when the coordinator instructed the
review to stop: disabling only the rest guard, with the same simulated
cost and source edit, passes. Its revision-1 completed pass has matching
complexity/CRAP blobs, CRAP FAIL 5.1157407407407405 and the correct six-line
denominator. All temporary source and fixture changes were restored
byte-for-byte, and the sandbox tracked diff was empty afterwards.

### Other conclusions and limits

Normal-clock deferral has its own timer, so no external wake is required.
Skipping does not extend the rest deadline; a completed judgement does not
arm an idle periodic pass. Complexity still runs before the rest guard.
Pause withdraws the generation; resume supplies the latest input. Restart
creates a fresh `Code` with no rest. Existing failure-transition storage is
unchanged, and the B2 probe verifies one eventual CRAP crossing. No new
end-to-end hook delivery, CLI wait or complexity/coverage run experiment is
claimed. Further checks stopped at the coordinator's instruction after both
blockers were accepted.

The test-only second-edit repair now waits for all 36 requests and 35
answers, then pumps the pipe before editing. The focused three-test filter
passes. No new semantic failure was found in that fixture change or the
version-only stamp.

Exact-SHA CI observed: Rust parity `51423651791`, Private material
`51423651697` and Rust release bundles `51423651767` succeed. CI
`51423651655` fails the untouched TypeScript
`test/runner-host/host-nice.test.ts:647` case, at line 712: expected nice 13,
received 0 on Node 22. Rust `51423651829` was still running when last read.
These are not a claim of passing full-suite CI.

**No benchmark; owner: the coordinator.** The coordinator supplied one
made-store comparison per version, 2,550 files and 44 test batches: daemon
460 CPU seconds with the rest versus 995 without; coverage threads about
83 versus 225, with no measured edit-speed gain. This review did not repeat
or independently validate those performance measurements.
