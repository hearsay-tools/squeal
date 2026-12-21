# Beta.7: independent candidate review (032-432)

**FAIL `f5d84456cfeb3b038b645abd26eb15f416251268`: 3 proven blockers,
1 non-blocking should-fix, 0 nits.** The blockers concern supported-platform
compilation, a stable hook writing after native cutover, and lost idle wake
delivery. This is a fresh verdict on the staged release, not its parent,
the early challenge, or beta.6. No beta.6 exception carries forward.

## Verification and identity

Every inspection shell exported `GIT_NO_REPLACE_OBJECTS=1`. The brief
checkout was the expected unstamped integration
`063c0606925401b17f854680c523741f5717967f`. Switched this disposable
review checkout to the exact release before candidate verification:

```text
$ git rev-parse HEAD
f5d84456cfeb3b038b645abd26eb15f416251268
$ git status --short
[no output]
```

Compared reviewed R4 `6f326fb8652b40d28c030305910078032ebabfff`, published
beta.6 `6378196b5242b0ba42ef7d002fd2c4943b010198`, the beta.7 starting
checkpoint `662076ccf4359a1f669cfbc4c3c92521572618f3`, and the unstamped
integration. Beta.6's product difference from R4 is version literals and
fixtures. Beta.7 includes subsequent R6 work and the repairs after 430;
reviewing only the stamp would miss them. After `063c060692`, the release
branch adds 440's build and installer boundary, then the native stamp and
matching generated mirrors. It does not activate the hosted constructor.

Read process, vision, styleguide, board, 032 spec/status, D15 and D16,
ADR 0006, beta.6's results, 430 and its dispositions, the beta.5 validation
record, and beta.7's working rules and 432. Product inspection followed
the changed publication, queue, owner, lease, rollback and hook boundaries.
No product or test changes were made.

### Independent disposable checks

Used a task-owned Boat sandbox with the actual candidate commit and tracked
tree, frozen dependencies, Node 26.13.0 and 22.19.0. All checks below were
on `f5d84456cf`; `git status --short` remained empty after build and tests.
No full suite was run or requested. No live installation, settings,
reporter's project, registry, guest or provider was accessed.

| Command | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0; lockfile unchanged. |
| `pnpm run lint` | Exit 0; 5,546 files, 3 warnings and 2 informational diagnostics, no fixes. |
| `pnpm run typecheck` | Exit 0. |
| `pnpm run build` then `git diff --exit-code` | Both exit 0; generated plugin trees have no drift. |
| `pnpm exec vitest run test/harness/codex/packaging/runtime-version.test.ts test/harness/codex/packaging/runtime.test.ts test/cli/install-sh-codex.test.ts test/e2e/shipped-plugin.test.ts test/keys/key-format.test.ts test/version-sensitive.test.ts` | On **each** Node: 6 files passed, 76 tests passed, 3 existing skips. Includes Codex current and seed, installer failure/seed/retry, and the stable Codex selection from the beta.7 installer. |
| `cargo fmt --all -- --check` in `rust/` | Exit 0 with pinned Rust 1.100.1. |
| `cargo build --locked -p squeal-cli --bin squeal` | Exit 0. |
| `cargo clippy --locked -p squeal-cli -p squeal-daemon -p squeal-engine -p squeal-remote --all-targets -- -D warnings` | Exit 0 on Linux x64. This is not a macOS compilation claim; see B1. |
| `cargo test --locked -p squeal-cli --test cli -- <filter> --test-threads=1` | On **each** Node: `daemon::remote_walk` 7/7; `run::lint_verdict` 5/5; `run::owed` 2/2; `lifecycle::native_lock` 2/2; `remote::pools::native` 3/3; `update::channel` 3/3; `update::removed` 3/3. Total 25/25 per Node. Dependencies were installed, so tool-dependent lint cases executed. |
| `git diff --check <R4> <candidate> -- rust src test install.sh package.json plugins .github` | Exit 0. |
| `pnpm exec tsx scripts/package-rust-bundle.ts --verify --archive <staged-linux-x64.tar.gz> --descriptor <staged-linux-x64.sha256.json>` | Exit 0; schema 1, `0.2.0-beta.7`, `linux-x64`, `x86_64-unknown-linux-musl`, exact candidate commit. |

