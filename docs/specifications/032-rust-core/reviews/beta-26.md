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

## Round 2: PASS 1a7ce227b1c1c9a9bf85b58f04375c61aab64aa7

Zero beta blockers; one proven non-blocking note. Scope:
`a2dd53086e..1a7ce227b1`, the seven 032-554 publication-cost commits,
test-only `c9751db41a`, and the version stamp. This replacement contains
neither the coverage rest nor its proposed clock repair. Round 1 remains
the record of the withdrawn candidate.

This verdict applies the beta criteria in `docs/process.md` 6d on
`origin/main` (`43fd35ee3f`): wrong test results, tests or alerts failing in
normal use, damage, or broken rollback block. The in-place live-store
overwrite below was initially reported as blocking, then reassessed against
those criteria. No supported path to it or wrong-current result was proven.

### Verification

`GIT_NO_REPLACE_OBJECTS=1` was set throughout. The isolated boat.dev source
copy was checked file by file, including symlinks and executable modes,
against candidate tree `20a70d5ee9b3b33265d1fbf59398515b5caa2425` before
testing. The review worktree adds only this report. All throwaway probe
changes were restored byte-for-byte; the sandbox's final tracked diff was
empty. No live daemon, installation, store or guest was touched. No full
suite or benchmark ran. No daemon validated the review checkout; explicit
focused tests supplied its evidence.

Clean-candidate commands and results:

- `pnpm install --frozen-lockfile`: pass, 325 packages.
- `pnpm run lint`: pass, 5,561 files, three warnings and two informational
  diagnostics. `pnpm run typecheck`, `pnpm run build` and tracked drift
  check: pass.
- Node 22.19.0 `pnpm exec vitest run test/version-sensitive.test.ts
  test/harness/antigravity/plugin-version.test.ts
  test/harness/codex/packaging/runtime-version.test.ts`: **34 passed**.
- `cargo test -p squeal-daemon --features dev-harness --lib inventory::`:
  **35 passed**, including mirror, sequence, partial publication, rollback,
  collision, peer damage and sweep tests.
- The same command with `writer::reader::` and `journal::tests::`:
  **one passed each**.
- `cargo test -p squeal-daemon --features dev-harness --test store_and_engine
  journal:: -- --include-ignored --skip journal::cost::`: **56 passed**.
  The measurement was explicitly excluded.
- `cargo test -p squeal-engine --test assembly discovery::second_edit::
  -- --include-ignored`: **three passed**; `discovery::kept_walks::`:
  **six passed**.
- `cargo build -p squeal-cli`: pass. `cargo clippy -p squeal-daemon
  --features dev-harness --lib -- -D warnings`: pass.

All Cargo commands used `--locked`, `-j 4` and `nice -n 19`; selected tests
used at most two threads. That is **103 clean-candidate Rust tests**.
Four additional throwaway supported-path probes passed:

1. The actual TypeScript `Connection` and `createTestFileRepo` write a foreign
   list between native publications, on Node 22.19.0 and 26.13.0. Both modules
   are unchanged from `squeal--v0.1.812`. The foreign producer has no matching
   key, so its list is not trusted. Each next native publication restores
   its own list, producer and matching walk binding. This is repository-level
   mixed-writer evidence, not a complete install/rollback experiment.
2. An equal-length source edit switches the dependency from `peer.mjs` to
   `next.mjs`. The published closure changes from
   `["peer.mjs","repo.mjs","x.test.mjs"]` to
   `["next.mjs","repo.mjs","x.test.mjs"]` and makes one new graph pack.
3. Sixteen successive committed growth stamps are all observed by the kept
   reader, interleaved with `wal_checkpoint(TRUNCATE)`, incremental vacuum
   and full `VACUUM`. Schema movement falls back to a validated snapshot.
   Every checkpoint returns non-busy; after reader/writer shutdown an
   exclusive SQLite transaction succeeds.
4. Two linked worktrees open and retire journals, followed by 24 sequential
   starts and retirements. Store descriptors are 5 initially, 7 with the
   first reader, 9 with two, 8 after retiring the first, and 7 after both;
   the subsequent peak stays **9**. SQLite defers some duplicate descriptor
   closes while this process holds other locks and reuses them on later
   opens. The first probe incorrectly required immediate return to the
   earlier descriptor count; the corrected probe checks accumulation.

### Why the skipped work remains safe

**Read in source and covered by the focused tests.** `Mirror::take` compares
the writer connection's `data_version` and the stored `closure-writes`
marker inside the transaction. It does not infer a shared list from a test
key. A foreign commit, changed marker, restart or reopened writer loses the
mirror. An error after taking it loses it; a failed/ambiguous transaction
retires the writer connection. Refused work has not changed the mirror.
The conditional code/lint cancellation path does not write these shared
rows.