The first Node 26 attempt passed the other five files but could not set up
`key-format.test.ts`: the reviewer-created shallow clone had no ancestor
release tag. Supplied the real history and `squeal--v0.1.812`, then ran the
six-file command on both Nodes with the passing results above. This setup
failure is not a candidate defect. No tag or test assertion was fabricated.

The session launcher, `~/.codex/plugins/data/squeal-hearsay/bin/squeal`,
reported zero listed files through `checks`. Two calls to
`status --wait 60000 src/harness/codex/build.ts
rust/crates/squeal-daemon/src/registration/analysis/lint.rs
rust/crates/squeal-cli/tests/run/owed.rs` each exited 3: revision 1 was not
listed after 60 seconds. No affected-test verdict was available. This
checkout has no installed dependencies; verification used the isolated
checkout instead. Squeal also excludes `test/e2e/**` and does not run the
Rust checks. The unavailable affected result is **unverified**, not a
finding or a passing-test claim.

### Stable Codex trees and exact archive

Compared every path, mode, object type and blob's bytes with the original
`squeal--v0.1.812` tag, using `git ls-tree -r -z` and `git cat-file blob`
for both trees. This is a byte comparison, not a version-only assertion:

```text
plugins/codex: 53 files, 11516908 bytes; paths, modes, types and bytes identical
plugins/codex-runtime: 66 files, 17533254 bytes; paths, modes, types and bytes identical
```

Their tree objects also match: adapter
`eca88ae7bea6fbb1db6697c360e638c1b7d2de13`, runtime
`5d3ba88f874dc0b80363dec8cc8c36b01f605d37`.

The coordinator supplied the workflow `50858533931` Linux x64 archive and
descriptor. Independently checked the archive and tagged installer bytes:

```text
archive sha256:   5c7d131c789c457f44c2ea882d263669c6321716a9106a302346d1b1eaf4828c
installer sha256: c37154c3bf8cde9ec31ad43b1491828ba80fa957d42e1140916fcd982f71c086
descriptor commit: f5d84456cfeb3b038b645abd26eb15f416251268
descriptor version: 0.2.0-beta.7
```

The installer digest equals `git show <candidate>:install.sh`. B2 used
these exact files and the original stable distribution, not a matching
TypeScript rebuild at the beta stamp.

### Supplied exact-candidate CI and measurements

The coordinator owns CI and measurements. Read its supplied job logs;
made no project API calls. The following observations name the exact
candidate, not worker commits or a dirty tree:

| Workflow | Evidence at review completion |
| --- | --- |
| Private material `50858533959` | Coordinator reports success. |
| Rust release bundles `50858533931` | Coordinator reports all four jobs and all archive/descriptor inventories verified. Independently verified and exercised Linux x64 as above; other platforms' archives were not independently executed here. |
| Rust `50858533772` | Both Ubuntu jobs passed. macOS job `156973876681` fails compilation at B1. |
| Rust parity `50858533766` | CLI/engine and kit passed. Both clone-daemon jobs and both native-hook jobs failed. B3 is a delivery failure in both Node pairings. Other assertions are classified below, not waived. |
| CI `50858533773` | Final: Node 22 shards 1, 2, 3 and 5 passed; shards 4 and 6 failed. Node 24 and 26 failed the action version assertion. Failures include S1 and the reported Antigravity retained-copy failure. No successful full-suite result is claimed. |

Step 6c inputs supplied by benchmark owner `@1825.113` (run
`74c972e5-04f0-4b59-be28-39dacd2b426c`):

```text
bench/boat-run.sh --ref f5d84456cfeb3b038b645abd26eb15f416251268 \
  --rust f5d84456cfeb3b038b645abd26eb15f416251268 \
  --cells ref,wt-3,stress,load-50,size-l --steps 24 --repeat 3
```

Default profile, the union of `@hooks` and `@scheduler`, task-owned Boat
`bx_s3jpy98w`, four vCPUs. The arms select TS and Rust at that same source
SHA. **Final results pending.** The owner reports the first `ref` pair
completed 24/24 steps with exit 0 in each arm, four break and four fix
notices each, and correct settled state including the 500-file broad edit.
At that report, 28/30 legs remained. These are supplied partial observations,
not an independently checked score or a beta.7 benchmark pass. They do not
replace the earlier R4 stress failures.
Installed mixed-runner and managed proofs 433/434 were also unfinished at
this review's cutoff. Unavailable evidence is unverified. None is B1–B3's
basis, and none authorizes release without the required exact-SHA gates.

## Proven blockers

### B1. The supported macOS test target cannot compile

**Proven, blocking.**
`rust/crates/squeal-daemon/tests/host_settings/layouts.rs:57` and
`host_settings/values.rs:136` call `rustix::fs::mknodat` unconditionally.
`tests/host_settings.rs:7` includes them under `cfg(unix)`, which includes
macOS, but this rustix API is unavailable there. The exact candidate's
macOS job reports:

```text
error[E0425]: cannot find function `mknodat` in module `rustix::fs`
 --> crates/squeal-daemon/tests/host_settings/layouts.rs:57:17
error[E0425]: cannot find function `mknodat` in module `rustix::fs`
 --> crates/squeal-daemon/tests/host_settings/values.rs:136:17
error: could not compile `squeal-daemon` (test "host_settings")
```

032 D2's supported-platform Rust matrix and 429's exact-commit Rust gate
cannot pass. This is an introduced source compilation error, not a check
unavailable because of a missing sandbox tool. Successful release binary
builds and Linux Clippy do not validate this test target.

**One-worker fix:** create the FIFO through a supported portable API, such
as the existing `rustix::fs::mkfifoat` pattern in the hook process fixtures.
Keep the nonblocking-layout and settings-refusal assertions. Compile and
exercise the target on Linux and macOS. Do not remove macOS from the gate.
Sent to the parent when confirmed; accepted for repair.

### B2. An already-loaded stable hook writes after successful native cutover

**Proven, blocking, including the opt-in native release.**
`install.sh:1809` through `claudeRunner` changes future runner invocations.
It cannot change code a hook has already loaded.
`rust/crates/squeal-daemon/src/registration/root_lock.rs:50` protects daemon admission,
not those hook writes. The updater's active-process classification at
`rust/crates/squeal-cli/src/update/active.rs:63` likewise enumerates daemon/store roles.

ADR 0006 decision 6 requires “A confirmed hard cutover, no coexistence”;
its rejected alternative explicitly names writers of different versions
on one store. 430 asked for actual writes from the loaded-hook case.
That case was deferred as 438, but this experiment now proves the failure.
It is not a request for speculative hardening or a defect in the untouched
stable distribution on its own.

**Disposable exact-archive reproduction, Node 26.13.0:**

1. Extract the original stable Claude plugin from `squeal--v0.1.812` into
   an isolated HOME's plugin cache. Create a one-test Git fixture and
   independent HOME/XDG/temp directories. Start and stop stable normally
   to create its real store.
2. Launch that plugin's unmodified `dist/session-start.mjs` with a unique
   session ID. A preload timing gate wraps `DatabaseSync.prototype.prepare`
   at its first `SELECT * FROM worktrees WHERE id = ?`, before executing
   the SELECT. The process has loaded the old hook but has not registered
   the consumer. The wrapper resumes by invoking the original method with
   the same arguments; no hook or product bytes are changed.
3. While it waits, run the exact staged installer with
   `--native --prerelease --version 0.2.0-beta.7 --yes --claude` and the
   verified local release source. It exits 0. Run the installed native
   `start`; it exits 0 and serves the root. A second SQLite connection
   confirms the native owner holds the per-root legacy singleton.
4. Confirm the unique session has no consumer row, release the gate, and
   read the committed row after the old hook exits.

```text
legacy version 0.1.812
already-loaded hook gated before first worktree SELECT
installer code 0
native version 0.2.0-beta.7
native start 0
before consumer rows 0
native per-root legacy singleton held True
hook code 0 gate_seconds 0.732 after consumer rows 1
POST_SWITCH_STABLE_WRITE True
```

The old hook also printed its registration. This is an actual committed
stable write while the native owner is active, not merely two open file
descriptors. The subsecond gate fits the hook budget. Both daemons were
stopped and all fixture roots removed. The retained scratch harness and
raw output were sent to the parent for a worker-owned reproduction.