The mirror records list content, producer, walk and binding independently.
Another worktree's producer must be claimed even for equal text. A stored
walk at the same key with different environment or bytes is not bound to the
new list. The existing collision and damaged-peer tests pass. Partial jobs
leave changed lists without a trusted producer; final publication checks
what its current mirror proves and repairs rows pruned between jobs.

The narrowed sweep checks changed/withdrawn keys and removals, preserving a
walk still named by any worktree. Pruning invalidates the remembered walk.
Lost mirror proof or moved environment forces a whole sweep. Its ten-minute
age uses `Instant`, so wall-clock changes do not extend it. A key ending
without an inventory can leave an orphan until the next publication after
that interval; no sweep is promised without a publication, and the orphan
does not supply a current key. Tests cover this boundary, late sweep jobs,
delisting, peer ownership, rollback and new connections.

The kept reader completes its short read transaction before returning.
Normal SQLite commits move `data_version`; another growth stamp, schema,
error or file identity fails the shortcut. Forced refresh always uses the
validated snapshot. Replacement/deletion fail the scratch inode binding;
restart creates a fresh reader. Install/update/rollback stop and wait for
the daemon processes before flushing their stores. Their checkpoint paths
use SQLite and do not overwrite database images. No supported prune,
vacuum, checkpoint or stop path was found that reaches note N1.

Graph equality compares every ordered `Imports` entry, including static and
dynamic path vectors. `Arc` equality compares content. The path table never
recycles ids within a registration. `Made` belongs to the journal and
remembers representations, not store proof; it drops with that worktree's
journal, as does the reader. The clone's mirror retains compact metadata for
shared store rows, not a retired journal's packed graphs or expanded lists.
Current-state reclassification and result/notification publication remain
in the existing transaction paths. The selected journal tests cover foreign
growth, withdrawal, lost acknowledgements, retry, restart and provenance.

### N1: overwriting a live SQLite file in place can leave the kept reader stale

**Proven by experiment; non-blocking under 6d.**
`writer/reader.rs:71-75` reuses a stamp at the same `data_version`.
`Scratch::database` binds the inode, not the contents of that inode.

Concrete probe, using the real journal:

1. Checkpoint and save the valid database at growth stamp 0.
2. Commit stamp 1, sync the journal, and checkpoint again. Both images have
   the same size and first 100 SQLite header bytes.
3. With daemon-side writer and reader connections still open, overwrite
   the same inode with the saved image using `fs::write`.
4. Submit a real no-op writer job (`SELECT 1`) to move the pre-existing idle
   submission watermark. Ordinary `sync_shared()` returns `Ok(false)` and
   retains stamp 1. `refresh_shared()` immediately returns
   `journal growth stamp regressed`.

The throwaway assertion that ordinary sync must reject this restore fails.
This establishes a hidden regression error after unsupported mutation;
it does **not** establish a wrong test pass. The base writer also has a
long-lived SQLite pager. Supported installation and rollback paths stop
the daemon first; a restore by rename changes the inode and is refused.
Normal SQLite maintenance passed the separate probe above. Truncation has
the same cached-pager risk (confirmed in a small standalone SQLite probe);
the native journal probe stopped at its first failing restore assertion.
No additional native truncation result is claimed.

Record in a later `journal/NOTES.md` amendment that its shortcut assumes
open database files are changed through SQLite, never restored or truncated
in place while connections remain open. No product repair is required by
this beta verdict. Reopen this finding if a supported path reaches it or a
wrong-current result is demonstrated.

### CI and remaining release evidence

Exact-SHA CI observed: Private material `51429121314` and Rust release bundles
`51429121168` succeed; both Linux Cargo jobs in Rust `51429121160` succeed,
with macOS still running. Rust parity `51429121082` is still running, with
both native-hook jobs and Rust kit already successful. These observations
are not a claim that the whole CI run passed.

CI `51429121098` has a failure in Node 22 (3/6), job `158917098130`:
`test/integration/pi-silence.test.ts:114`, print/dead-daemon case, expects
`world.spawnedDaemon()` true and gets false. That fixture and its TypeScript
daemon path are unchanged by this range; this is not an execution of the
new native inventory path. Its cause and reproduction on the base were not
independently established here. Other CI jobs remained in progress at the
last read. The coordinator must account for CI under 6d before publishing.

The isolated built-package and used-store upgrade/rollback/upgrade checks
remain coordinator-owned. This review does not claim to have repeated them.
The test-only second-edit repair waits for requests **and answers** before
the edit; its three selected tests pass. No further finding was found in
that repair or the stamp.

**No benchmark; owner: the coordinator.**