**One-worker fix:** fence loaded legacy hook writers across cutover, or
refuse safely while such a writer can still execute. Retain the successful
future cached-command rewrite and per-root daemon guard. Add this
pre-write gated original-hook regression for installer/updater admission;
check reverse and sibling/other-clone cases within that owner's scope.
Restart advice or another path/version check does not close this case.
Sent immediately after reproduction; the parent accepted and activated
the repair. No repaired tree is covered by this verdict.

### B3. A matching-key failure loses its idle wake across clone replacement

**Proven by exact-candidate CI and the fixture's barriers, blocking.**
`rust/crates/squeal-daemon/tests/hook_process/history/idle.rs:355` expects
Claude's asyncRewake exit 2. In both exact-candidate native-hook pairings,
these cases instead return `(0, Some(""))`:

- `history::idle::idle_waiter_crosses_launch`;
- `history::idle::quiet_sibling_across_launch_keeps_the_waiter`;
- `history::idle::broken_stderr_across_launch_keeps_the_wake`.

The discriminating sequence in `relaunch` is not a bare timeout assertion:
it stops the old clone, launches a linked owner behind a barrier, binds the
original root, proves the saved idle keys match the newly running keys,
then releases the test. It waits until the failure is **current**, proves
the keys still match, and only then finishes the original waiter. The
original generation and unpaid obligation survive through the preceding
checks. Yet the waiter finishes silently instead of waking. The broken
stderr case must still attempt the wake and preserve the unaccepted debt.

These tests have no diff from reviewed, green R4. D15's approved
history-only-process difference explicitly preserves “owed failures” and
“same-session recovery” and says it does not waive delivery parity.
Neither the stronger 394 queue mark nor the pending/stale wording
distinction permits a silent exit for this matching-key failure.

**One-worker fix:** trace the idle obligation through unbound/history-only
observation and arrival at a live root, starting in
`service/hooks/drive/idle/history.rs` and `consumers/idle.rs`. Preserve the
original generation, turn, keys, waiter ownership and cutoff. Require one
wake after an accepted matching-key failure, and no debt acknowledgement
on failed output. Keep the fixture's key/currentness barriers and exit 2;
do not lower the expected exit or extend deadlines to make it green.
Sent when the test contract was confirmed; accepted by the parent.

## Should-fix and remaining red-test classification

### S1. Source fixtures still assume every shipped runtime has the root version

**Proven, non-blocking for native archive behavior.**
`test/e2e/fixture-cli.test.ts:23` assigns the root `RELEASE` to Codex's
current runtime, although 440 deliberately keeps it at 0.1.812. Its expected
daemon version and retained CLI path consequently conflict with the actual
selected stable runtime. The exact CI also rejects the legitimate beta
version at the plain-version assertion in `test/ci-action/setup.test.ts`.
Fix the expectations against the selected artifact and retain the same
identity assertions. Do not stamp the stable Codex trees to satisfy them.

The reported `test/e2e/antigravity.test.ts` retained-copy failure is
**unverified as to cause** here. Its TypeScript marketplace retention path
is separate from native Antigravity hooks. It cannot be counted as either
a proved native failure or an innocuous flake without tracing it.
These red jobs remain red; their classification does not waive the
exact-commit passing-CI requirement for publication.

Other supplied parity failures require narrower reconciliation:

- `registration::faults::retirement_drops_certain_rollback_before_retry`
  observes 14 submissions against 13 expected (“only the fence”). The new
  `journal::retire` calls `owed::hand_over` before shutdown and the fence.
  An additional handover transaction is not by itself proof of a replayed
  rolled-back result. Establish its actual effects before changing either
  the implementation or that assertion. **Plausible, unresolved; not an
  additional proven blocker.**
- Arrival's `Some("running")` versus `None`, its result-count mismatch,
  and idle delivery's `revision 1 pending` versus `stale` overlap 394's
  preserved interrupted work. A durable queue mark is not a current pass;
  the forced-run proof in 441 intentionally requires it. This does not
  settle group moments, original deadlines or the arrival count mismatch.
  **Unresolved; no blanket claim that these reds are harmless or flaky.**
- The floor-first-only `endings::codex_quiet_and_interrupt` failure reports
  launcher/Ready timing with an empty root inventory. The log does not
  establish its cause. **Unverified as to cause**, not excused by the
  isolated checks or B1–B3 repairs.

## What fits and the next repair boundary

| Area reviewed, including changes after 430 | Evidence and limits |
| --- | --- |
| 424, stamp and host identity | Installer/updater defaults select beta.7. Positive stamped fixtures opt in; wrong channel and different prerelease reject before draining writers. Three channel cases pass on each Node with the packer present. Checkout CLI mirrors match the stamp, and build has no drift. No host identity guard or protocol was relaxed. |
| 426 and 436, lease ownership | Native CLI combines recorded and exact-root native evidence; list and manual prune share it. A sibling alone proves nothing about an absent root. Unknown/missing roots keep TTL behavior. Native per-root locks protect fresh leases from stable's absent-owner inference; own-root lifecycle and native-pool cases pass. Supplied original-stable cross-clone controls include reclamation after departure. This does not prove indefinite protection beyond the TTL. Automatic startup pruning still differs from manual native probing and uses the existing TTL for unknown owners. |
| 427, removed roots and rollback | A checked store row supplies a label for an ID Git no longer lists, not stop authority at a reused path. Phase/token and daemon incarnation are pinned across confirmation; unknown records refuse. Three exact-source removal cases pass on each Node, including changed inventory. Live-WAL sidecar recreation between inspection and read remains a documented **plausible** race; no deterministic reproduction here proves another blocker. |
| 428, future cached commands | Installer now changes `hooks/run` transactionally as well as declarations, preserves the recognized guard and rollback bytes, and retains refusal of unknown runners. This fits future invocations. It does not close B2's already-loaded process. |
| 431, requests during acquisition | `Explicit::Wake` uses admission, with the walk result read off the owner. Walking and completed-unbound are distinct; caller deadlines remain. Seven cases pass on each Node: held owner responsiveness, bounded wait/run, slow success, many short clients, no-client resumption, and stop/restart after opening the gate. |
| 437, provider cancellation | Stop finishes after the held provider gate opens in the passing tests. Cancellation while it stays closed is explicitly unproved and deferred; these tests do not promise it or show an indefinite hang. No cancellation guarantee is inferred from 431. |
| 439, optional lint tools | `analysis/lint.rs` tolerates an uninstalled default tool only while another selected tool lints and the missing tool has no retained state rows. The five focused cases per Node cover finding, repeated settled finding, repair, no tools, tool failure, removed-tool rows, and later installation. Exit 3 remains for a genuine unavailable verdict. This matches `reference/repository.json`'s “Tools Squeal runs when installed”; no new settings or broadened lint selection. |
| 440, separate stable Codex | The routine native-beta build explicitly rebuilds Codex at its committed plain version; plain releases use the root. Adapter validation still rejects prereleases. The beta.7 installer alone selects stable 0.1.812 for Codex provisioning. Byte comparison, native build/no drift and dual-Node shipped seed/current cases pass. S1 records remaining single-version fixture assumptions rather than changing the stable adapter. |
| 441, forced checkpoints | Revised assertion requires `queued` at the **same prior-hit key** and an open checkpoint after stop. It then requires exactly one forced rerun, completed checkpoint and cleared mark, and no rerun after a second restart. Both cases pass on both Nodes. It changes no product code and does not excuse a lost idle wake or a cancelled caller's replay. |
| Host activation, publication and queues | Production service still calls `Owners::new` at `service/mod.rs:76`, not the hosted constructor. The private pool/settings work is not evidence that 355 is activated. Inventory capture retains owed queue intent without inventing a key. The journal's handover precedes teardown/fence; accepted-result checks use this run's verified witness. R4's source-reader reorder remains queue-only, with revision/key/group checks. No schema, key format or runner protocol change was found. Deferred abrupt-exit/tentative-hit work is not certified by these normal-stop checks. |

Repair B1–B3 without folding in deferred host activation, a new expiry
policy, provider timeout changes or stable marketplace edits. Preserve the
current exact-version host checks, stored-key provenance, original request
and idle deadlines, group eligibility, unknown-writer refusal and rollback
identity pins. Reconcile the remaining reds through their effects, not by
count-only or text-only assertion relaxation. Keep the beta stamp and both
stable Codex trees separate when rebuilding the next candidate.

The coordinator received each blocker before this file was committed and
has begun local repairs. Those repairs, later installed proofs and later
measurements require their own checked SHA and independent re-review.
This verdict covers only `f5d84456cfeb3b038b645abd26eb15f416251268`.
