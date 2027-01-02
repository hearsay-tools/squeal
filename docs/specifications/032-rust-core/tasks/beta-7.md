# Beta.7: prove the installed build on the failed workflow

2026-12-21. The operator approved proceeding with the opt-in beta.7.
No stable, marketplace, main or host changes. Leave the host on 0.1.812. Use isolated fixtures
and disposable Boat for builds. Never operate on the reporter's checkout,
leases or guests. Keep real paths and account details out of the evidence.

## Starting point

Freeze at `checkpoint/032-r6-02` (`662076ccf4359a1f669cfbc4c3c92521572618f3`).
It includes the changes through the [joined settings checks](beta-5-r6-host.md#420-checkpoint-2026-12-21),
not host service activation. Its installer and updater still select beta.5.
This is not a verified release build. Do not copy the [beta.6 waiver](beta-6.md#publication).
Finish 397 separately and require evidence before any join. Defer 355
activation, 398 and 414–417 unless needed for a reproduced blocker.
Keep independently tested source checkpoints before each join. 424 and the
following checks are prerequisites, not a request to finish the entire backlog.

## Working rules

Read 032 spec/status, D15 and the [beta.6 results](beta-6.md). Send early
findings and request any crossing before edits. Commit only owned paths,
no push or release actions. Use disposable Boat, isolated HOME/XDG/temp,
Node 22.19.0 and 26.13.0 for focused changed behavior, red then green,
Rust fmt and strict Clippy for changed crates. No routine full suite. The
coordinator owns the version stamp, integration, and paired `@hooks` and
`@scheduler` benchmarks via `bench/boat-run.sh`.

**Operator, 2026-12-22.** Leave TypeScript unchanged from this point.
Use it as a control. Record existing TypeScript defects for later Rust
work, not as prerequisites to fix in either implementation now. Preserve
failed checks, identify the matching evidence and distinguish any worse
Rust behavior. Do not infer a match from an unmeasured control. No change
to the exact release checks or the commitment to fix 398 first.

## 424. Stamped fixtures

Use /worker. Repair the [channel mismatch](../reviews/beta-6.md#s1-native-integration-fixtures-request-the-wrong-channel)
in `squeal-cli/tests/update/{harness,live}.rs` and dedicated tests. Exercise
interactive acceptance and noninteractive delivery through rollback on a
prerelease stamp and stable. Preserve rejection of the wrong channel. Prove
the checkout runner host matches the tested version in a disposable build.
Propose any needed CI change with failure evidence first. No distribution,
workflow, product or version edits in this commit.

## 425. Listing and recovery

Use /researcher. Compare stable, the published beta.6 and the checkpoint
on an isolated copy of the reported workload. The operator reported two
observed edits but no published test list, tests, lint or complexity. The
first Vitest host lost SSH (255). Another guest then showed repeated host
starts about a minute apart. Named waits returned 3. Manual lint reported
EOF and the test request timed out. These are symptoms, not a diagnosis.

Start at the remote listing and owner poll. Trace a single attempt through
lease, SSH, runner handshake, listing, publication and dispatch. Include
Vitest and node:test in one clone, two simultaneous linked worktrees,
`whenLost: "not-run"`, a first connection loss and a healthy replacement.
Separate guest reuse from a fresh guest and compare a single-worktree run.
Capture exit causes and timing spanning two heartbeat periods. Distinguish
lost listing, stalled publication and lost client replies. No fallback to
local execution. Report the first failing transition and a regression test
before assigning a code repair. The [earlier managed run](../research/beta-5-r5-remote-managed.md)
used one fresh guest at a time and a different version stamp. Own only
`research/beta-7-listing.md`. Use disposable OpenSSH, not live pools.

## 426. Native lease ownership

Use /worker. Two linked worktrees active in native Stats had recent slot
heartbeats but `leaseHeld: false` in `pools list`. In beta.6 compare
`remote/list.rs`, `lease/clock.rs`, `prune.rs` and the separate liveness
callback in `registration/remote/startup.rs`. These paths are unchanged
at the checkpoint. Do not infer the daemon lost its lease from CLI output.

Prove the discrepancy with real native registrations and an isolated
registry. Trace the consumers of each liveness answer. Test safe list,
claim, renewal and prune decisions for local, sibling, other clone,
unknown, stale and departed owners. Protect any live guest without making
a dead owner's slot permanent. Use fake providers for destructive cases.
Send the proposed ownership rule before edits. No changes to expiry policy.
Own remote lease clock, CLI list/prune and their dedicated tests.

## 427. Rollback with a removed linked worktree

Use /worker. A different clone blocked the whole host's rollback. Native
Stats returned an active ID absent from Git, still identifiable in its
store. `update/active.rs` refused with `cannot locate registered worktree`.
Stopping only the removed root with `squeal stop <missing-root>` unblocked
`update --rollback --check` and rollback succeeded. No manual store edits.

Reproduce with a removed linked worktree and a live sibling. Check both
updater and installer. Require safe retirement or exact actionable recovery,
not skipping unknown writers. Preserve identity checks, confirmation,
side-effect-free checks and WAL flush. Cover a reused path and a changed
daemon between discovery and confirmation. Confirm 0.1.812 works afterwards.
Own updater active discovery, corresponding `install.sh` discovery and
dedicated removal tests.

## 428. Old hooks after the switch

Use /worker. A pre-upgrade Claude session started a new 0.1.812 daemon
beside beta.6 after cutover. Both opened the same clone store. This was
observed separately from 425. Reproduce in a disposable HOME with a session
that cached its command before installation. Check the reverse switch too.
Propose a safe cutover or refusal before edits. An instruction to restart
sessions did not prevent concurrent writers. Do not kill harnesses or
change the stable plugin distribution. See ADR 0006 decision 6. Own new
cached-session tests. Agree production files before editing; 427 owns
active discovery and 424 owns updater fixture helpers.

## 429. Installed candidate, not an unstamped proxy

Coordinator. Require fixes for reproduced blockers, independent review,
matching version pins, exact-commit CI including Rust and parity, four
verified archives, and the paired measurements for the included changes.
Keep the marketplace build separate. Prove 424's matching runner host and
wrong-channel negative controls. Classify any unexplained parity timeouts.

Before publication exercise the staged, stamped archive with isolated HOME
and a task-owned Proxmox pool under the [managed test rules](beta-5-remote.md)
when authorized. Repeat 425 with a source change that breaks the empty-title
test and an independently passing new test. Require automatic listing,
actual test runs, lint and complexity, delivery before a manual trigger,
source wait 1 then 0 on repair, and no notification duplicate. Under a
permanent outage require an explicit bounded no-verdict rather than a hang
or a pass. Check 426–428, cleanup and stable recovery. Record artifacts
and exceptions. Do not tag, publish, or change any installation on the
operator's host as part of staging.

## 430. Early challenge

Use /reviewer. Source only, no verdict. Own `reviews/beta-7-early.md`.
Read the 424–429 contracts against `662076ccf4`, beta.6 and ADR 0006.
Give each owner the smallest counterexample and executable check. Start
with native lease reuse after stale liveness, sibling or other clone
ownership, switched or missing roots, and a cached hook racing cutover.
Which failed listing or publication would the old canary still miss?
Classify parity under 032. Send actionable cases immediately, before
integration. No live access, installs, product edits or test runs.

## 431. Bound a request during remote acquisition

Use /worker. Repair only after a failing deterministic test. 430 found
`registration/drive.rs` handles `Explicit::Wake` on the owner. During a
`whenFull: wait` walk, `assembly/remote/mod.rs` can wait in `PoolRouter::settled`
without a deadline. This could explain manual requests hanging, not why
an initial unattended list failed. 425 owns that separate SSH experiment.

Gate the first connection of a disposable fake provider during a walk.
With a real owner, exercise the named wait and manual run paths. Show
whether a client timeout leaves the owner blocked. Check snapshot and
sibling progress before releasing the gate. Then require resumption, no
replay, and correct inventory. A permanent stall must give bounded explicit
no-verdict, not a local fallback. Include successful slow walks and stopped
or replaced owners. Preserve request budgets, quiet startup and `whenLost`.

Own dedicated daemon remote tests. Before product edits send the red case
and proposed minimal change in owner Wake or engine remote admission.
No router policy, protocol, timeout, fixture relaxation, or changes to
397, 425 or 426 files. If not reproduced, send the control and stop.

## Early challenge disposition (2026-12-21)

[430](../reviews/beta-7-early.md) is not a verdict. Investigate the
unprompted loss (425) separately from a blocked explicit wake (431). In
426 the isolated red case at `582b02a750` used two real native registrations
and a fake provider. At heartbeat age 12 s both slots and both guests
appeared expired. Manual prune removed both slots and released both guests.
This does not show that anyone ran prune on the reporting host. Check
stable startup in a separate clone sharing the registry, as well as native
list and prune. Distinguish an owner blocked longer than the TTL from this
fresh-heartbeat case.

427 must distinguish registration replacement and path reuse from a missing
root. 428 must distinguish installer and updater behavior, a cached command
from a running hook, and a daemon start from an actual store write. 424
must show the packer executed and test host identity, not just an exit code.
Use 430's installed matrix for 429. No exception carries over from beta.6.

## 432. Independent candidate review

Use /reviewer. Review the exact release SHA supplied at dispatch, not the
brief checkout. Base: reviewed R4 `6f326fb8652b`, also compare published
beta.6 `6378196b52` and identify the unstamped integration SHA. Read 032
D15, ADR 0006, [430](../reviews/beta-7-early.md) and its dispositions,
the [validation record](../research/beta-5-validation.md) and [beta.6](beta-6.md).
Check publication and queue fences, deadlines, host activation boundary,
recovery after failure, manual vs automatic pruning, cached hooks at cutover,
rollback identity and exact-version distribution. Reconcile red tests with
the diff and separate correctness from timing. Notify the parent immediately
of blockers. Commit only `reviews/beta-7.md` with the exact verdict and
limitations. Coordinator owns CI and measurements. No live access or push.

## 433. Installed mixed-runner recovery

Use /worker. Exercise 429 and [430's installed matrix](../reviews/beta-7-early.md)
on disposable Boat. Verify the dispatched workflow SHA, Linux x64 package
and digests, then use its exact installer. Adapt 425's isolated OpenSSH
driver, comparing a dropped connection with permanent outage and a healthy
replacement. Record what happens without a named wait first. Require a
stored failed test and an independently passing edit, actual lint and
complexity, notification exactly once, source wait 1 then 0, and a working
stable rollback. Exercise cached command lines before and after the switch
and rollback with an absent linked root. No live installations or accounts.
Report any correctness failure immediately. Commit only sanitized
`research/beta-7-package.md`.

## 434. Managed provider

Use /worker. Only on explicit managed dispatch. Follow [the managed rules](beta-5-remote.md)
and [earlier isolation](../research/beta-5-r5-remote-managed.md) on Proxmox,
not Agent37. Use the exact staged archive in a disposable HOME, no changes
to host integration. One new task-owned guest at a time; exclude other
leases, real projects and all existing guests. Compare cold and reused
mixed-runner listing, lint, complexity, fail and repair on an isolated clone,
including a second linked worktree queued for one slot. Confirm actual
remote execution, distinct roots, automatic delivery, slot transfer after
release, and cleanup. Keep fault injection in 433. Report blockers at once.
Commit only sanitized `research/beta-7-managed.md`.

## 435. Paired measurements

Use /worker. Apply [the benchmark brief](beta-5-r3-benchmark.md) for the
specified TS and Rust commits, with matching version identities. Use only
`bench/boat-run.sh`, default profile, 24 steps and three repetitions. Use
the union of `@hooks` and `@scheduler`, each common cell once. Notify the
coordinator of any incorrect result immediately. Keep incomplete evidence;
no timeout, scoring or harness changes. Record the SHAs and job owner.
Commit only sanitized results and `bench/results/TREND.md`.

## 436. Protect native leases from stable startup

Use /worker. In 426, starting stable 0.1.812 in another clone twice released
a registered native root's fresh slot and fake guest without manual prune.
Repair this proved case. No claim that this alone explains 425. Read ADR
0006 decision 6, 001 D10, 026 D15 and `src/core/daemon/{lock,ensure}.ts`.
Stable startup uses its own probe. A CLI-only change cannot protect the
owner. No stable edits, fabricated heartbeat, TTL or schema change.

Start at daemon registration and ownership teardown. Test the existing
per-worktree SQLite singleton as a compatibility guard, not a new process
or queue. Check stop, rollback, crash, sibling independence, held legacy
lock, unsafe paths and competing starts. Prove with a real stable process
and isolated fake registry that a fresh native lease survives stable
startup in another clone, and that actual departure permits reclamation.
Inspect TTL limitations, mixed-version probes and file-descriptor lifetime.
Send a plan before product edits. Own dedicated daemon registration tests
and, after agreement, registration lifecycle only. Avoid 431's drive loop,
426's CLI and installer files. Use disposable Boat. No live provider access.

## Integration decisions (2026-12-21)

- 431: With the first connection held, a 1.5 s named wait timed out.
  The same owner then failed to answer a detailed status in 3 s, while
  its sibling answered. A compact status did not exercise the owner.
  Start the wait-policy walk without blocking. Distinguish an accepted
  wake from a finished walk with no lease. Keep the caller deadline.
- 436: The third stable startup also released the fresh guest. Take the
  existing per-root lock before journalling or exposing a lease. Refuse
  a busy or unsafe lock without clearing another owner's claims. Keep it
  through cleanup. Include narrow CLI start and stop changes in 436:
  waiting on that same lock before contacting its owner can deadlock.
  Require evidence for this root, not just its sibling. Keep 426's
  separate checks with a pre-436 owner as well as a joint locked run.
  A busy lock gives stable an unknown owner, not a confirmed live one.
  A connection blocking renewal beyond the lease TTL remains a separate
  risk. It does not explain an expired heartbeat only seconds old.

## Native CLI checkpoint (2026-12-21)

`f171543640` includes 426 only, on a daemon that does not take the legacy
lock. A live, stopped or starting native root is distinguished by asking
its own clone. List and manual prune use the same probe. A missing root or
inconclusive probe falls back to the existing lease TTL. A slow probe can
cost up to 1.5 s per exchange, including rechecks under the registry lock.
The focused remote pool tests passed 24/24 on each Node, owner tests 2/2,
format and strict Clippy clean at source `7d24b27003`. The product trees
match. These tests do not cover the [stable startup case](../research/beta-7-cross-prune.md)
or the combined build. Run them again with 436 and test actual reclamation.

## Rollback checkpoint (2026-12-21)

`907a52c535` includes 427. A missing Git registration may be labelled by
its matching store path, never used to authorize a stop at a reused path.
If the record is unreadable, discovery refuses rather than skipping a
possible writer. A read beside a live WAL can detect changed sidecar
identities, not prevent sidecar recreation if the last writer closes during
the read. The closed-store and crash-copy tests checked names and bytes.

At source `e8f3f71e54` both Nodes passed 94 installer tests and 21 updater
unit tests. On the unstamped run the selected updater integrations passed
22/22 on Node 22.19 and 21/22 on Node 26.13. The unrelated-launcher case
timed out waiting for the TS store to bind before the update and passed
3/3 alone. With a matching beta.7 build the removal tests passed on both
Nodes, but the live stable-channel fixture still failed as expected before
424. The join adds the removal test to version-sensitive CI (`ffe12ba4a9`)
and quotes apostrophes in stop advice (`5e5a9f5f21`). Recheck with the
combined installer, channel fixtures and per-root lock before staging.

## Cached Claude commands (2026-12-21)

In five isolated installer runs with the original 0.1.812 plugin, a cached
Claude command could start a stable daemon after installation. Both it and
the native daemon held the store. The installer had changed `hooks.json`
but not `hooks/run`. `46753ef4ef` changes both in the same transaction.
The rerun showed only native holding the store. The old command registered
through native and rollback restored both files, including the runner mode.
At `d7854da7f9`, four of five tests failed without the fix. With it, both
Nodes passed 93/93 across the cached-command and native installer files.

This covers the shipped runners from 0.1.230 on, not older direct Node
commands. The native updater already replaces runners but may lose the
conditional guard on the oldest one. On rollback an already-open native
session may call a removed wrapper (exit 127). Restart sessions in both
directions. Recheck the packaged build before relying on the switch.

## 437. Stop during a blocked provider connection

Use /worker. Separate from 431's client deadline. At `ed65aedb04` run
`daemon::remote_walk::a_stop_` in the CLI integration tests. Both stops
outlasted a 20 s observation with the fake SSH gate held. They did so even
with responsive owners in 431. This does not prove an indefinite hang.
Keep the gate closed. Trace the router worker join through `first_connect`
and exit. Distinguish the provider's own timeout from explicit cancellation.
Prove child cleanup, release ordering, a new owner and no late dispatch.
Own a dedicated remote transport test. Agree the repair before editing
production. No live providers, global timeout changes or relaxed checks.

## 438. Already-running hooks

Use /researcher. Follow [430](../reviews/beta-7-early.md) in disposable
homes. Hold an already-loaded legacy hook before ensure, finish the switch,
then allow it to proceed. Repeat with a running waiter and in reverse with
a cached native binary. Include a served root, an unserved sibling and a
separate clone. Prove actual writes, not just open files. The 428 waiter
exited before the switch, so it did not test this. Distinguish the 436
per-root lock from clone-wide exclusion. Stop and report any conflicting
writers immediately. Own only `research/beta-7-loaded-hooks.md`.

## Cross-clone startup checkpoint (2026-12-21)

`e5199c12b6` joins the native guard and CLI changes together. The guard
alone broke seven of twelve CLI lifecycle tests: start and stop waited for
a lock the native owner could not release until it heard from the CLI.
The CLI now checks this root's own active or retiring registration and,
where available, the lock holder PID. The daemon tests passed 7/7 and the
CLI lifecycle tests 12/12 with both changes. macOS has no PID evidence.
The tests keep the start, stop and shutdown checks there, but have not yet
run on macOS.

On Node 22.19 and 26.13, starting real stable 0.1.812 in another clone
released the live native owner's fake guest and slot before the fix. With
`2cbacd79fb` it preserved both. Native stop took 106–134 ms. The next
stable start reclaimed both. This proves fresh-lease protection, not the
cause of the reported SSH loss or protection beyond the TTL. Run the
combined 426 and 436 tests and the update and rollback cases at the stamp.

## Stamped fixture checkpoint (2026-12-21)

`8ada2c8bcd` joins 424. On a beta.7 stamp, 17 of 51 updater cases asked
the stable channel for the prerelease. The fixtures now opt in only on a
prerelease stamp. Negative controls cover the wrong channel, a different
prerelease and refusal before draining live writers.

With the packer required, both Nodes passed 54/54 on the stable build and
52/54 on the beta.7 build with the old host. After `pnpm run build` they
passed 54/54 on beta.7. On Node 26 both recording tests failed with an
explicit host identity mismatch and then passed. A hook history test also
went from timeout to pass. This does not explain every parity timeout.

Use the generated mirrors on the separate candidate branch and check for
build drift. The 45 changed files contain only 38 version constants, seven
version fields and 13 updated digests. No change to the fixed Codex plugin,
main or marketplace. A rollback to a matching TS build is **not** a rollback
to stable. Use the original 0.1.812 distribution for installed controls.

## 439. A verdict for the default lint group

Use /worker. Repair the one persistent [425](../research/beta-7-listing.md)
regression, not the idle timeout. `squeal run lint --wait 20000` says the
store or provider failed even with hosts awake and a visible finding.
Stable returned 1 and 0 in the two worktrees. Start in `squeal-cli/src/run/lint.rs`
at the observation's `problem` check. Trace who sets it. Do not ignore it,
trust stale rows or widen selection. Reduce the default `lint.enabled`
ESLint case locally on Boat before adding remote machinery.

Own a dedicated CLI `tests/run` case and module line. Send the first red
case and minimal repair plan before production edits. Require the current
finding, clean and repaired verdicts, including when nothing is pending,
and exit 3 for a genuine provider or store failure. Preserve revision and
path checks. Keep 431's router and drive files, transport, timeouts, version
and TS untouched. If an actual tool failure explains 425, show the error
and stop. The coordinator covers `@hooks` and `@scheduler` for daemon edits.

### Default lint checkpoint (2026-12-21)

`6bc008ccf8` joins 439. The default tools include oxlint. Its absence
marked the whole lane failed even when ESLint ran and stored a finding.
The focused CLI cases passed 6/6 on each Node with real tools installed.
The finding returned 1 twice and 0 after repair. No tool, a throwing
configuration and a removed tool with rows still returned 3. Adding a
missing tool and changing the manifest then gave its new finding, not
the earlier clean verdict. This is local evidence, not the installed
remote proof or a change to the idle timeout.

## 440. Stable Codex runtime at the native stamp

Use /worker. Repair the release-branch build only. In disposable preflight
`4685410345` the build had no drift but `test/e2e/shipped-plugin.test.ts`
failed before the Codex current cases: `runtime.json names no plain version`.
The adapter correctly refuses a prerelease. Keep its stable runtime exactly
as shipped in 0.1.812, including manifests, digests and CLI. Keep the
native checkout runner at beta.7. Read 002 D7–8 and 032 D15. Start at
`src/harness/codex/build.ts` and the explicit version argument. Check the
other root-version assertions for conflicts. Send the proposed boundary
before edits. No adapter, parser, generated tree, CI or installer edits.
Do not skip builds, tests, integrity or version checks.

Own the Codex build entry point and dedicated tests only. Require no
stable build drift and no stamped drift after the coordinator excludes
`plugins/codex-runtime` from the generated patch. Verify the Codex runtime
and shipped-plugin tests on both Nodes, plus relevant version checks,
lint and typecheck. Do not publish. No change to marketplace releases.

### Remote walk checkpoint (2026-12-21)

`3260527c85` joins 431. With `whenFull: wait`, the owner starts the walk
and reads its state once. The run request waits off the owner. During a
held walk, the owner now answered in 1–2 ms. Both clients exited 3 near
1.5 s with an explicit deadline, not EOF. A slow success and a single
run after 12 short clients passed. The CLI cases passed 7/7 on each Node,
engine remote 61/61 on both pairings. A pending wake is admission, not a
lease: the routing tests now wait off the owner and require a bound pool.

Eight parked jobs can fill the remote desk until connection or exit.
Stop did not cancel the provider step (120 s SSH budget). Once released,
stop finished in about a second with no late dispatch. Keep 437 separate.
Neither result proves why an unattended list stalled. Two tests failed
on base and fix without dependencies: the gated Vitest placement test
and the forced checkpoint below. Recheck with the install present.

## 441. Forced run at orderly stop

Use /worker. Classify `squeal-cli/tests/run/owed.rs:22`, red 2/2 on
`a451091685` and 431. With an existing hit, the forced run is interrupted
by `stop`. Its checkpoint and `pending IS NULL` count was 0, expected 1.
Read 339, 394 and the [handover rules](beta-5-r6.md#withdrawal-before-inventory-394-398-401).
Reproduce with dependencies, trace the durable key, pending, old result,
checkpoint, restart and second restart. Compare pre-394. Send proof of
whether it is a contract change or lost work before editing.

Own only `tests/run/owed.rs`. If the durable state is intentionally
stronger, propose the exact replacement assertion with evidence of a
single forced rerun, not a looser check. No production, 397 join, drift
in other tests or version changes. If product repair is needed, stop
and send evidence. Run both owed cases and the focused handover checks
on both Nodes. Do not mask missing dependencies.

### 440 installer boundary (2026-12-21)

The native beta does not ship a Codex marketplace runtime. Rebuilding the
committed stable runtime alone leaves another mismatch: the default
installer would still ask the fixed adapter for a nonexistent prerelease
runtime. For this release branch only, extend 440 to `provision_codex`
and its tests. For the exact beta.7 stamp use 0.1.812 for the Codex
runtime tag and diagnostics. Keep the script's root version, native path
and all other harnesses unchanged. Verify failure, seed retention, retry
and the selected runtime, including a stub case without the Codex CLI.
Do not relax the adapter or omit the real installer check.

### Combined preflight, not a release (2026-12-21)

Disposable `4685410345` included 424, 426–428, 431's product change and
436, before 439–441. On Boat, `pnpm install --frozen-lockfile`, build
with no plugin drift, lint, typecheck, Rust fmt and strict Clippy for the
four changed crates passed. The earlier attempts stopped on the import
order corrected in `4e903bc19e` and on missing evaluation sources in the
sandbox archive, respectively.

On **each** of Node 22.19.0 and 26.13.0:

- The original stable distribution started in another clone and left the
  native slot and guest alone. Native stop freed the lock. The next stable
  startup reclaimed both.
- The selected Rust tests passed: recording 2, TS host pool 2, root lock
  7, CLI units 52 and CLI integrations 100 (update, pools, remote walk and
  lifecycle). This includes removed-worktree rollback with the guard.
- The four installer files passed 115 cases, plus key format 12 and version
  sensitivity 7. Vitest reported 144 passed and six skipped overall, but
  **failed** in `shipped-plugin.test.ts` setup for Codex current. The
  manifest rejected the prerelease version. Both runs exited nonzero for
  that same reason. Do not waive it or use this stamp. Recheck with 440.

### Stable Codex checkpoint (2026-12-21)

Keep `8a0bf832d8` and `c8d52d838f` on the release branch only. Rebuild
the runtime from source at its committed plain version on the native
beta line. The adapter still rejects prereleases. Independently compare
both Codex trees to the 0.1.812 tag and require the native host to match
beta.7. Neither a fixed adapter rebuild nor a Codex asset belongs to this
release. The installer pin is specific to beta.7, not a future beta.

The disposable stamped build had zero drift. On each Node, the 13 focused
files reported 143 passes and three existing skips. The current and seed
plugin cases passed. The stub verified the stable tag, refusal, seed and
retry. Real Codex provisioning and later-runtime tests were not run there.

### Forced checkpoint comparison (2026-12-21)

Before 394 (`e0b9878e60`), the interrupted forced run had no pending mark.
Now the handover records `queued` at the prior hit's key. Both kept the
checkpoint open, ran once more on restart and did not repeat on a second
restart. `ae1dc6d5e4` requires the same key, the queue mark while stopped
and no mark after completion. This failed on the older code on both Nodes.
With and without dependencies the revised cases passed all 12 runs. Each
Node passed seven CLI handover tests. The paired checks passed 22 journal
and six engine cases in either order. No product change or 397 join.

## Candidate 1 (2026-12-21, not a publication)

Unstamped integration `063c060692` plus the two release-only 440 changes
(`96cf430f36`, `9a06f3ca8b`) and 40 stamp files give
`f5d84456cfeb3b038b645abd26eb15f416251268` on `cand/0.2.0-beta.7`.
The checkout runner and native CLI report beta.7. The Codex adapter and
runtime match the stable tag exactly, also after the build. No workflow
change. No daemon in the staging checkout. Focused checks on disposable
Boat with frozen dependencies:

- Build, plugin drift, lint, typecheck, Rust fmt and strict Clippy passed.
  Each Node passed 15 CLI cases (walk, lint, forced run), two routing
  cases and gated Vitest placement with dependencies present.
- Vitest: 93 passed, three skipped and one failed on each Node. The real
  Codex installer passed. The later-runtime proof's nested migration could
  not archive `squeal--v0.1.367` because the sandbox lacked that tag.
  With the historical plugin restored (Git tree `644dc2d397`), the direct
  migration and later-runtime tests passed on both Nodes, including all
  three nested checks with Codex 0.179.0. No candidate edit between runs.

CI `50858533773`, Rust `50858533772`, parity `50858533766`, private
`50858533959` and release bundles `50858533931` started at this SHA.
432 reviews that SHA. For 435 both legs use this commit's matching
version, not a beta daemon paired with a stable runner. Installed package
tests still require the verified workflow artifacts.

## Candidate 1 CI repairs (2026-12-21)

Start at the exact failing `f5d84456cf`, not the board checkout. See the
working rules. Each is the first correction of this specific CI failure.
No relaxed assertions, ignored tests or longer deadlines. Prove any change
of expectation against the earlier contract and the installed behavior.
Notify the coordinator before product edits. No new push during review.

## 442. Hook history across launch

Use /worker. Rust parity `50858533766`, native hooks on both Node orders.
Start at `squeal-daemon/tests/hook_process/history/{arrival,idle}.rs`.
Investigate the lost vote, running instead of quiet, missing wake and
pending instead of stale. Compare handover before and after 394 and the
436 guard. Show whether the actual user loses a notification. Require
once-only wake and unchanged failure recovery across restart, including
broken stderr and a quiet sibling. Also classify the floor-first
`endings::codex_quiet_and_interrupt` startup miss. Own only these hook
fixtures, not registration, journal or production. Send the first failing
transition and proposed contract before editing. Include both Node orders.

## 443. Rollback at retirement

Use /worker. Both clone daemon jobs in `50858533766` observed an extra
write in `squeal-daemon/tests/registration/faults.rs` at line 183. Own
that test only. Identify the submission, prove no retired retry or
publication and prove the next owner executes exactly once. Compare to
394's owed handover. Do not just raise the expected count. Preserve all
fault, gate and capacity checks. Send diagnosis and proposed change before
editing. Run registration fault cases on both Node orders.

## 444. Portable FIFO fixtures

Use /worker. Rust `50858533772` macOS job `156973876681`: `mknodat` is
unavailable. Own `squeal-daemon/tests/host_settings/` tests only. Use a
portable FIFO creator with the same permissions and no writer in layouts
and values. Keep both tests enabled on both platforms. Check other test
calls under that directory. Run host settings tests, fmt and strict
Clippy. Final macOS proof in candidate CI.

## 445. Committed action version

Coordinator. Node 24 and 26 in `50858533773` saw the actual beta.7 CLI,
not the plain version shape in `test/ci-action/setup.test.ts`. Require
exact equality to the root package version with the trailing newline.
Keep the rest of the action checks. Do not change the action or its tags.

### Candidate 1 checks, 17:42 UTC

Private material passed. All four jobs of `50858533931` passed. Verified
the eight files against this commit, version, tag, platform, descriptor,
archive and inventory. Linux x64 artifact `17462602386`, archive SHA-256
`5c7d131c789c457f44c2ea882d263669c6321716a9106a302346d1b1eaf4828c`.
433 uses it, not a local build. Reserve 434 for the corrected candidate.
435 owner `1825.113` started the default paired run at 17:31 UTC on
Boat: both refs `f5d84456cfeb3b038b645abd26eb15f416251268`, cells
`ref,wt-3,stress,load-50,size-l`, 24 steps, three repetitions.

This candidate cannot ship. 442–444 are in progress. For 445, the exact
root version replaced a plain-version pattern in `0f43207f06`. The
staging checkout has no daemon. The six cases in `setup.test.ts` passed
on each of Node 22.19.0, 24.22.1 and 26.13.0. Biome passed. No action
change. Await the remaining CI results and committed review.

## 446. Refuse loaded writers before activating native

Use /worker. Repair 432 B2, first correction of this mechanism. 438 is no
longer hypothetical. On the exact archive a stable 0.1.812 SessionStart
paused before its first worktree SELECT wrote a new consumer after native
started with the root lock. Follow ADR 0006 decision 6. Start with the
reviewer's isolated probe. Propose the smallest bounded refusal or drain
for both `install.sh` and `squeal update`, including a hook arriving after
initial discovery. Explain which entry points are closed before the last
check, what can still race and how rollback leaves the prior install usable.
A single early scan does not suffice. No killing hooks, machine-wide scans
of unrelated files, stable changes or schema changes. Preserve scope, user
confirmation, side-effect-free checks and transactional recovery.

Own dedicated installer and native update tests. Send design and exact
production paths before editing production. Reproduce with original stable
bytes. Require no late write after success, bounded actionable refusal
while held, successful retry after exit, no unrelated process interference,
and no false refusal of the caller. Include a waiter and sibling. Separate
reverse rollback risk. Report a need for changed architecture immediately.

## 447. Stable plugin identities on the native stamp

Use /worker. Repair the release-only plugin identity mismatch at `f5d84456cf`
(second correction of 440's separation mechanism). CI `50858533773`, Node
22 shards 4 and 6. Codex in `test/e2e/fixture-cli.test.ts` must expect the
actual stable runtime version, independently anchored to 0.1.812 on beta.7,
not the native stamp. Retain all launcher, process, seed and cleanup checks.
`test/e2e/antigravity.test.ts` cannot find the retained copy's `plugin.json`.
Prove cause first. If Antigravity requires plain versions, propose keeping
its entire committed tree identical to 0.1.812 like Codex. Keep the deletion,
launcher and real failure delivery tests. No relaxing version parsing.

Own those two tests. Send design and exact additional build/test paths
before edits. Coordinator owns any generated tree restoration. No change
to the installer, stable release, Claude, native runner, CI or marketplace.
Require clean rebuild with frozen dependencies in disposable Boat, strict
stable tree comparison, lint, typecheck and real affected fixture tests on
both Nodes. Send the first contradiction promptly.

### Candidate 1 parity and review blockers

`50858533766`: Rust kit and CLI parity and engine passed. Both daemon
jobs and both hook jobs failed. At retirement the extra submission is
consistent with 394 recording owed work (443 to prove it). The missing
wake in three launch cases under both Node orders is a delivery blocker,
not a reason to change the expected exit from 2 to 0. Keep it separate
from differences in the pending status text. `50858533772`: both Linux
jobs passed. macOS could not compile the FIFO fixtures.

432 also demonstrated a store write after a successful switch. With the
stable SessionStart paused before the first worktree SELECT, install and
native start both succeeded. Releasing the hook added its consumer row
while the root lock was held. Changing the command used by future hooks
and excluding a second daemon do not fence this writer. See 446.

### Repair decisions (2026-12-21)

444: `c7d60447e3` makes both FIFOs with `mkfifo -m 600` and verifies
their type and permissions. Linux passed 14 host settings tests (three
ignored), both FIFO tests repeated and under umask 077, fmt and strict
Clippy. A separate Darwin-target check reproduced E0425 on the old call
and compiled the helper. It did not build the whole crate. Require macOS CI.

446: refuse the forward switch if a loaded legacy hook can still write,
including a long-running waiter. No override or signalling the session.
Keep the normal daemon drain, check again after redirecting entry points
before activating native, and restore the old installation on refusal.
Test retry after exit. Do not claim this covers in-process integrations
or the reverse direction without separate evidence.

447: the Antigravity copy helper accepts plain versions only. A beta stamp
left no retained launcher or plugin. Restore exactly seven version lines
from stable on the repair branch. Preserve the stable build and checks
without changing the version grammar or the native installer. The plain
TS installer path needs the matching source tag. `prepare-version.ts` is
for a plain next patch and is unchanged. Check drift again at the join.

## 448. Mixed-runner list after adding a test

Use /worker. Repair the installed 433 failure, first attempt. On exact
`f5d84456cf`, no SSH loss, one linked worktree breaks the empty title,
adds a new Vitest file and a lint violation, and cannot finish listing
for 240 seconds. `failures` shows a remote run but the waiter and batches
stay silent. Named waits return 3 before and after repair. A sibling with
a source-only edit works. 433 owns the installed controls and report.

Start at `squeal-states/src/header.rs` and trace the listing verdict back
to the published inventory, engine scan and remote listing attempt. Find
the first wrong transition. Separate worktree and guest reuse, stored vs
current failure and missing vs unpublished list. Reduce to a repeatable
red test on disposable Boat. Require automatic list, both runners, actual
current failure and independent pass, one notification, source wait 1
then 0, without manual run or local fallback. Preserve revision fences,
partial-list semantics and deadlines. Own new dedicated regression tests;
send evidence and proposed production paths before product edits. No
changes to 442's hook history, 443's fault test, installer or provider
policy. No live access. Compare both Nodes and report residual limits.

### Retirement result (443)

The extra submission was 394's handover, not a retired retry. After the
rollback the only additional commit leaves the same key queued. The old
owner published zero runs and incurred no new failure, busy attempt or
ambiguous result. The next started the file once and settled on its first
run. This development fixture does not write claims, so it checks the key,
not clearance of a mark by a claim. The original count failed both Node
orders. The amended case passed five times in each order and all 13 fault
cases passed in each. Fmt and strict Clippy passed. No product edits.

### Plugin identities at the repair join (447)

The Codex fixture expected the wrong version. Antigravity actually lost
its copy and launcher: its copy helper accepts plain versions only. The
plain installer also rejected the installed beta plugin. Restored seven
Antigravity version lines from stable in `9957853e37`. With 447 through
`a2322591b4`, the build and TS installer use 0.1.812 for Antigravity on
beta.7 only. The native CLI version is unchanged. The installer checks
the actual archive version, with the original defaults for Pi and OpenCode.

The combined disposable frozen build had no drift. All 183 files across
Antigravity, Codex and its runtime matched the stable tag. Lint and
typecheck passed. Each Node passed 343 tests in 36 files with five existing
skips. A separate affected check of Antigravity latency on the worker host
hit the 80 ms limit. It passed on Boat. No live harness installation.

### Installed controls (433, 448)

Two independent upgrades from a running stable session reproduced the
listing failure on a healthy connection. Both fresh native controls passed
with the same edits. The upgrade recorded a current remote failure but
could not list the revision or deliver the failure even after 240 seconds.
A separate rollback failure after deleting a linked worktree left the
native installation in place. Neither result is a release pass.

## 449. Rollback before Git prunes a linked worktree

Use /worker. First correction for a missing checkout with surviving Git
metadata. In 433 the clone still serves a deleted linked root. Stopping
the live sibling stops that sibling only. `install.sh --rollback --yes`
refuses with `cannot verify daemon root for PID …`. No Git prune. Compare
both routes with and without a live sibling. Contrast 427's pruned case.

Start with `install.sh`'s `gitKnown` vs `cloneWorktrees` and the matching
`squeal-cli/src/update/active.rs` checks. Own only daemon-root verification
there and dedicated removal tests. Send the failing proof and proposed
rule before product edits. Leave 446's loaded checks, switch and commit
alone. Distinguish an absent checkout from a broken link, reused path or
foreign clone. Preserve all writer, PID, lock, Stats, token and WAL checks.
Require proven clone retirement and restored stable use or an actionable
safe refusal with tested recovery. No automatic prune or store edits.
Prove a changed identity refuses before mutation. Test both Nodes with
the matching installed bundle on disposable Boat. No live access.

### Rollback controls (433, 449)

A clean local fixture reproduced the refusal without remote execution.
The daemon served the clone's common Git directory, with cwd `/`. After
deleting the sibling without pruning, native rollback succeeded. The
shell refused with or without the surviving sibling active. The shell
succeeded with both directories intact, after Git prune, or with both
roots stopped before deletion. The refusal kept native intact. Limit the
repair to shell verification unless a separate native defect is proved.

### Two reasons for silent hooks (442, 448)

442: the development fixture reproduced the missing wake on both Node
orders. Before 394 the same cases passed. At retirement the unfinished
run becomes queued. Its replacement failed at the same key but the
queued mark survived. The news reader correctly withheld a pending result.
Live registrations claim the file before running and clear the claim at
settlement. Development does not claim it. Keep 394's handover. Clear the
mark in development only for an accepted result at that worktree, file
and key. Verify clearance before another restart, no duplicate execution,
and the original wake and deadline. Check the owed run under lookup-only.
Do not infer a live failure from this fixture alone.

448: wiping guest caches and ending the stable session before switching
both left the installed failure intact. Stable recorded `refined` at
revision 0. Native reported revision 1 without advancing the marker. In a
disposable control, removing only the marker restored a failing wait in
3.8 seconds. That is not a repair. Record the checked revision with its
committed inventory, not on admission or startup. Require pending work to
stay pending on failed publication and verify the upgraded install without
store edits. This change and 442 affect separate journal transactions.

### Unpruned checkout result (449)

The shell installer can now name an absent checkout from a single valid
Git entry matching the registered worktree ID. It labels the path
`(checkout missing)` and checks that classification again before stopping
the clone. The label cannot establish the daemon's claimed root. A reused
path, broken link, ambiguous entry or changed classification refuses the
switch. No Git prune, path deletion or updater change.

The staged installer failed all three new real-native cases. With the
repair through `ef361241fa`, both Nodes passed 21 tests each on Boat,
including rollback with and without the linked sibling running and
validation using the restored checkout TS build. Lint and typecheck
passed. Added the unpruned cases to the version-sensitive list in
`a8f6d6a58d`. The list check passed 7/7. This is not yet a rollback from
the repaired release archive to the published stable plugin. Repeat 433
with that exact pair. The native updater still reports a Git-listed path
without the shell's missing-checkout label.

### Forward switch result (446)

Both staged routes allowed the paused stable hook to write after the
switch. The repair through `14001d2ccf` checks for running stable code
before confirmation and again after redirecting entry points, before
publishing `current`. After five seconds each check refuses rather than
killing a session. The last check also looks for new stable daemons. A
late refusal undoes the switch. Close the named sessions or let them
finish before retrying. `update --check` reports these processes on stderr.

With original stable bytes and the first archive, the repaired installer
and the rebuilt updater refused a held SessionStart and a sibling waiter.
Retry succeeded and a cached runner used native. A late arrival forced the
installer to restore the previous files. The updater's corresponding gate
has a unit test, not a late-arrival process proof. Both Nodes passed four
installer cases and the updater integration checks. Linux fmt, strict
Clippy, lint and typecheck passed. Require combined checks and macOS CI.

This addresses the observed forward switch, not every possible writer.
The process check cannot see arbitrary path aliases or code loaded inside
Pi or OpenCode. It covers the selected installations, not a harness left
on stable or old sessions that later start a pre-0.1.230 script directly.
During the final check a new hook can fail before activation. A refused
updater may leave unused directories. The reverse case of an already
running native hook during rollback remains open under 438.

## 450. Release guests before rollback

Use /worker. Repair 1, staged `f5d84456cf`. In 433 after guest replacement,
`sh install.sh --rollback --yes` restored stable but the provider saw no
release for either remaining guest. Stable got no slot and no verdict.
Reproduce with healthy guests before attributing this to the installer.
Compare `stop`, shell and native rollback, including actual owner exit and
provider calls. Check 026 and 029 lease and daemon-exit rules and the test
provider. Use only a disposable Boat with loopback OpenSSH and fake pool.

Start at `install.sh` stop: compare SIGTERM with `squeal-cli/src/update/stop.rs`.
If confirmed, propose paths before editing. Own only the installer native
stop and its dedicated tests. Preserve 446, 449, TS stop, discovery,
identity checks, exit checks and store guards. Request orderly shutdown
from the verified incarnation. Bound the wait. Refuse on identity change,
cleanup failure or timeout without activation or signal fallback. Prove a
shared guest with another owner stays held. Require actual release on last
exit and stable acquisition, failing wait then passing repair without
manual cleanup. Run affected installer tests on both Nodes. No provider,
daemon or benchmark change.

### Inventory publication result (448)

With the repair through `ad44bc30ed`, the native inventory transaction
advances the inherited `refined` marker to the revision it actually
listed. Failed publication leaves it pending. The recorded-stop fixture
now distinguishes a synthetic listed revision from an unlisted one while
the daemon is down. Six regression cases failed on the staged tree and
passed on both Nodes with the repair. All 16 recorded-stop cases passed,
as did fmt and strict Clippy. Recheck the Python kit matrix and the paired
Node inventory test at integration. Both also failed without this repair.

With a rebuilt Linux binary in the original installation, the worktree
that stable had listed advanced twice. The failure arrived once and the
next 20 batches were silent. The repair notice came once. Named waits
returned 1 then 0. No local test ran. With a guest down, both builds
returned 3 at the deadlines. This is not the packaged binary. Repeat
with the corrected archive, including attended waiters and guest loss.

### Healthy rollback controls (450)

Two healthy disposable guests reproduced the failure without a lost
connection or a deleted checkout. Both `squeal stop` and native rollback
released the guests on daemon exit. After native rollback, stable acquired
a guest and returned 1 for the failure and 0 for the repair. Shell rollback
ended the daemon but made no provider call. Stable could not acquire a
guest and returned 3. SIGTERM alone reproduced the missing releases. The
test provider requires an explicit release. It does not model lease expiry.

Use the verified native socket for orderly shutdown, not a signal. Require
both a successful drain reply and actual exit within the group's existing
15 seconds. A shutdown error must not disappear when the process exits.
Check the provider's release independently of the daemon's reply. Keep the
TypeScript stop path unchanged.

### Hook history result (442, 443)

The development journal now clears a queued handover only after applying
an accepted result for that exact key, in the same transaction. The old
owner cannot retry it. The next owner must run it once, even under
lookup-only. The joined registration test checks that one run settles the
same key (`e6947eccce`). A timed-out development run stays queued and may
retry after restart. Live uses claims and clears the claim at completion.
The repair does not change live delivery.

Through `fc863545d4`, both Node orders passed all 35 journal cases and
nine live CLI cases. The final arrival and idle cases passed 11/11 three
times per order. An earlier development-first run failed `lost_live_vote`
before the private hook recorded a wait. This precedes handover and the
result write. It did not recur in nine other runs and remains unexplained.
The separate Codex startup failure did not recur in ten floor-first runs.
Rust fmt and strict Clippy passed. Repeat the combined checks with 448 and
keep the installed attended-session proof separate.

## 451. Pending waiter through explicit stop

Use /researcher. Classify 433's attended r12 against 012 CC3, 011 C9,
032 D15 and stable 0.1.812. In r11 a silent Stop recorded a gated test
as pending. Releasing it woke the waiter once. In r12 `squeal stop`
ended the waiter silently. After restart the failure reached the consumer
only at the next batch. Unlike 442's launch tests the waiter was already
running before stop. Is this specific to an explicit worktree stop? Is it
a regression in normal operation or recovery from a crash?

Start at `src/harness/shared/waiter.ts` and native waiter dispatch.
Reproduce with one gated test on an isolated local fixture, before adding
remote complexity. Compare stable and exact staged native. Distinguish
registration, matching key, timeout, lost acceptance, ordinary stop,
owner replacement and actual consumer departure. Use disposable Boat
only. No real account, guest or provider. Report the first discriminating
result immediately. Propose the smallest check and correction if needed.
No code changes. Commit only sanitized `research/beta-7-waiter.md`.

### Orderly rollback result (450)

The shell installer now verifies the native socket, version and daemon
incarnation before requesting shutdown. If the reply is missing, late or
unsuccessful it refuses even if the process has exited. It never signals a
native daemon as a fallback. A drain reply confirms writer shutdown, not
that an external provider honored a release. Check both separately.

With the first staged binary and the corrected installer (`51184f7350`),
the test provider recorded both releases. Stable then acquired a guest,
reported the remote failure and passed after repair without manual cleanup.
The initial fix also kept a second installation's shared guest usable.
Both Nodes passed 113 installer and cutover checks each. Twelve of the
13 new cases failed with the old installer. The late-reply clock check
has no deterministic test. Lint and typecheck passed.

## Candidate 2 checks

Use the exact new SHA supplied at dispatch. Preserve the first verdict
and [package report](../research/beta-7-package.md). Repeat 432 for the
whole change including 442–450, recording `reviews/beta-7-r2.md`. Include
451's distinction between the explicit stop of a worktree and a daemon
crash under an armed waiter. Check the original stable hook against the
real package on both switch routes. No inherited waiver.

Repeat 433 with the verified candidate 2 installer and archive, stable
served before upgrade, and an attended Claude session. In addition to the
original controls, require the silent Stop to record the gated test before
judging the idle wake. Leave time after recovery for a notification before
repairing. Require normal shell rollback with an absent linked checkout
before Git prune, actual guest release and a restored stable session that
can run remotely. No manual stop, prune or store edits to make it work.
Commit only `research/beta-7-package-r2.md`. Keep 434's managed proof
separate. Pair both legs of 435 at the repaired SHA.

## 452. Installed Antigravity skill count

Coordinator, assertion only. The joined real-CLI check failed at
`test/e2e/antigravity.test.ts:207`: the validator counted three skills
instead of one. The stable tag has `optimize`, `setup` and `squeal` and
its end-to-end assertion still expects one. The staged tree matches that
plugin byte for byte. Require exactly three as the schema test already
does, keeping one hooks file and zero warnings or errors (024 D1).
Verify both files with a real validator on both Nodes. No plugin change.

At `3ad5d7ca3a` the real `agy` validator ran in both the end-to-end
and schema checks. All 16 cases passed on each of Node 22.19.0 and
26.13.0. Frozen install, lint and typecheck passed. The two-line assertion
change is the only difference from the combined check at `e0a975a869`.

## 453. Resume a killed daemon's running claim

Use /worker. 451 found a second failure, independent of the waiter.
After SIGKILL during an actual test, stable ran it again on explicit
start. Native reported a lookup-only baseline miss in both runs. Orderly
stop and restart worked. Recover this one proven case under 011 C4 and
032 D15. First repair here. Do not join the whole held queue change.

Start from staged `3ad5d7ca3a`. Adapt 397 S2 (`d0ef04afb5`) in
`squeal-daemon/src/journal/owed.rs`, its journal claim tests and only
S5's matching live killed-claim test (`7b91d43258`) under CLI restart.
Check independence from S1, registration fencing, malformed or unreadable
legacy liveness, sibling and still-live writers. Stop and report if this
needs a wider change. No new eligibility, wait, planner, schema, hooks
or 416 work. Leave cancellation and unclaimed edits separate.

Require red then green: actual running claim, daemon killed, explicit
start, failure once at the same key, pending cleared, no second run on
restart, unrelated files idle. Check orderly handover too, both Nodes,
fmt and strict Clippy. Parent compares `@hooks` and `@scheduler`.

### Combined checks before 453

On 2026-12-21 the disposable Linux build at `e0a975a869` exited 1.
The only failure on either Node was 452's exact count at line 207:
three skills, expected one. The separate check at `3ad5d7ca3a` above
covers the entire change since that build. Neither run includes 453.

- Frozen install, build, plugin drift check, comparison with the stable
  Codex, Codex runtime and Antigravity trees, lint (three warnings and
  two informational diagnostics), typecheck, shell syntax, Rust fmt and
  strict Clippy with the daemon development harness passed.
- Vitest with the built native CLI, **per Node**: 285 passed, one failed
  as above, three skipped (`bin/squeal` does not apply to the two Codex
  copies or Antigravity). The 23 files included the key and version
  checks. The nested Codex run passed 3/3.
- Rust once: updater units 24/24, host settings 14 passed with three
  paired TypeScript comparisons ignored. On each Node order: 44 CLI,
  two engine, one gated registration, 31 store and engine, 49 hook
  process and 16 recorded Stop tests all passed. That includes the
  linked inventory case and the kit matrix (66 passes, three known
  Vitest cases, no failures or unexpected passes). These are focused
  checks, not candidate CI.

The [installed restart comparison](../research/beta-7-waiter.md) at the
first stamp found two different problems. On the next package repeat the
local gated daemon kill (453), not just guest loss. Confirm one interrupted
claim, a new run at the same key on explicit start, a current failure
without a forced retry and no replay. Record the idle wake separately.

## First fix after publication

**398, decisions 40230 and 48304.** The operator deferred only the [delayed idle
wake](../research/beta-7-waiter.md) for the opt-in beta.7. Name it in the
release notes. A missing test result (453) is not deferred. Resume 398 as
the first fix after publishing beta.7. Do not treat publication as closing
this task or carry the exception into another build.

Use /worker. Read [398 and 414](beta-5-r6.md#032-398-claude-waiter-continuation),
451, D15 and 012 CC3. Start with the installed gated reproduction against
the published binary. Compare held `ce9d8f4587` and `c5609d5fb5` with that
source. Send the proposed owner and files before editing. A disconnected
poll is not proof of no effect. Preserve the original deadline, lock,
consumer generation, turn, policy, worktree and exact input checks.
No automatic validation start or retry of an uncertain delivery or vote.

Require one wake with the actual failure, no new prompt and no duplicate at
the next batch, through orderly restart, a killed daemon and restart of one worktree
while a sibling keeps the same daemon alive. Cover a
replacement consumer, changed key, live sibling, prompt race, broken output,
expiry and `stop --until-start` without restart. Run on both Nodes, fmt and
strict Clippy. Require installed proof, independent review and paired
`@hooks` measurements. Do not change the published tag or assets.

## Candidate 2 (2026-12-21)

`cand/0.2.0-beta.7-r2` is `112085c2a870a22ad3c0cdd3cd7d6e85aae6c92b`.
The last difference from `3ad5d7ca3a` is 453. Startup now includes this
worktree's interrupted `running` claims after fencing the prior native
writer. A legacy socket with no proof of an expired heartbeat prevents
takeover. This is only 397 S2 with a conservative clock-error check, not
the entire held queue change. There is no injected clock failure test.

On the committed tree a fresh Linux build passed fmt, strict Clippy and,
per Node order, 17 daemon and eight CLI checks. The killed daemon left
`running`. The explicit restart produced one completed failure at that key
and cleared the mark. The second restart did not replay it. The unrelated
file stayed idle. Restoring just the prior query and rebuilding reproduced
the CLI failure and both journal failures. An earlier run that reused
binaries after unpacking older file timestamps is not evidence.

- 432: independent re-review by `81b1cf61`, including the installed local
  kill control. Decision 40230 covers only the delay, not dropped work.
- 435: `45aaf4fd` runs the paired TS and Rust benchmark, both refs at
  `112085c2a870a22ad3c0cdd3cd7d6e85aae6c92b`. Same default profile,
  `ref,wt-3,stress,load-50,size-l`, 24 steps, three repetitions. The
  earlier pair stays separate. Neither run has a final score yet.
- CI `50888608467`, Rust `50888607828`, parity `50888607721`, private
  material `50888608583` and bundles `50888608426` started at this SHA.
  This is staging, not publication.

## 454. Portable host runtime test imports

Coordinator. The second candidate fixed the FIFO calls but macOS job
`157078698398` found five other errors: `Duration`, `Submitted`, `offer`,
`Started::current` and `ProcRoot::proc` are used only by the two Linux
cases. First repair for these unused items. In daemon tests `host_runtime/`
match those imports and helpers to the existing Linux condition. Keep all
portable tests on macOS, both procfs cases on Linux and warnings as errors.
Check fmt, focused tests and strict Clippy with and without the Linux items
on disposable Boat. Require actual macOS CI on the next candidate.

At `bf1d36be0c` Linux fmt and strict Clippy passed. `host_runtime` passed
seven tests, with two ignored. With just the portable items in the two
changed files, strict Clippy and five tests passed, with two ignored.
Repeating that simulation on `112085c2a8` reproduced all five diagnostics.
This is not a macOS run. Require the exact macOS job before publication.

## 455. Late Ready in the process fixture

Use /worker. On `112085c2a8` floor-first job `157078697944`,
`endings::slow::first_poll_rotates_once_then_holds_on_the_new_nonce`
failed at `fixture.rs:176`. One launch, fault at 2 s, Ready at 2.093 s,
no active root. First candidate job `156973876770` showed a similar
failure in `endings::codex_quiet_and_interrupt` (Ready at 5.298 s).
Compare 349, 352, 356 and 370. Distinguish the development fixture from
shipping late registration before proposing a correction.

First repair for this setup, **not** another hook budget repair. Start at
`squeal-daemon/tests/hook_process/history/start.rs` and both callers.
Own only `tests/hook_process/`. Send the cause and proposed paths before
editing. Preserve real cold-entry coverage, limits and all checks. No
extra attempt, longer deadline, sleep, skip, workflow or runtime changes.
Prove deterministically what happens on both sides of late Ready, and
that the intended assertions run on both Node orders. Check fmt and
strict Clippy. If the problem is outside the fixture or needs weaker
coverage, stop and report instead. No benchmark change.

## Candidate 2 evidence in progress

The four archive and descriptor pairs from `50888608426` passed the package
verifier. Two independent readers checked the Linux x64 package against
the staged release. The archive's SHA-256 is
`f7fa2721234c9412a54ac98c8bc1456d4e72b44c11e9306df5a2243cf2e0e463`.
Private material passed. The Rust workflow failed only on macOS (454).
Parity failed only on the floor-first hook process job (455). Neither
failure has been waived.

433 (`e2a41565`) confirmed that stable Claude Code can have an idle waiter
even immediately after SessionStart. The installer refused the switch
without changing the hooks or version. Tell users to close all interactive
stable sessions before upgrading, not merely to finish the current turn.

### 455 scope after tracing the failure

In both CI logs the socket existed before the hook deadline and answered
Starting after it. Neither run showed an active root at Ready. The nonce
and quiet assertions never ran. The shipping client already has D16's
bounded intent for this cut. The development hook lacks it.

Allow the development binary's `hook/{engine.rs,provider/native.rs}` to use
the existing D16 request, and the fixture's `hook_process.rs` entry point.
No change to the shipping client or daemon. Only a pristine empty start
can use this alternative proof: a timely acknowledged handoff to the
same server, no consumer or vote, eventual active registration and actual
first edit. Retain the normal join and completion proof, and reject
watchdog, uncertain submission, replacement and expired calls. Exercise
both the held launch before bind and a delayed Ready after bind.

## 456. Released-daemon cleanup

Use /researcher. CI `50888608467` at `112085c2a8` failed only Node 22
shard 1 (job `157078702468`) and the resulting summary. The released
0.1.32 daemon, current hook, then 0.1.31 hook test at
`test/daemon/handover.test.ts:66` reported a ten-second `afterEach`
timeout at `step-down-helpers.ts:43`. Distinguish a failed handover,
stop request, delayed exit, reaping and an unclear timeout. Compare the
stable sources. Reproduce the exact test on isolated Boat with both real
historical commits present on both Nodes. Do not count skips. Check
actual process identity and exit. Send the first distinction promptly.
No product, test, settings, timeout, workflow or benchmark changes.
Recommend a narrow repair only if demonstrated. Commit only sanitized
`research/beta-7-handover.md`. A passing repeat is not a CI waiver.

## Candidate 2 disposition

[Independent review](../reviews/beta-7-r2.md): **FAIL** `112085c2a8`.
The reviewer confirmed the macOS compilation blocker (454). Both Ubuntu
jobs passed. Do not waive the other two red checks. The floor-first
startup failure (455) preceded the nonce assertions. The Node 22 failure
(456) was in cleanup, not a reported handover assertion failure. Require
both on the new SHA, along with the other checks and a fresh review.

On the exact Linux x64 package the reviewer verified the original stable
writer refusal on both switch routes. On both Nodes a killed daemon's
interrupted test ran once more at the same key after explicit restart,
settled, and did not run again on a second restart. Both restart paths
delivered the failure once at the next batch. Only the delayed wake falls
under 40230. Keep 398 first after publication.

In 433's first successful upgrade from an attended stable session, ending
the session allowed the installer to proceed. The original source failure
and an independently passing new file were both current on the remote.
Shell rollback with the deleted linked checkout released the guests.
Stable acquired a guest and listed remotely but reused native results
for identical inputs. The 1 then 0 waits are not proof of fresh execution.
Require new inputs and a new stable run after rollback.

For 455 the only additional seams are in development builds: expose the
existing `serve_layout` after-bind hold to the inherited scratch server,
use a private FIFO in `squeal-dev`, and expose `ensure_inner` with its
handoff point rather than simulating a probe result. Keep the wrappers
behind `dev-harness`. Do not change the shipping launch or service logic.

### 456 disposition

[The cleanup investigation](../research/beta-7-handover.md) documents
nine executions per Node: five alone, three beside nine other files and
one constrained to two CPUs. All 18 passed. The report's initial count of
28 did not match its table. The CI timeout was in teardown, with no
handover assertion failure reported. The helper discards stop errors and
checks for PID existence, so the timing does not establish a cause. The
9.16 s exit was in a different case. No test or timeout change for this
candidate. Require a green exact run. If it recurs, capture the stop reply,
process identity and exit separately before deciding on a repair.

### 455 disposition

`472d21097c` integrated through `8a66b118a8`. With the development daemon
held after bind, both previously failing cases and the new delayed Ready
case failed on both Node orders when only the development hook changes
were removed. Both selectors and the four deadline controls passed with
the change. Only pristine startup accepts a timely, silent handoff, not
a late completion. The race where the daemon answers Ready rather than
accepting intent has no dedicated process test. Shipping code is unchanged.

The isolated process runs passed 93/97 per order before installing the
repository dependencies. After frozen install all five analysis cases
passed per order, including the four that needed those dependencies.
Strict development Clippy passed. Without development features, the CLI
and daemon library built. Standalone daemon library Clippy without those
features reported the same two unused items in `registration/handle.rs`
as at `112085c2a8`.

## Candidate 3 checks

The local preflight at `8a66b118a8` passed frozen install, build and drift
checks, stable plugin comparison, lint, typecheck, Rust fmt, strict Clippy
with the development harness, CLI build, host runtime (7 passed, 2 ignored)
and four fixture units. Both Node orders passed seven cold process cases
and all 19 key and version tests. This is not a CI or release verdict.
Hold for 457. Repeat changed checks after any repair. Use Astra for new
workers, including review (operator, 2026-12-21).

432: independently review the dispatched SHA against both failures and
the complete delta from candidate 2. Require real macOS and Linux checks,
unchanged cold-start coverage and the original hook deadlines. Record
`reviews/beta-7-r3.md`. 433: verify the exact installer and package. Repeat
the failed cases including stable-served guest loss before a new test and
fresh inputs after rollback. Record `research/beta-7-package-r3.md`.
Repeat paired measurements for a changed performance path, not for changes
only to tests, documentation and development harnesses.

## 457. Guest loss just before an edit

Use /worker. Candidate 2, 433 p2-kill: after stable served the linked root,
kill the first guest after native listing but before mixed edits. A healthy
spare is available. The provider saw 317 wakes of the dead guest, no
release or acquisition until daemon stop. No verdict. The sibling worked.
Compare the post-edit loss, transient disconnect, permanent outage and
original stable policy. Trace `machine_share/acquire.rs`, the loss path
and pool rest. Distinguish provider-declared absence from failed SSH and
successful wake. Send the first divergence, ownership and proposed repair
before editing. No policy change. Own `squeal-remote` and its focused tests
only. Ask before crossing. This is the first investigation of this failure.

Require a deterministic red then green across both Node orders if a repair
is indicated. Preserve lease fencing, backoff, `whenLost: not-run`, no
local fallback, no premature guest release and no duplicate verdict.
433 owns installed repeats. No existing guest, provider or host access.
Coordinator owns `@hooks` and `@scheduler` if product paths change.

### 457 decision: keep the retry timer, not a new pool policy

The provider returned success with no new target on every wake. The
first successful connection binds the pool, not the first list or edit
(026 D20.3–6). Loss before that connection calls for release, rest and
another attempt under D21.3. After binding, this provider did not declare
the machine gone. Do not treat a refused SSH connection as permission to
replace it. The suspect behavior is 317 wakes over about 325 seconds.

First repair, `5a64d1d1`. A completed discovery that could not plan remotely
can trigger a host restart and discard the lane's failure count, outage
start and reconnect timer. Allow only `squeal-engine/src/assembly/` files
`scan.rs`, `drive.rs`, `remote/discover.rs` and focused tests under
`tests/assembly/remote/routing`. Use the current structured reply, not
message text or previous status. Preserve the lane, show the problem,
never publish a partial list. Preserve timeout, malformed reply, reload,
edit and outstanding run fences. No provider or explicit request changes.

Prove the first two delays (30 s then 60 s), stable outage start, edit
while down, explicit request behavior and automatic same-target recovery
on both Node orders. 433 separates first-connect loss from loss after
binding and counts wakes before any manual intervention. Pair 435 again
at the new SHA if the engine changes.

### 457 focused evidence

The new test at `369405599d` starts from a published lookup-only inventory.
An edit breaks the remote `testFiles` call. With the old engine the outage
start moved forward by one second on the next poll on both Node orders.
With the repair, the bound lane kept its outage start. The simulated guest
was still offline at 30 s. It recovered at 90 s without a second edit.
The engine accepted one result from that guest and released it on exit.
A separate low-level `reach_now` control is not proof of a CLI override.

The adapter survives a current structured `not-planned` reply only when
no run or restart requires retirement. The engine discards the incomplete
scan, marks the problem and reconciles. Timeout and malformed replies
still take the ordinary error path. This does not change the provider's
answer or authorize a different pool.

Combined preflight on an isolated copy of the third candidate tree passed
frozen install, build and drift, retained plugins, lint (three warnings,
two informational messages), typecheck, Rust fmt, strict development
Clippy and CLI build. Seven host runtime cases passed (two ignored) and
four startup units passed. Both Node orders passed 11 routing cases,
seven hook process cases and 19 key and version tests. These are focused
checks. Require exact CI, independent review and installed recovery.

## Candidate 3 (2026-12-21)

`cand/0.2.0-beta.7-r3` at `529546820ab91b362ce43aed4ea965ea0bfafab0`
matches the checked tree. It includes the second verdict, 454, 455 and
457. No 456 change. The Rust and docs paths alone did not start root CI,
so the coordinator requested the workflow on this branch. Check actual
results, not the dispatch. Require 458 disposition before release.

## 458. Silent waiter without daemon replacement

Use /researcher. R2 installed 433 r11n: no earlier title verdict, remote
gated test running, attended Claude, overlapping waiter hooks allowed,
silent Stop with the title in this turn. Without any daemon restart, the
waiter exited silently just after gate release. The current failure was
reported once at the next batch. This is **not** decision 40230.

Trace the waiter and turn through delivery on the exact candidate. Check
012 CC3, 032 D15, 451, first versus earlier verdict, pending status,
consumer identity, overlapping waiter ownership and proof of no restart.
Check whether 457 affects it. Send the first distinction and recommend
a deterministic control, not a policy change. Use isolated local gated
fixtures on disposable Boat only. 433 owns OpenSSH and installed remote
repeats. Coordinate on driver fidelity. No product edits or real providers.
Commit only `research/beta-7-idle-first.md`. Report limits explicitly.

### Candidate 3 checks in progress

- 432: `c9a20493` reviews the exact candidate, including the latest
  remote discovery change and the distinction between 451 and 458.
- 435: `bcb0ad4e` owns the third paired run. TS and Rust both use
  `529546820ab91b362ce43aed4ea965ea0bfafab0`, default profile, 24 steps,
  three repetitions of `ref,wt-3,stress,load-50,size-l`. The earlier runs
  remain evidence for their own inputs only.
- 458: `24dcf5e9` compares local controls. 433 retains the installed
  two-worktree SSH case. No early verdict on the reason for the miss.

### Candidate 3 package and compilation

All four jobs in `50903736497` passed. The four archives and descriptors
verified at the pinned commit. Only `bin/squeal` changed in the payloads
from candidate 2. The installer matched. Linux x64 archive SHA-256:
`3538395c7e6c1ea567fc0a86ab52a0858f9257e2133072e6934fa4dcf7b043f9`.
433 `f1dc7089` repeats the installed checks, including the first failure
while idle and bound guest recovery. Both native hook process jobs passed.
Rust job `157130545629` failed on macOS. No publication.

## 459. Portable policy refusal fixture

Coordinator. Strict Clippy reached `squeal-policy/src/user/refusal_tests.rs`
and failed with E0425 on `rustix::fs::mknodat`. This is the second FIFO
repair after 444, third test portability correction counting 454. One
owner checked the whole workspace before this repair: this is the last
`mknodat` call. The `mkfifoat` cases are Linux-only. The policy unit test
cannot import the daemon's integration fixture without coupling two
separate test crates. Use the same `mkfifo -m 600` setup here, check the
file type and mode, and keep both no-writer paths and the five-second
bound. No product or workflow change. Check the Apple target as well as
running the refusal tests on Linux. Require actual macOS CI on the next
reviewed candidate.

## 460. Preserve an idle poll across a failed observation

Use /worker. Repair 458 (first attempt, R3 B2). On `529546820a` the sole
attended Stop waiter missed the first failure at the recorded key without
any daemon change. Poll got Unavailable, cancel got Conflict. Neither
identifies the cause. Start at `service/hooks/drive/idle.rs` and
`idle/wake.rs`. Instrument a disposable build to isolate the refusal.
Send the failing cut and proposed ownership before product edits.
Own daemon idle drive and focused regressions. Ask before crossing.

Only a proven transient failure before an offer or any effect may defer
on the same wait. Preserve lock, owner, registration, consumer, turn,
policy, key, cancellation, deadline and vote fences. No general retry,
new work, recovery after replacement (398), or changed wire contract.
Prove deterministic red then green. On both Node orders cover a first
failure and a prior pass, overlapping roots, one wake with the actual
failure, no further batch replay, no sibling notice. Include movement,
expiration and uncertain-delivery controls. Coordinator owns installed
confirmation and paired measurements. No real provider or host access.

### Candidate 3 findings and local repairs

- B1: both Ubuntu Rust jobs passed. In `2561719242`, all seven refusal
  tests passed on Linux, as did fmt and strict Clippy for `squeal-policy`.
  Cross-checking that crate with Clippy for `aarch64-apple-darwin` gave
  E0425 on the original test and passed with the portable FIFO.
  This is not a macOS runtime test.
- B2: on the exact package, Node 26, the local two-root run `f326b` had
  one Stop waiter for the affected root. Its poll got Unavailable, then
  cancellation got Conflict. It exited silently 422 ms after the gate
  opened. Same daemon, consumer and owed key. The failure reached the
  next batch. The first remote run woke at 292 ms, the prior-pass control
  at 281 ms. Neither clears the local miss. `381a2c07` owns 460; 398
  remains separate. No waiver for this case.

## 461. First idle request alongside Stop

Use /worker. Separate R3 B2 schedule, 433 `r11n2`. The only observed Stop
waiter exited silently in 8 ms, 38 ms **before** Stop finished. The first
failure remained owed until the next batch. Unlike 460 there was no known
parked wait. Pin the actual first admission of an attended waiter during
a same-turn End write. Check `service/hooks/native.rs`, `receipts/waits.rs`
and the per-session lock. Distinguish no call, rejected call, and a lost
reply. Do not infer the specific refusal from timing alone.

Own dedicated daemon admission tests. Send the first deterministic red
and a proposed repair before product edits. Leave 460's idle drive, guard
and poll tests alone. Keep exclusion during writes, same pins, key,
turn, deadline, cancellation, single waiter and once-only delivery. No
replaying Admit, retrying an uncertain effect, or relaxing quiescence.
Prove exit 2 with the failure once, no duplicate, sibling quiet, on both
Node orders. Test changed consumer, prompt, cancellation and deadline.
No host access. 433 owns SSH. Coordinator owns installed repeat and
paired measurements. First attempt on this schedule.

### 434 authorization and 460 repair boundary (2026-12-21)

The operator approved **one isolated Proxmox guest at a time** for the
corrected beta.7 candidate (44164). Wait for its verified package. Use
configured access only, isolated settings and a throwaway clone. Confirm
cleanup of the guest and task-owned state. No changes to existing guests,
leases, projects, accounts, credentials or host settings. No Agent37 or
managed fault injection. The earlier failed candidates are not targets.

For 460, instrumentation on the third candidate caught a specific failure:
the waiter claimed its slot, then test evidence changed during the fresh
read. The consumer pin was still current. No machine poll, offer or vote
had happened under that claim. Allow `drive/idle/wake.rs` to discard this
unoffered draft on a successful comparison proving movement. Only the live
Claude waiter may take this path. Recheck the original policy, pins and
budget. Abandon the reservation before deferring the same wait. No replay
on I/O error, refused admission or uncertain submission. Keep the 461
first-request case separate.

### Candidate 3 checks at cutoff

Rust parity `50903736397` passed all six jobs. Each Node order passed 97
hook processes, including both formerly red cases, both delayed Ready
controls and both expiry controls. Both routing backoff tests ran and
passed in each 197-case engine run. The first benchmark pair on the
same SHA completed 24 steps each, all four break and repair pairs, and
500/500 current on the broad check. These are not final measurements.
[458](../research/beta-7-idle-first.md) confirmed the same-owner miss.

## 462. Staged recount timeout

Coordinator. Root CI `50903939519` failed on Node 22 shard 4, job
`157131236788`, and consequently its summary. The other five shards
passed, including all seven handover tests on shard 1 (456). Node 24 and
26 passed. `test/code/pass/staged.test.ts:157` timed out at 5,022 ms
against 5,000 ms, with no reported state comparison failure. A transaction
in `countMissing` also saw a closed database. The test runs an asynchronous
recount while another reader inspects the states. `test/code/helpers.ts`
closes both stores after each case. Cleanup racing an unfinished pass
would explain the second error, but the log does not prove that order.

No change since stable to `test/code`, `src/core/code`, `src/core/store`,
Vitest configuration or the lockfile. On disposable Boat with the exact
candidate sources and frozen install, `pnpm exec vitest run
test/code/pass/staged.test.ts --reporter=verbose` passed 5/5 on 22.19.0
and 5/5 on 26.13.0. The case took 2,341 and 2,475 ms respectively. Do
not change the timeout or treat these runs as a waiver. Require a green
full CI run on the next candidate. If it recurs, trace recount and close
ordering before proposing a correction.

### Candidate 3 disposition

[FAIL](../reviews/beta-7-r3.md) on `529546820ab91b362ce43aed4ea965ea0bfafab0`.
Review `6a9db21e09` is in the repair branch. Do not publish this commit.
B1 needs real macOS confirmation of 459. B2 needs both 460 and 461.
The staged recount CI failure (462) is independent.

For 461 a real first Admit was Busy while Fast End held a same-turn
write. That reproduces a failure, not necessarily the exact untraced
8 ms exit. Use the parked Slow precedent (156) for an inert token only
on a stamped live Claude main Wait with matching generation. Preserve
the original durable epoch and compare again before first use. Never
project, trim or claim during a write. Only a still-parked token may
rotate on Busy. Preserve one owner, original budget, prompt and engine
fences through encoding. Cancel any unexposed token at failure. The
client sleeps, never the server. Test a quiescent immediate wake, both
writer orders, cancellation, expiry, advance and uncertain writes.

Installed 433: with a previously connected guest down, three wakes of
the same target at about 30, 91 and 123 seconds replaced the previous
317 wakes. SSH returned at 75 seconds. Vitest and node:test resumed
without a command or lease change. With the first connection already
down, the daemon released that guest immediately, waited 60.014 seconds
and took a spare. Both cases delivered the failure before a named wait,
then the repair once. The absent-root rollback released both guests.
New stable inputs ran remotely, failed and then passed.

### First paired run, 435

[The run on f5d84456cf](../../../../bench/results/2026-12-21-ts-f5d84456cfeb-vs-rust-f5d84456cfeb-default-AMD-EPYC/INCOMPLETE.md)
failed at 21:57 UTC. All 24 non-stress legs passed. In the first TS
stress leg all six broad edits timed out after 300 seconds. Five daemons
exited on idle before measurement. No wrong verdict was seen. Rust stress
never started. This repeats a stable TS failure, not a Rust pass or a
waiver. The largest Rust hook took 1.43 seconds in `size-l`. Record
pending results against their actual commits.

## 463. Silent Stop leaves no idle record

Use /researcher. The linked local 458 fixture twice observed a different
failure: Stop and StopSlow silent, waiter still pending, durable turn still
in-turn without title at release and afterwards. Cases `tr4` on instrumented
candidate 3 and `p22green` with 460. Inspect Fast End and competing Slow or
Idle calls. Verify the driver really dispatched a valid Stop, with the
right registration, key, work still running and owner. Capture the Fast
reply and commit outcome separately. Compare the exact package with
stable on disposable Boat. Report a counterexample promptly, including
whether 460 or 461 addresses it. Do not count unarmed trials as a pass.
No product changes. Commit only `research/beta-7-silent-end.md`.

## Candidate 4 checks

432: use /reviewer. Check the exact SHA against all three verdicts, including
459 on macOS and the two 458 schedules separately. Challenge durable
prior, pin, deadline and cancellation on the joined implementation. Exercise
first and prior failure on both Node versions with an installed package,
including overlapping Stop hooks. Require a saved turn and exactly one wake.
Check 463 and 464 separately: preserve a genuine lifecycle refusal but
not a collision between requester reads. For 466 distinguish the stale
holder from a same-turn duplicate at failed output. Check 467's treatment
of the first list, dormant work and a known change against a saved ledger.
Commit `reviews/beta-7-r4.md` only.

433: use /worker. Repeat the installed SSH matrix, including admission
before End, a first and prior failure, guest loss on both sides of binding,
and fresh remote verdicts after rollback. Include both the sole Stop
waiter and the stable-served case with a SessionStart waiter still holding
the lock. After an ordinary stop with a live sibling, prove the changed
source against the saved hash and the automatic verdict before a named
wait. Check a previously seen failing key and a new one. Do not equate
no reported failures with completion. Commit `research/beta-7-package-r4.md`.
434: use /worker. Only on separate explicit dispatch under 44164.

435: use /worker. The daemon changed. Use the same paired inputs, profile,
steps and repetitions on the new SHA. Split the five cells into `ref,stress`
and `size-l,wt-3,load-50` so Rust runs first in stress without changing the
harness. Each cell runs once per schedule, both legs on the same machine.
Keep both reports even if incomplete. No retry or timeout changes.

### 460 first repair and 463 handoff

`cdeaf1621f` joined as `7ab1a664d3`. With the original recheck, changing
the shared consumer-generation row while preserving the waiter's own pin
caused Poll Unavailable on both Node orders. All 53 daemon idle cases
passed per order after repair, including six movement tests. The debug
CLI woke once in each of four armed first and prior controls. Separate
debug runs `tr4` and `p22green` stayed in-turn until the next batch.
They do not prove an installed regression or a successful Stop. `fb83b165`
owns the installed check, including the Fast response.

## 464. Concurrent Slow and Fast admission

**Third correction, before edits.** 263 (`37d27a9623`) serialized live
requester binds. 311 (`9911d55c2c`) included live Admit prior comparisons.
463 caught a stamped Fast Admit returning Busy before End while Slow
was outstanding, with the original waiter still pending. The initial
trace changed startup timing. Prove the race independently, not by
attributing all silent exits to this window.

One owner can cover this class. `Owner::live_requester` already serializes
the other two reads. The early live `direct_slow` route bypasses the common
prior comparison. Its turn snapshot is the last live engine requester
read using `exclusive` directly. 463 and the coordinator checked the
other sites: history, private and JS entry take different routes, and
observation recording and lifecycle changes can write. Do not put these
under a general wait or move a writer into the reader queue. A fourth
correction to this mechanism requires the human.

Use /worker. On candidate 3 own only daemon `service/hooks/drive/slow/admission.rs`
and `tests/service/pin_entry.rs` (new child tests allowed). Gate the live
Slow stamp read after bind before SQL, race Fast Admit with its Expected
stamp and reverse the order. Reproduce Busy before product edits. Route
only that read through the same owner. Keep RecordWait, effects and work
outside. Require original deadlines, cancellation, stale pin and real
mutation refusals, one durable End and a saved running key. No retry or
new lock. Both Node orders: pin entry, Slow and `endings::slow::`. Do not
touch 461 files. Coordinator owns joint checks and measurements.

### Additional 433 controls

On candidate 2, the stable-served case `r11s` had a SessionStart waiter
still running when Stop launched its waiter. Both exited before release.
The stable control's older waiter stayed and delivered the failure. Keep
both waiters observable. Confirm the lock winner, admission, poll and
vote in addition to the owed key. Do not equate this with the sole Stop
waiter's refusal without tracing the winning waiter.

For `r12` record separately whether `squeal stop` replaced the whole
daemon or only one worktree engine while a sibling kept the process
alive. Candidate 3 saw the latter. It delivered the failure at the next
batch, not an idle wake. Do not infer an exception for an unchanged
owner. Include both explicit stop cases in 398's recovery checks.

### Decision on the TypeScript stress baseline

On 2026-12-21 the operator chose **“Accept TS timeout only”** (45436).
For the opt-in beta.7 only, disclose the TS control's known 300-second
broad-edit timeout under 100% CPU on four cores with six worktrees and
the consequent idle exits. Preserve the failed scorecard. No change to
the harness or the release criteria for Rust, any other correctness
failure, CI or independent review. This is separate from 40230. Measure
Rust first in stress, and keep unmeasured legs separate from passes.

### 461 first repair

The four commits through `90cfe4950d` joined through `3b5cbed08a`.
The admitted waiter now keeps the original news deadline through a Busy
rotation. A checked-out machine can return under a same-turn write, but
not after cancellation. All 23 focused controls passed. On each Node
order, both attended service cases and the saved-key hook process case
passed. The socket case proved a real guarded End saved the running key,
the correct waiter exited 2 with exactly one failure, the other root
remained waiting and the next batch was silent. Rust fmt and strict
Clippy passed. This does not identify the original untraced refusal,
cover a history-to-engine transfer or resolve the separate lifecycle
collision in 463. Repeat on the joined package.

## 465. Stopped edit on a linked remote root

Use /researcher. Read [433 R2](../research/beta-7-package-r2.md#edit-while-the-native-daemon-is-stopped),
362, 416, 032 D15 (16784, 26902) and 011 C4. In four of six tests a
warm A stopped while B remained live. A's first edit appeared in revision
3, but the affected test had no work queued. This is not a stable startup
edit. 433 owns the installed R3 reproduction and ledger capture. Audit
candidate 3 from the restored ledger through remote planning and first
Inventory. Start at engine `tests/assembly/ignored_seed.rs`. Find the
smallest distinguishing condition, with a focused disposable control if
needed. Include 457 and mixed runners. Report whether the evidence proves
owed work, where it could be lost, and a deterministic check. Do not infer
a saved ledger from hook text or propose running every miss. Own only
`research/beta-7-stopped-edit.md`. Send early evidence. No product edits.

## 466. Handoff on a turn change

Use /worker. Installed R3 `r11s`: SessionStart waiter pinned to turn 0,
four Pending polls. A batch opened turn 1. The Stop waiter lost the lock
at 14.307 s. Old Poll and Cancel returned Conflict, exit 0 at 14.316.
Silent Stop saved the running key at turn 1, but only the next batch told
the failure. No restart. Stable wakes. See 012 CC3, 011 C9, 032 D15,
`waiter_lock/NOTES.md`, 398 and the [R2 control](../research/beta-7-package-r2.md).

First correction to overlapping **client lock** admission. 461 is a
separate refusal after winning the lock. Own CLI `hook/provider.rs` Wait
entry and dedicated daemon `tests/hook_process/endings/claude` tests.
Force that interleaving on R3. Send red and design before product edits.
Consider a bounded handoff before the new request's first admission.
Keep one lock holder and one live waiter, original clock, cancellation,
exact pins, no following a replacement, no repeated admission or replay
on uncertainty. Check duplicate same-turn entry, loss around output,
departure, changed generation, expiry, prompt, sibling and linked root.
Both Node orders: real gated failure once, stderr and exit 2, no duplicate.
No wire, daemon or deadline changes. Ask before crossing. Coordinator
owns joined checks and paired measurements.

### 466 test and safety constraints

Use the shipping CLI tests under `squeal-cli/tests/daemon/restart` instead
of the dev provider. A held lock alone identifies neither the turn nor
an obsolete holder. As 464 pointed out, a same-turn holder can refuse
output and release the lock without consuming the failure. Do not retry
that notification automatically from a losing contender. Check a third
contender, an outstanding receipt after lock release and a further turn
change. A non-launching check cannot use an ensure-live route.

## 467. Keep the edit through a provisional listing

R3 reproduced 465 without guest loss. After stop the saved revision 2
hash matched the previous pass. Revision 3 recorded the changed source
on start. Both runners returned. At 60 s the selected test still had
only the stale pass, no queue, no adoption and no run. This violates
16784. The installed probes alone do not prove which listing came first.

**Before edits.** Count conservatively as the third dormant edit
correction after `cfe40d933b` (wake evidence) and `e97409ff4e`
(tentative listing, never execute). The planner already owns consumption:
`publish` skips scheduling on a tentative list but clears the changes.
Keep the proof until a list that can actually decide hit or miss. One
owner should suffice for either bind order, repeated provisional lists
and missed or incomplete listings. No second queue, forced wake or
broader rule for 416. Escalate if a different mechanism needs repair.

Use /worker on R3. Own engine `assembly/plan.rs` and a dedicated
`tests/assembly/remote/routing` fixture plus its declaration. Gate the
wait-stack bind either side of tentative Inventory acknowledgement. Use a
saved ledger, changed source, remote keys and `lookup-only`. Send red and
proposed edit first. Check trusted hits, unchanged and unrelated misses,
first seed, a later edit, group and routing policy, no premature run,
exactly one affected verdict. Audit `remote_gate`'s other clear but ask
before crossing. Both Node orders, focused routing and seed tests, fmt,
strict Clippy. Coordinator owns joined and installed checks and benchmark.

### 464 and 465 evidence

In 464, all eight gated races returned Busy on candidate 3. Routing only
the live Slow stamp read through `live_requester` fixed them. With Node
22.19.0 and 26.13.0 in each order, 85 Slow library tests and five Slow
hook-process tests passed. The paired cases required one End, the saved
running key and delivery to the original waiter. Joined `c7694c3249` and
`dc62fccca3` through `92f3b808ba`. This does not resolve lock contention
before the first call (466).

In 465, the installed failure also occurred with a new input (key
`254fcef64a9b63d9`) that had never run. The two observed misses cannot
both be explained by failed adoption of an old hit. The final state does
not prove the provisional list was acknowledged before binding. Compare
the two orders in 467. Also control the separate `remote_gate` clear on
a clean return to HEAD: evidence for planning is not a request to wake.

### 466 and 467 repair scope after reproduction

466 reproduced the lock loss in the shipping CLI on each Node order.
The old waiter still held the lock for turn 0 while the new Stop waiter
exited. The failure was held at the exact saved key on turn 1.
A blind retry could speak twice after rejected output. A request file
checked only at release can miss the gap between that check and unlock.
Test a single notice under the original lock, only for a confirmed
Conflict on a pending poll. No grant on ordinary process exit, uncertain
reply or vote. Keep the marker empty. The private lock helper may manage
notice identity, one-use consumption and cleanup. The caller owns pins,
the entry clock and cancellation. Only the adjacent turn on the same
live registration may qualify. Every new holder must invalidate any old
notice before admission. No wire change or service-side wait.

467 reproduced both loss sites in [465](../research/beta-7-stopped-edit.md).
On both orders a dirty source ran when binding came first. Binding during
or after a tentative acknowledgement lost it. A clean revert against a
saved ledger could be lost even without listing. Keep `changed` until
real publication. Allow `assembly/writer.rs` and `assembly/remote/mod.rs`
to track a separate wake hint for new paths until the remote gate checks
it. A stored path required by the planner must not start another walk on
a quiet reconciliation. Keep the existing initial Git check, waiting and
routing policy. No changes to baseline selection or test expectations.

### 467 focused result

`a1cef2de3f` joined as `8f84d89396`. In each Node order, all 81 selected
routing, seed, owed-run and recovery cases passed, including seven new
provisional-list cases. They cover binding before, during and after the
write, a trusted hit, a clean revert, a first seed, an unchanged dirty
restart, an edit after seeding and a manual group. The planner consumes
changes on real publication. A separate flag records whether a new edit
should wake the remote. Neither a quiet reconciliation nor an unrelated
README edit woke it in the controls. Repeat 465 on the installed build.

### 433 installed candidate 3 and 466 focused result

[433 failed](../research/beta-7-package-r3.md). Besides 465's two missed
edits, one sole Stop waiter exited before Stop finished, and both waiters
exited on the traced overlap. No restart occurred in either case. In the
separate explicit stop of A, B kept the service alive. Only the first
trial had both a saved turn and a waiter through stop. Repeat with the
registration, lock and turn evidence together. Do not classify a missing
verdict as a delayed notification.

457 reduced automatic wakes on the bound guest to three in the outage
window. With service restored it recovered on that guest. A first connection
failure allowed another guest after 60 seconds. In the permanent outage,
waits gave no verdict. Stop reported cleanup failure although the provider
received release and both taken markers were gone. In the next installed
check record release status, lease state, sibling health and final shutdown.
Do not infer a leak or successful cleanup from the provider call alone.

466 `3653718cb2` joined as `f68d767f04`. Per Node version, five shipping
CLI tests and nine lock tests passed. Two contenders for the next turn
produced one wake. A same-turn contender stayed silent after rejected
output. An obsolete contender could not consume the next turn's notice.
Only a contended Stop may wait up to one second inside its original budget.
A matching claimant must win the original lock. The 32-byte notice can
remain beside a free marker until the next entry or departure.

Local combined build `4cee595766` also serializes 461's synthetic Stop
input with the existing JSON writer. The previous inline fixture matched
the private session-log rule. No allowlist or rule changes.

## Candidate 4 (2026-12-22, not a publication)

`cand/0.2.0-beta.7-r4` is `4cee5957666c2bfbbbd032e31bc1d684412871ca`.
It contains the third review, 459–461, 464, 466, 467 and the serialized
fixture. The installed third candidate did not pass. Do not reuse its
binary, CI or review as evidence for release.

The isolated joined check ran frozen install, build and plugin comparison,
lint, typecheck, Rust fmt and strict all-targets Clippy on the five selected
crates. Seven policy cases passed. On **each** of Node 22.19.0 and 26.13.0,
24 TypeScript cases passed across key format, version and staged recount.
The paired orders each passed 251 daemon library, 26 assembly, five
shipping waiter, eight lock, 30 invocation and 12 hook-process cases.
The staged tree had no validating Squeal daemon. These are focused results,
not full-suite CI.

- 432 `f28e058d`: independent review against all three previous verdicts,
  including installed local wake and interrupted-run controls.
- 435 `83981336`: default profile, 24 steps, three repetitions, TS and
  Rust both at the full candidate SHA above. `ref,stress` and
  `size-l,wt-3,load-50` in separate paired runs. The earlier comparisons
  remain attached to their own commits. Results pending.
- Exact CI `50920591304` (manual dispatch), Rust `50920564964`, parity
  `50920565138`, release bundles `50920565126` and private material
  `50920565178` started. Verify the four archive and descriptor pairs
  before sending the installed build to 432, 433 and 434.

### Candidate 4 checks

Release bundles `50920565126` and private material passed. The coordinator
verified the four archives and descriptors. Only `bin/squeal` changed
inside each package from candidate 3. Installed tests: 433 `4964000f`
(SSH), 434 `ec977489` (isolated Proxmox under 44164). Both Ubuntu Rust
jobs passed. macOS failed (468). Five parity jobs passed, including the
Node 26-first daemon job. Node 22-first failed (469). No release.

432 reproduced a delayed notification in the installed Linux build on
Node 22 and Node 26. Stopping A while B kept the same service alive replaced only A's
engine. The recorded test failed and the next batch reported it once,
not while idle. Decision 48304 on 2026-12-22 explicitly includes this case
for beta.7 only. The first 433 batch delivered the current failure once in
A and never in B. No exception for an uninterrupted session.
The first 433 check without a restart delivered one idle alert.

Full CI `50920591304` passed. The first 433 upgrade and rollback control
passed. On 434, Node 26.13.0 passed with a fresh and reused guest. On
22.19.0 the guest started, but the remote frozen install failed twice
before test listing. Zero runs is not a verdict. Both guests were removed.
No further managed actions. 470 investigates outside the managed environment.

## 468. Recorded store on macOS

Coordinator. Approved by the operator on 2026-12-22 (48304) as a fourth test
portability correction after 444, 454 and 459. Job `157187951118` passed
117 CLI unit cases and failed three in `squeal-cli/src/update/active/recorded.rs`.
432 reproduced all three on Linux with a symlink to the same temporary
directory where all four passed directly. The real caller verifies the
common directory first. The fixtures use the raw temporary path instead.

`d0a5d957a4`: in this test module alone, resolve the temporary root before
building any child paths, including the mismatched identity control.
Retain the deliberate file link, identity, live and closed store, and
no-sidecar checks. No change to production path handling, SQLite flags,
assertions or CI. Require both temporary path variants and macOS CI.

## 469. Retirement after Code submission

Use /worker. Diagnose parity job `157187951464` at `4cee595766`. Read
326 in [wave 10d](wave-10d-a.md) and its [review](../reviews/wave-10d-a.md).
`rust/crates/squeal-daemon/tests/registration/remote_retirement.rs:83`
timed out waiting for an active writer with zero queued jobs. The owner
and writer both timed out at their gates. The before-submission case passed.

Trace the actual queue, including jobs ahead of the gate. Compare both
Node orders and the previous candidate. Prove a timing cut, not just a
passing rerun. Send evidence before edits. If the test alone is at fault,
propose the first correction to this after-submission barrier in that file
only. Require the real Main result, accepted Code job, fence behind it,
blocked retirement, and one matching record after release. Preserve the
before-submission case. No relaxed assertions, timeout changes, production
or workflow edits. Stop for a product finding. Run both cases on both
orders and check formatting and strict Clippy. 432 challenges the plan.

## 470. Remote pnpm on Node 22

Use /researcher. Diagnose 434 on `4cee595766` using a disposable Boat only.
No managed provider, credentials, live install or existing guest access.
Read 026-22 and compare the Rust and TypeScript remote provider bootstrap
and package installation paths. Start at `providers/bootstrap/node.rs`.
The floor guest reported `MODULE_NOT_FOUND` for `pnpm/12.30.1/bin/pnpm.cjs`
after Corepack announced the download. The local floor PATH had a second
Node bin directory for pnpm, so its successful install is not a control.

In separate clean homes compare official 22.19.0 and 26.13.0 with the
fixture pin (12.30.1) and repository pin (12.15.0). Identify the resolved
launcher, package entry point and actual runtime. Compare the same pin
without a shim. Distinguish an upstream mismatch, unsupported input and
Squeal selecting a broken tool. Check cold and warm outcomes without
changing the required version. Send the first divergence, minimal
reproduction, contract, smallest regression check and ownership proposal.
Commit only sanitized `research/beta-7-remote-pnpm.md`. No product edits.

## 471. Keep the remote pnpm selection

Use /worker. Repair 470 on `4cee595766`, first correction. Read 026
[Wave 8](../../026-tiered-and-cloud-execution/tasks/wave-8.md), 029 D2,
032 D15, 440 and 434. The bundled Corepack writes a pnpm shim before
setup. That shim can replace a working manager and prevents 026-22 from
provisioning a missing one. In both `providers/bootstrap/node.rs` and
`providers/bootstrap/node.ts`, enable Yarn only. Own those files and
their `agent37/node.rs` and `agent37-node.test.ts` tests. No changes to
manager selection, existing shims, caches, paths, setup, matching-version
return, keys, builds, generated files or install retries. No guest access.

Prove red then green: exact arguments, no new pnpm or pnpx, existing
manager unchanged, Yarn, absent Corepack, setup, real frozen cold and
warm installs with both pins in 470. Both Node versions. Check the actual
JavaScript tree host. Require Rust and TypeScript agreement. Verify in
a disposable build that the retained stable trees are byte-identical.
Report any conflict before widening. The coordinator owns generated
bundles, installed proof and paired measurements.

### Scope of 471

Keep the 026-22 contract: a manager on PATH wins unmodified, otherwise
provision the project pin. In 470 the old bootstrap overwrote a working
link and shadowed a later PATH manager. Fix the source of the extra
executable, not the consumer. This applies to new bootstrap only. Do not
infer ownership of any prior shim. No Rust-only exception, stable release
change, migration, or switch to another package version. 432 challenged
this boundary. In particular a Rust manager-only fix misses the shipping
JavaScript install path. Verify one install attempt even on failure.

### Fourth review (2026-12-22)

[FAIL](../reviews/beta-7-r4.md). The reviewer passed 212 focused checks
per Node order and observed 15 armed installed cases. Twelve woke once.
Two worktree restarts and one process loss delivered the current failure
once on the next batch (48304). No other delay is accepted. Require fresh
review after 468, 469 and the managed [installation failure](../research/beta-7-managed.md).

469 delayed Code selection on the third and fourth candidates, both Node
orders. In each the gate overtook a queued complexity write. A gate signal
alone cannot free that writer. The first after-submission test correction
turns off unrelated complexity only there. It retains the real coverage
producer and requires positive gate entry. The reviewer challenged the
separate coverage path. Require queue depths zero, one and two, the real
Main result, blocked retirement and exactly one matching coverage result.

469 `2f26a77d2a` joined as `6ca17daea5`. With the delayed writer, each
Node order now shows only gate, coverage, fence, in that order. Without
instrumentation the two cases passed three times in each order (12/12).
Formatting and strict Clippy passed. Exact parity CI remains required.

471 is the D13 `rust-parity` row. Use one fake Corepack fixture under
`test/contracts/remote-bootstrap/` for the same fresh and existing PATH
cases in both implementations. The [real comparison](../research/beta-7-remote-pnpm.md)
failed with both pins on Node 22.19.0 with the old shim. Neither changing
pins nor retrying the dependency install fixes it. `remote.setup` still
runs before installation. It cannot assume a newly bootstrapped pnpm in
advance of that install, just as on Node 26. Document the boundary. Keep
the frozen 0.1.812 builds unchanged under 440. Require a byte comparison,
not just the same manifest version. No change to a user's existing shim.

471 `13efa08688` joined as `d5f68e5e9a`. The earlier bootstrap failed the
shared argument check and replaced the fixture's pnpm. Both Node orders
passed 46 TypeScript and 11 Rust checks after the change. The worker
compared the six emitted beta scripts to TypeScript and Rust. A build-time
version guard keeps the retained 0.1.812 files byte-identical. Cold and
warm installs through the tree host passed on both Node versions at both
pins. A custom manager's failure propagated once, with no second install.
This does not replace the managed check on the new package.

## Candidate 5 checks

Use the exact new stamp for every check. Do not carry forward a verdict
from candidate 4. The coordinator checks build drift, full CI, Rust,
parity, private material and all four release bundles. Decisions 40230,
48304 and 45436 apply only as written. Report other failures immediately.

- 432: use /reviewer. Check the four prior verdicts, including [candidate
  4](../reviews/beta-7-r4.md), 468 and 469 without weakened assertions,
  471 on the actual install path and all retained trees against 0.1.812.
  Repeat the installed interruption, overlap and restart controls. Commit
  only `reviews/beta-7-r5.md`.
- 435: use /worker. Repeat the two schedules in candidate 4 at the new SHA
  for both implementations. Report errors separately from timing. Own only
  the new results directories and trend entries.
- 433: use /worker. Repeat the installed SSH checks, including 457, 463,
  465, sole and competing waiters, outage and cleanup. Commit only
  `research/beta-7-package-r5.md`.
- 434: use /worker. Follow 44164. Start with Node 22.19.0 and the same
  pnpm 12.30.1 fixture as [candidate 4](../research/beta-7-managed.md).
  Verify cleanup before Node 26.13.0. Stop if blocked. Commit only
  `research/beta-7-managed-r5.md`.

## 472. Clone Stats at startup

Use /researcher. Candidate 4 `4cee595766` failed its first Rust stress leg
before the sessions. All six starts succeeded. During concurrent settle,
worktree 4 failed at `rust/shims/client/socket.mjs:116`. The next snapshot
showed the same daemon and six active registrations. Decision 45436 does
not cover this. Hold publication. The fifth candidate has the same bridge
and listener. Keep the failed scorecard.

Read 435, `bench/paired-start.mjs`, `bench/bridge.mjs`, the staged Stats
client and the daemon's observation path. Use the preserved evidence and
focused local fixture controls in disposable Boat to separate startup
contention, missing or rejected reply, parsing, timeout and daemon loss.
No benchmark rerun, harness change, larger budget, invented verdict or
product edit. If you need a diagnostic benchmark, propose it first. No
live daemon or provider access. Report the first proven failure, what the
artifacts cannot show, the smallest regression check and ownership before
proposing any change. Commit only `research/beta-7-stats.md`.

## 473. Busy during serial stop

Use /researcher. On candidate 3 `529546820a`, the first Rust `wt-3`
leg finished all three sessions but failed the middle `squeal stop`.
The three serial calls took 359, 74 and 265 ms and returned 0, 1 (Busy)
and 0. The clone process was still present 52 seconds later. The harness
did not reach its closed-store checks. This is a local workload, not the
remote outage in 433. No retry or waiver. Hold publication.

Read 435, `bench/paired-cell.mjs` and `bench/bridge.mjs`. Trace the CLI
and service paths at that SHA and at `23e138a1d6`. Distinguish a refused
read, unregister or shutdown, incomplete retirement and a legitimate
busy owner. Separate the recorded observations from inference. Reproduce
with focused shipping CLI or fixture tests on an isolated Boat. No live
projects, provider, benchmark rerun, harness or product edits. Never
repeat a mutation whose effect is unknown. Report evidence, regression
check and proposed ownership before extending scope. Commit only sanitized
`research/beta-7-serial-stop.md`.

### Local preflight and hold (2026-12-22)

`23e138a1d6adb8c8230b74ee718db4d9aeedc4d6` is a local checkpoint, not a
published build. Six generated beta launchers changed by four lines each.
The retained Codex, Codex runtime and Antigravity trees matched 0.1.812.
A clean second build on Boat passed frozen install, drift, lint, typecheck,
Rust fmt, strict Clippy for the five selected crates and CLI build. Seven
host runtime, four startup and seven policy cases passed. All four recorded
store tests passed with each of a direct and an aliased temp directory.

Each Node order passed 65 Vitest cases (24 key, version and recount, 41
remote) and 346 Rust cases (12 remote, 251 daemon, two retirement, 26
assembly, five waiter, eight lock, 30 invocation, 12 hook process). No
Squeal daemon was validating the staged tree. These focused checks do not
replace CI, macOS or installed tests. Hold for 472 and 473. Neither is
covered by the TypeScript stress decision. Preserve both failed legs.

### Disposition of the first startup evidence

[472](../research/beta-7-stats.md) confirmed that five aligned reads can
exceed the four slots for a single clone. Across the two Node versions,
37 of 200 simultaneous reads in groups of five got an explicit `Busy`.
Every other reply in that control was valid. The recorded error does not
distinguish that reply from a lost connection or a malformed response.
Do not describe the original call as a known refusal. Serializing only
the observer cannot exclude concurrent CLI probes. A group barrier would
change the workload. No new retries or scoring changes under 435. Require
a fresh startup and actual measured Rust stress, not just focused checks.

[Candidate 3](../../../bench/results/2026-12-21-ts-529546820ab9-vs-rust-529546820ab9-default-AMD-EPYC/INCOMPLETE.md)
finished 18 sessions with all 144 pushes correct. The second CLI stop
failed, after the 420-second idle sample. Neither the successful Stop
hooks nor the two successful CLI stops prove retirement. 473 remains open.

## 474. Stop during background expiry

Use /worker. Repair 473 on `23e138a1d6`. Both Node orders on this tree
and `529546820a` reproduced serial stop exits 0/1/0 with a held sibling
consumer cleanup. Unregister returned Busy and left the middle registration
active. The original trace is unknown. First correction, daemon only.

Start at `squeal-daemon/src/service/registry.rs` unregister admission.
Distinguish a supervisor expiry reservation in `hooks/{expiry,fence}.rs`.
Before mutation only, let the same active registration wait briefly for
that reservation, outside the map lock within the original deadline.
Revalidate identity and all fences. No other change to lifecycle exclusion,
foreground refusal, transport, CLI, timing budgets or cleanup. No retry of
any RPC. Check dead-root sweep behavior. Own these files, service notes
and focused service tests. Request any crossing or contract conflict first.

Require red then green: actual sibling cleanup blocks admission, release
permits 0/0/0 with all marks and clone exit. Test deadline, foreground
Busy, replacement, shutdown and failure. No leaked slot or identity
transfer. Run both Node orders, fmt, strict Clippy and 473's CLI control.
Coordinator owns `@hooks` and `@scheduler`, including `wt-3` and stress.

### 474 admission boundary

473 and 474 independently identified a second caller. The sweep holds
`checkouts.lock` during `retire_nonblocking`. It sends the same Unregister
as explicit stop. Keep fast refusal under the clone's `squeal/checkouts`
namespace, including `--at` there. Do not infer the caller from a timeout
or a file on disk. Elsewhere pin the active instance without marking it
used. Wait for this expiry only, at most one second within the original
deadline. Recheck all fences under the map lock before making any change.

432: check this exception, stale pins, a second reservation, shutdown and
failure during expiry. 435: keep normal concurrent startup and serial
stop. Report the first Rust stress startup and `wt-3` shutdown separately,
including stops, daemon exit and closed-store checks. No observer retry.

## 475. Owner failure at offline stop

Use /researcher. Check the [433 outage](../research/beta-7-package-r3.md#permanent-outage-and-teardown)
against `4cee595766` and `23e138a1d6`. Candidate 4 repeated exit 1 for
stop A. Both active, owner and cleanup errors zero before Unregister.
A listed ten unknown and SSH refused. Unregister returned `failed: true`,
`cleanupFailed: false`. B stayed active with its original registration.
One owner failure. Stop B returned 0. Both providers released, no held
leases, exits confirmed, edits stored and no verdict. Unlike 473, this
request was accepted.

Start at daemon `registration/mod.rs` drive and retire. Trace the remote
error contract through owner exit and CLI reporting. Check whether a
failed exit follows from an unreachable guest, or indicates lost work,
unsafe reuse, broken release or a parity regression. Identify what would
distinguish the cases in 433. Report early. Read source first. If needed,
use focused controls on an isolated Boat only. No live access, installed
matrix repeat, product or benchmark change. Commit only sanitized
`research/beta-7-offline-stop.md`.

### Two different stop failures (2026-12-22)

[473](../research/beta-7-serial-stop.md) reproduced refusal of the middle
Unregister at both commits on both Node versions. Even without blocking
a writer, a single pinned request as the sibling consumer disappeared got
Busy in all four controls. That registration stayed active. Do not infer
the original frame or a rate from those controls. 474 owns the repair.

[433 candidate 4](../research/beta-7-package-r4.md) completed 13 installed
scenarios. Rollback, automatic recovery on the same bound guest, both
stopped edits and all uninterrupted idle alerts worked. The worktree-only
restart delivered once at the next batch (48304). Total SSH loss produced
no verdict and an **accepted** A Unregister with an owner error. Both
providers released. No held lease or surviving daemon was observed at
exit. That is not proof of a successful stop. In candidate 5, capture
both worktrees' stop markers before and after each stop separately from
provider markers and registry metadata. Keep the primary teardown free
of hooks that could restart A. Check 475 before drawing conclusions.

### 474 focused result

Staged `ad0b822e32` from `dedd31ca42` on `23e138a1d6`. Both Node orders
reproduced the direct refusal before the change. Each passed all eight
new admission cases and eleven related cases with the repair. The direct
request succeeded once. The CLI controls returned 0/0/0 with three stop
marks and a free lifetime lock, including one middle request sent during
observed sibling cleanup on each Node version. Calls outside the window
are not evidence for the overlap. No RPC retries. Formatting, strict
Clippy and the CLI build passed. No Squeal daemon was validating the
staged tree. Require the joined checks and measured `wt-3` at the new
stamp. The separate offline stop in 475 is still open.

### 475 parity blocker

With both runner processes gone and a new edit, stable `ace84ed8f3`
returned 0 and left its stop mark. `23e138a1d6` returned 1 without a mark
on both Node versions. The first runner observed loss on the edit. The
second still held a channel with an earlier child exit. Its close passed
that error into retirement. This fixture explains a way to get the 433
symptoms, not the exact unrecorded cause in that installed run. Hold the
stamp for 476. Do not mask an error raised during shutdown.

## 476. Close after observed runner loss

Use /worker. Repair 475 on `ad0b822e32`. First correction. Under permanent
loss, an already lost runner left in a mixed inventory can make an otherwise
successful stop exit 1 without a mark. Never infer loss of every runner
from a single unavailable lane. Keep D15 and the [433 controls](../research/beta-7-package-r4.md).

Start in `squeal-remote/src/lane/sleep.rs` at shutdown. Distinguish prior
loss from a new failure during close. Preserve actual teardown, reaping,
deadlines, joins, local errors, release and lifecycle fences. No broad
error suppression, invented close reply, retries, CLI change or change to
outage recovery. Own the narrow remote teardown path, notes and focused
remote tests only. Send the proposed distinction and crossings first.

Require red then green: mixed and single runner, untouched and edited,
stop once, actual exit and mark, no verdict, all releases, no live lease
or owner. Preserve genuine failures at close and no proof of cleanup on
timeout. Run 475 controls, both Node orders, fmt and strict Clippy. Parent
owns 433, 434 and 435 including paired hooks and scheduler cells.

Check `connect/{pump,exit,channel}.rs` for proof of prior child exit.
Channel loss alone is not that proof. Do not parse messages or infer that
a guest is gone. Keep direct host close and shared-client contracts.
Check a rejected Close, loss on Close, timeouts and a local cleanup error.
Do not change provider failure policy or interpret a log as a release.

### 475 challenge to 476

[The control](../research/beta-7-offline-stop.md) also distinguishes a
rejected Close and a child exiting only on Close. Both must still fail.
A stalled loss callback can leave the original error visible after the
wait for completion times out. Require independent confirmation that the
same pump finished, not equality of two errors or a disconnected channel.
432 checks this boundary. In 433 also check legacy `daemon-stopped` marks,
provider exit codes and retained edits. A release request alone is not
evidence of success. Keep the failed runs and the uncertain attribution.

### 435 candidate 2: startup is not the broad edit

[The second pair](../../../../bench/results/2026-12-22-ts-112085c2a870-vs-rust-112085c2a870-default-AMD-EPYC/INCOMPLETE.md)
finished after the third. Both legs used `112085c2a870`. All 24 cells
outside stress completed with no wrong verdict or missed delivery. TS
and Rust scored 92/90 on ref, 63/86 on size-l, 86/92 on wt-3 and 78/90
on load-50. Rust PostToolBatch p95 on size-l was 872 ms against 240 ms.
No paired median dropped by 15 points.

The stress scorecard **failed**. Only the TS main worktree had started.
The 600-second startup checkpoint exited 3 without a verdict. Of 500
files, 200 finished, 200 were running and 100 were queued. Publication
came at 137 seconds and the first result at 404. The samples show work
continuing under load. They do not prove completion or isolate the cost
of a code change. No Rust stress leg ran. This is not the six-worktree
300-second broad edit in 45436. No new exception. Check startup in each
leg on the fifth candidate, without changing deadlines or rerunning the
failed schedule. Report it separately from edits and teardown.

### 476 focused result

Staged `af03e530a8` from `b68f658a16` on `ad0b822e32`. The [476
report](../research/beta-7-retire-exited-runner.md) stays with the 433
and 475 evidence. Both Node orders passed 29 focused checks each. In
18 fixed CLI cases, a confirmed earlier idle exit no longer prevented a
stop mark. Rejection or loss during Close still failed without a mark.
The two deliberate provider failures still returned 7 while stop returned
0. Check actual provider exits in 433. Do not infer success from the mark.
No Squeal verdict for Rust. Require joined checks and new installed proof.

### Candidate 5 dispatch (2026-12-22)

`cand/0.2.0-beta.7-r5` is `af03e530a81309ec097472d2398f80ad228f7e0d`.
The candidate includes the fourth verdict, 468, 469, 471 and its launchers,
474 and 476. No main, tag or installation change.

The joined Boat build passed frozen install, plugin rebuild with no drift,
retained tree comparison, lint, typecheck, shell syntax, Rust formatting
and strict all-targets Clippy on the five selected crates. On each Node
order, 65 Vitest cases and 394 Rust cases passed, including the 19 stop
admission and 29 runner retirement checks. Another 26 Rust checks passed,
including the real and aliased temporary directories. The staged tree had
no validating Squeal daemon. The sandbox was deleted.

- 432 `e65f2dd1` checks the exact stamp against the previous verdicts and
  the new repairs. Installed proof awaits verified archives.
- 435 `fbb1cc3e` uses the full SHA above for both TS and Rust. Default
  profile, 24 steps, three repetitions, separate paired `ref,stress` and
  `size-l,wt-3,load-50` schedules. Results pending.
- CI `50940606659`, Rust `50940606657`, Rust parity `50940606642`, private
  material `50940606782` and release bundles `50940606851` started on the
  exact stamp. Verify all four archive and descriptor pairs before 433
  and 434. No earlier installed run substitutes for this build.

### Candidate 5 installed inputs

Private material `50940606782` and release bundles `50940606851` passed.
The coordinator checked the workflow commit and branch, all four jobs,
all four descriptors, archive contents and the installer version. Compared
with candidate 4, only `bin/squeal` changed inside each payload. The
standalone runner host and installer matched. Linux x64 SHA-256:

- Archive `c9b5c029870a7c0e4b076c354fff2b5528c364532a8f5f821d5663244b92228c`
- Binary `edd26f0fab1a35fafb600ca00d0d09eaa27cd64254b5ab539e850b206a9bedb7`
- Runner host `ac1fd469510ab03e55109e90eb4f2c8f4f488ec23162e78d52889ee6390a2f58`

432 received those inputs. 433 `a37d6123` repeats the installed matrix,
including offline retirement. 434 `26e1a204` checks fresh and reused
managed execution under 44164, Node 22 first. Results pending.

### Candidate 5 Rust failure

Rust `50940606657` passed both Ubuntu jobs. On macOS, job `157255455927`
passed all four cases from 468, then reached CLI integration: 341 passed,
nine failed, three ignored. Publication blocked. No automatic retry of
CI or further portability correction under 48304. First determine which
failures have the same cause. Research only. Use `af03e530a8` and the
failed job, not the coordinator's source tree. No edits to that checkout,
workflow, product or shipped tests. Use only disposable, isolated Boat
fixtures for any focused controls. No full-suite run or managed access.

## 477. Named status on macOS

Use /researcher. Own only `research/beta-7-macos-status.md`. Inspect
`squeal-cli/tests/status_wait` and the real client and endpoint path.
All three boundary and three movement failures show empty calls and
`no-daemon`. The pace failure instead showed `timeout`, running. Check
relay routing, aliases, pipe and path limits, startup, polling budget
and the release barrier. Compare the exact test inputs with prior
results. Exercise focused real and aliased temporary directories in a
disposable fixture. Distinguish a missing relay from an actual bad
verdict. Identify the smallest discriminating checks and proposed seam
without loosening time or call assertions. Send early evidence and label
what Linux cannot establish. 478 owns the update failures.

## 478. Removed-root update on macOS

Use /researcher. Own only `research/beta-7-macos-update.md`. Inspect
`squeal-cli/tests/update/{removed,mod}.rs`. One test reached a prompt
and started a third root. The other saw no daemon at a named wait.
Identify the command and phase, including whether the CLI is native or
TypeScript. Compare fixture input, actual roots and retained state, PTY,
platform tools and process lifetimes. Use focused disposable controls
including the alias case as relevant. Distinguish a real update defect
from a failing test setup. No host install or live daemon. Keep refusal,
retirement and post-switch checks. Report early with proposed seam,
evidence and limits. 477 owns `status_wait`.

### Candidate 5 floor and CI failures

On `af03e530a8`, parity `50940606642` passed all six jobs. Full CI
`50940606659` failed on Node 22 shard 4 and its summary. The other five
shards and Nodes 24 and 26 passed. Job `157255457401` repeated 462:
5,021 ms at `staged.test.ts:157` and an unhandled rejection in
`countMissing` at `BEGIN IMMEDIATE` on a closed database. No state mismatch
reported. The code, store, test/code, Vitest config and lockfile still
match stable. Neither that nor a focused pass establishes the cause.

434 on Node 22.19.0 got past the fresh install. All seven files were
current with the expected failure, and complexity was 25. After 105 s
there was no lint state. The provider reported a config load error. No
second edit or Node 26 trial. Both stops returned 0 and the guest was
removed. Hold managed trials. Both investigations below use the exact
candidate in disposable Boat only. Diagnosis, not repair. No CI retry.

## 479. ESLint on the managed floor

Use /researcher. Own only `research/beta-7-floor-lint.md`. Use 434's
sanitized fixture inputs and actual packaged lint provider. Locate the
throw behind `eslint.config.mjs does not load: Cannot convert undefined or
null to object`. Distinguish ordinary ESLint, observed config loading,
project and provider dependency resolution, and host versus remote Node.
Compare the same lock and edits on both Nodes, with a direct CLI control
and an instrumented disposable copy if needed. Keep the fixture's managed
tests out of the run. Check the relationship to 439 and 471. Report a
minimal reproducer, limits and a proposed check. No real provider access.

## 480. Recount and store lifetime

Use /researcher. Own only `research/beta-7-recount.md`. Follow 462.
Compare the two failed jobs and the exact `test/code/pass/staged.test.ts`
inputs. Trace the reader, writer, switch, test timeout, store teardown and
rejection in a disposable copy under representative contention. Separate
observations from induced failures. Distinguish work that grows with the
fixture from timing, a reader race or a product error. Include both Nodes,
the recording path if relevant and the smallest discriminating test.
Retain all assertions about old and new states and coverage removal. No
timeout change, skipped observation or swallowed rejection.

### Candidate 5 macOS diagnosis

The four 468 controls passed. Decision 48304 covered that fixture only.
These findings require a new decision before another test portability
correction. Keep all checks and require real macOS CI on the next stamp.

- [477](../research/beta-7-macos-status.md): inherited nonblocking mode
  reproduced the six empty relay timelines. Make the accepted stream
  blocking, not the listener. The seventh failure used no relay. Its
  primer does not prove that the runner reached the gate. Measure entry,
  release, consumption and publication of the exact key outside the watched
  tree. Preserve the 1,950 ms release, 2,500 ms wait and 3 s outer bound.
- [478](../research/beta-7-macos-update.md): the restored TypeScript
  daemon needs the real Darwin watcher. Make just the pinned watcher
  resolvable from the checkout bundle, not a root development install.
  The other failure fits losing the last terminal read. Keep terminal
  input and the prompt barrier. Capture child stderr and exit separately,
  require the exact refusal and verify the roots and launcher did not change.

These are proposals, not evidence that the CLI would have returned a
correct result. A new missed verdict, different refusal or missing
registration needs its own diagnosis. [434](../research/beta-7-managed-r5.md)
remains blocked independently of these checks.

## 481. Bound the rename fixture

Coordinator. First correction to the staged recount fixture after 462 and
480. The 5 s limit fired before staging. Teardown closed the reader and
writer before the pending count could finish. Preserve the limit and the
[021-38 turn distinction](../../021-remote-store-and-execution/tasks/021-38-notes.md#decisions-the-spec-did-not-settle).
In `test/code/pass/staged.test.ts`, use four distinct blobs for the rename
case only. `countMissing` reads by blob. Staging still visits all 128 paths.
Keep both reads every turn, both OLD and NEW observations, the coverage
removal before the switch, the final exact set and the other four cases
unchanged. Check the exact file against the recorded controls on both
Nodes under contention. Require the next exact candidate to pass CI.
This is not a macOS portability repair or a change to any shipped code.

### 479 disposition

[The floor failure](../research/beta-7-floor-lint.md) also occurs in the
0.1.812 TypeScript provider. On Node 22.19.0, ESLint 9.39.1 accesses a
missing `require.cache` before importing the config. Both versions use
the local Node for lint. Remote pnpm and the guest did not cause this
reproduction. A different loader can produce a different finding under
the same v6 key. No loader, key or observation change in this repair.

The repository's ESLint 9.39.5 and 10.13.0 controls produced the correct
finding on both Nodes. They are separate fixtures. They do not turn the
failed 434 run into a pass. A managed positive control on a new build
would need to keep the 9.39.1 failure and its limits visible.

### 481 local check

`04180ed92b` differs from the contended control only by a comment and a
formatter line break. Both deliberately late removal and temporary stale
coverage after adoption still fail the test. On a fresh disposable Boat,
`pnpm install --frozen-lockfile`, lint (three unrelated warnings and two
infos) and typecheck passed. `pnpm exec vitest run test/code/pass/staged.test.ts
--reporter=verbose` passed 5/5 on 22.19.0 and 5/5 on 26.13.0. The rename
case took 78 and 79 ms. Sandbox deletion completed. The separate release
worktree had no Squeal daemon. No full CI result for this local commit.

## 482. Cold SessionStart without registration

Use /researcher. Own only `research/beta-7-cold-registration.md`. On
`af03e530a8` the installed 433 driver traced A and descendants before
SessionStart. Three cold starts (`r11np`, `r12`, Fast) returned 0 and
empty in about 2 s without an active A at the gate. The driver accepted
still-starting as listed. The untraced `r11n` and warm `r11s` worked.
Read D16, 356, 370 and 455. Find the first distinguishing event through
startup, intent acknowledgement, deadline, registration and first edit.
Compare fresh untraced and traced controls with a positive readiness
check and no manual startup. Use the same verified installed package on
disposable Boat only. No managed provider, host changes, live accounts,
full suite or product change. No need to repeat 433's delivery matrix.
Capture only sanitized times, outcomes and identity continuity. Report
any missed work after a timely handoff at once. Distinguish missing
proof from a product loss. No budget or eligibility changes.

### Candidate 5 disposition

[FAIL](../reviews/beta-7-r5.md) on `af03e530a81309ec097472d2398f80ad228f7e0d`.
Do not publish. The review `aa752d795a` is in the parent and the local
repair branch (`2587570c8b`). B1 requires the real Darwin watcher, B2 a
working blocking relay stream. The other two macOS failures still need
separate evidence. Keep all four conditions in the next macOS gate.
No fifth test portability repair under approval 48304.

[480](../research/beta-7-recount.md) reproduces the separate suite
failure under contention before the coverage change. 481 is local only.
[479](../research/beta-7-floor-lint.md) explains why local lint can fail on
both stable and native even when the managed install works. Preserve both
gates. 482 checks cold registration. Its input differs from the review's
two pre-edit waiter exits: those roots were already registered. Keep
433 and paired measurements open. No new candidate pushed.

### 472 recurrence on candidate 5

435 on `af03e530a8`, first Rust stress leg: wt0 settled 500/500 in
94.90 s. Six starts completed, but peer index 4 in concurrent settle
again reported `missing or invalid clone Stats` at `clone-socket.mjs:116`.
All six stops returned 0, the owner and children exited, and all three
integrity checks passed. No Rust sessions or TypeScript stress leg. All
six ref legs returned 0. Keep the failed scorecard. This is not 45436.

The bridge, socket shim and daemon socket sources match candidate 4.
[472](../research/beta-7-stats.md) and [432](../reviews/beta-7-r5.md#472474-admission-versus-disappearance)
show that five concurrent observers can receive Busy from the four-slot
listener. Neither failed benchmark retained the reply. Never turn an
unknown reply into Busy. Hold harness changes and any new measurement
until the operator decides. Do not retry the failed run.

### 482 disposition

[Eight ready starts](../research/beta-7-cold-registration.md) ran the
first edit at the right key, including all four acknowledged handoffs.
One traced start exited in 279 ms before any observed launch. Neither
that exit nor the three earlier long exits has an established cause.
Require the exact active registration, ready observation and listed title
key before testing delivery. Neither exit 0 nor absence of a particular
status message proves readiness. Retain the failed setups.

## 483. Joining a live clone before an outage

Use /researcher. Own only `research/beta-7-sibling-start.md`. In 433 on
`af03e530a8`, A was active. B's untraced attended SessionStart exited 0
empty in 94 ms. Status showed no B before loss. All guests were down
286 ms after that exit. B's edit, without Before, preceded registration
by 1,057 ms. PostToolBatch saw revision 0 with the edited hash. The
successful offline stops do not prove B was watching at the write.

Read 482, D15, D16 and 011 C9. Check the installed hook table, session
routing, concurrent waiter and registration when joining a healthy clone.
Use fresh isolated fixtures on one disposable Boat with the verified
package. No outage or 433 matrix repeat. Check actual registration before
editing, compare normal first edits with and without Before where applicable.
Separate the host's obligations, initial lookup-only baseline and eligible
miss. Compare stable if needed. Report any reproducible divergence or
lost edit immediately. No product, deadline, provider or access changes.

### 483 interim evidence

[Partial controls](../research/beta-7-sibling-start.md) distinguish the
first saved hash from daemon admission. In the 433 outage only the store
was checked before loss. The actual admission time is unknown. The
researcher stopped before completing the comparison. Keep the row open.

### 433 installed result on candidate 5

[Partial matrix](../research/beta-7-package-r5.md), Linux x64 Node
26.13.0. The stable waiter blocked upgrade until SessionEnd. Upgrade,
remote mixed results, rollback with a removed linked root and new stable
results all worked. Both stopped edits ran automatically. After binding,
recovery used the same guest. Before binding, a replacement followed the
rest period. During permanent loss the waits returned 3. Both stops
returned 0, left their own marks and freed both locks. Only A had a
bound guest. Its release returned 0. No result or lease was fabricated.

The sole and overlapping Stop cases each woke once. In the separate warm
A restart, the daemon kept serving B. A stored the current failure and
reported it once at the first subsequent tool batch, within 48304. The
warm prior case did not establish admission before Fast End. [432](../reviews/beta-7-r5.md)
observed that order locally for first and prior failures on both Node
versions. This is not a remote ordering proof. Three traced cold setups
failed before the required running key. Retain them and the [482](../research/beta-7-cold-registration.md)
controls separately. The offline sibling's initial admission is unknown
([483](../research/beta-7-sibling-start.md)). No release clearance.

### 435 final measurements on candidate 4

[Six reference legs passed](../../../bench/results/2026-12-21-ts-4cee5957666c-vs-rust-4cee5957666c-default-AMD-EPYC/INCOMPLETE.md).
The first Rust stress leg failed before any stress edits. Five stress
legs never started. On the [separate scheduler machine](../../../bench/results/2026-12-22-ts-4cee5957666c-vs-rust-4cee5957666c-default-AMD-EPYC/RESULT.md)
all 18 legs passed. The 30 sessions delivered all 240 expected break and
fix notifications. Scores (TS to Rust): `size-l` 59 to 84, `wt-3` 75 to
91, `load-50` 87 to 92. Rust status was faster, but PostToolBatch p95
was slower in all three cells. The longest Rust hook took 1,817 ms.
No 15-point score drop. This does not resolve 472 or measure candidate 5.

### 435 final measurements on candidate 5

[Six reference legs passed](../../../bench/results/2026-12-22-ts-af03e530a813-vs-rust-af03e530a813-default-AMD-EPYC/INCOMPLETE.md).
The first Rust stress leg failed at startup. No Rust stress session or
TypeScript stress leg ran. The failure lacks a recorded reply. It cannot
be classified as Busy or exempted under 45436.

[All 18 scheduler legs passed](../../../bench/results/2026-12-22-ts-af03e530a813-vs-rust-af03e530a813-default-AMD-EPYC-2/RESULTS.md).
All 30 broad edits settled current. All 240 break and recovery pushes
arrived. The nine Rust `wt-3` stops returned 0. Each repetition recorded
closure, an empty last sample, clean integrity checks and an offline
impact result covering 500 files. This is not proof of overlap with 474.

Scores (TS to Rust): `size-l` 65 to 85, `wt-3` 75 to 91, `load-50` 80
to 90. No 15-point score drop. PostToolBatch p95 rose from 237 to 1,073 ms
in `size-l`, 166 to 561 ms in `wt-3` and 224 to 458 ms in `load-50`.
No hook exceeded 2 s. Keep the failed stress result separate. The two
schedules used independent builds and machines. No rerun or release.

## Candidate 6 checks

2026-12-22, decisions 54157 and 54390. One further test portability
round (fifth, 484–485), not another product repair. Stage on `2587570c8b`
(candidate 5 plus 481 and its independent review). No change to shipping
code, deadlines, test expectations or measured work. First correction to
the settle observer (486). Require real macOS CI. Neither failed stress
run captured its frame. Neither is reclassified or rerun.

Repeat the candidate 5 gates on the new exact commit. Use `-r6` instead
of `-r5` in the review and evidence filenames. Verify all payloads against
candidate 5. Require a fresh independent 432 verdict covering all five
reviews and these changes. Require full CI, Rust, parity, private scan and
bundles. Run 435 with the **new harness** and matching source on both legs;
report every Busy separately, including on failure. Retain the controls
and failed scorecards. For 433 require positive remote lists and active
registrations, not a startup line. Distinguish cold registration, waiter
admission and actual delivery. Recheck offline stop, switch and rollback.

434: decision 54157 permits a separate managed fixture with ESLint **9.39.5**.
Keep pnpm 12.30.1, the 44164 isolation and cleanup limits, and every other
candidate 5 requirement. Pin and verify the actual installed version.
Run Node 22.19.0 first, then 26.13.0 only after complete cleanup. Require
actual lint findings and recovery alongside tests and complexity. Disclose
[the 9.39.1 failure](../research/beta-7-floor-lint.md) on the floor even
if this succeeds. No loader, provider identity or key changes.

## 484. Status relay and last-second publication

Use /worker. Repair only `rust/crates/squeal-cli/tests/status_wait/`.
Read D2, D15, [477](../research/beta-7-macos-status.md) and [B2](../reviews/beta-7-r5.md).
Make accepted streams blocking before cloning, not the listener. Preserve
shutdown and report the first error. Prove real requests and replies at
all six cuts, including with inherited nonblocking mode. Keep the movement
and freshness assertions.

Separately, for the direct pace case prove body entry before starting the
timed wait. Record release and consumption outside the watched tree and
bracket publication of the exact new key with read-only evidence through
child exit. Keep the primer, direct CLI, 1950 ms release, 2500 ms wait,
settled pass, 3 s cap and late-result negative. Distinguish an uncertain
bracket from late publication and a missed read. No production probes,
retries or timer relaxation. Run focused status controls on both Nodes.
Report any product failure instead of adjusting around it.

## 485. Darwin rollback and inventory refusal

Use /worker. Repair only `.github/workflows/rust.yml` and
`rust/crates/squeal-cli/tests/update/removed.rs`. Read D2, D15,
[478](../research/beta-7-macos-update.md) and [B1](../reviews/beta-7-r5.md).
In the macOS job supply only the pinned watcher to the checkout CLI from
an isolated frozen production install without scripts. Prove native import
and subscription there before Cargo tests. No root install, tsx, added
permissions, cache dependency, manifest or lock edits. Require prerequisites
including Python PTY and Node. Prove no other guarded packer tests activate.

Keep terminal stdin. Read stderr through the prompt and EOF independently,
distinguish wrapper failure from child exit, and require the exact refusal
and preserved inventory and launcher after the third registration. Retain
bounds, unreadable-root refusal, replacement protection, WAL checks,
restored TS pass and cleanup. Exercise the isolated install and removed
suite on both Nodes. Check workflow syntax. Linux does not certify Darwin.

## 486. One pinned settle observation

Use /worker. Repair only `bench/bridge.mjs`, `bench/paired-start.mjs`,
focused helpers under `bench/`, `bench/README.md` and `test/bench/`.
Read D9, D15, [472](../research/beta-7-stats.md) and [432](../reviews/beta-7-r5.md).
Use the unchanged staged socket client's `exchange` and `liveEndpoint`.
Only a Rust settle poll's passive tag 7 observation, already server-pinned,
may read once more after exactly `[1,pinnedServer,false,0]` on matching
Ready. Record the refusal separately even on failure. Same endpoint,
clone, version and pins. Share original wall and monotonic 5 s deadlines
and remaining 300 s settle budget. Revalidate owner and every registration.
No replay of CLI, hooks, votes or workload. All other reads stay strict.

Prove five synchronized completions with a deterministic socket fixture,
CLI and frame counts, valid recovery, cleanup and rejection on second Busy,
bootstrap, malformed or missing response, other refusal, mismatched pin,
changed sibling, owner error and expiry. Both Nodes, including staged
import. No shim, daemon, scoring, workload or results edits. No benchmark.

## 487. Candidate 6 early challenge

Use /researcher. Independently challenge 484–486 against D2, D9, D15,
477–479, 472 and the fifth review. Find the smallest counterexample and
check for false success or altered workload: deadline or registration
movement, indistinguishable Busy, staged imports, macOS resolution,
accidental test activation, refusal evidence and pace. Distinguish parity
issues from fixture gaps. Send actionable cases early. Read-only analysis,
no experiments or verdict. Commit only `research/beta-7-r6-challenge.md`.

### 487 disposition

[Static challenge](../research/beta-7-r6-challenge.md), not a review.
All three owners received the cases before integration.

- 484: require a real changed proof forwarded, not a queued rule. Check
  that the late control actually reaches the delayed status call. A client
  can cancel its last request. Do not treat a lost relay as a timeout
  proof. Use the same body-entry barrier before the boundary clock if
  needed. Bound publication by negative start and positive finish, never
  report a read error as a negative or child exit as a read timestamp.
- 485: verify the checkout CLI can subscribe and unsubscribe. The watcher
  enables five `status_at` TypeScript comparisons on Darwin. Keep those
  comparisons, not a full root install. Require separate child and wrapper
  outcomes and real registration identities in addition to the display.
- 486: check sibling pins after the read, reject duplicates and missing
  counters, and stop further observations on sibling failure. Test the
  remaining deadline after CLI and imports and retain refusals. Run 435
  from the exact candidate checkout: the harness is copied from disk.

### 484 timeout evidence

The new entry barrier did not guarantee a plain `Status` on the negative
control. On Node 22 the relay returned Stats and forwarded two Refresh
requests. Both expired before the 1800 ms gate opened. A full local
refresh can wait on that very test (`registration/drive.rs:297–323`,
`registration/NOTES.md`, “Fresh through settlement”). Requiring a plain
reply in that trial would test a call the CLI need not make.

Keep the original local fixtures and all assertions. Require a real Stats
reply and a forwarded Refresh, distinguish deadline expiry from a relay
error, and report when no plain call occurred. Require completed fresh
proof for a verdict. Prove an answered delayed plain call on timeout in
the separate all-moving control. No remote substitute or product change.

### 486 focused result

First settle observer repair `48f12d2a86`, staged locally. The unmodified
flat client reproduced the error on both Nodes. In the repaired harness
53/53 focused tests passed on each Node, including 34 real socket controls.
Five aligned CLI calls needed six observations with one Busy. Replacing
one sibling during the second read failed. Bootstrap refusal, second Busy,
deadlines, malformed frames, incomplete evidence and sibling cancellation
remain failures. Record `cell.json` `startup[i].statsBusy` for each Rust
settle, including failures. No shipping shim changes. No score inferred.

### 484 and 485 focused results

Fifth portability correction, decision 54157. Local `14073f2a77`
includes 481, review 5, 486 and both test changes. No shipping source,
plugin, installer, dependency or lock changes from `af03e530a8`.

- 484 `6de1f06a08`: forcing nonblocking inheritance reproduced six failures
  on Linux. The primer did not prove body entry. With the barrier, the
  direct new-key pass appeared in 2016–2021 ms on Node 22.19.0 and
  2034–2039 ms on 26.13.0. Each ran 13 pacing units and 16 focused
  integrations. After adding a bounded drain outside the child timer,
  7/7 relay checks passed on each. The late control expired in Refresh,
  not plain Status. Movement controls observed the delayed call and flip.
- 485 `6dc4d96f18`: the isolated installation supplied watcher 2.6.0
  without tsx. Both Linux Nodes subscribed and unsubscribed, passed
  32/32 removed-root and live status cases, then 3/3 removed-root and
  the lost-terminal-tail control with the final prompt and PID checks.
  The refusal retained all five labels and each registration. Actionlint
  and shell syntax passed. Require the five additional TypeScript
  comparisons on Darwin. No macOS result inferred.

Both owners checked formatting and strict Clippy. Squeal's remote was
not validating these paths. Combined checks and all exact-SHA gates remain.

### Candidate 6 dispatch (2026-12-22)

Pushed only `cand/0.2.0-beta.7-r6`, commit
`14073f2a774674e88078ece649fa5de3106d4b91`. The joined Boat build passed
frozen install, plugin rebuild without drift, retained tree comparison,
lint, typecheck, shell syntax, Rust formatting and strict Clippy for the
five selected crates. Per Node order: 127 Vitest and 415 Rust cases,
including 21 portable CLI controls. Another 26 Rust checks passed.
No staged Squeal daemon was validating. Boat deletion confirmed.

- 432 `67755a37`: independent verdict on this exact commit, including
  the five previous reviews and the [487 challenge](../research/beta-7-r6-challenge.md).
- 435 `d5cf6ad8`: both legs and the harness at that commit, 24 steps,
  three repetitions, default `ref,stress` and `size-l,wt-3,load-50`.
- CI `51008485955`, Rust `51008485952`, Rust parity `51008485939`,
  private material `51008486011` and release bundles `51008485918` started.
  Verify all four bundle pairs before installed checks. No publication.

### Candidate 6 installed checks

Private scan `51008486011` and all four bundle jobs `51008485918` passed.
Verified each platform, version, tag, commit, archive and descriptor. The
installer matches candidate 5. All four manifests match after removing
only the commit field, including file hashes, sizes and modes. Linux x64
archive SHA-256: `aec667894fad1dde8b934a0a4b424391a0b89fd17dce81d8d81a03ffb4851ae3`.
The reviewer has the verified paths. Repeat the installed checks rather
than carrying over candidate 5's incomplete results.

- 433 `ff6f3a1c`: full disposable OpenSSH matrix. Confirm both registrations
  before loss. Report cold setup misses and admission order separately.
- 434 `962a35ad`: separate 9.39.5 fixture on one isolated Proxmox guest
  at a time. Verify cleanup on 22.19.0 before starting 26.13.0.

### Candidate 6 macOS result

Rust `51008485952` passed both Ubuntu jobs. On macOS `157478533203`
the native watcher preflight, 29 live status-at cases and all three
removed-root controls passed. CLI integration: 349 passed, three ignored,
three failed. All three are named waits. The relay now has real traffic.
No automatic CI retry, portability change or publication under 54157.

- Direct, 2500 ms: the new key was present by 2372.56 ms from body entry,
  after spawn at 0.51 ms. The CLI reported timeout at 2525 ms. Last read
  not observed. This was not a late publication.
- Boundary, 2500 ms: the first Refresh expired. The next one returned at
  2377 ms. Checkpoints at 2418 and 2427 ms differed: pending then pass.
  No completed plain Status. Timeout rather than a verdict on a moved cut.
- Movement, 900 ms: the first Refresh took 706 ms. The proof moved at
  766 ms. A plain Status opened at 833 ms and expired. No relay fault.

## 488. Named status after publication

Use /researcher. Own only `research/beta-7-status-deadline.md`. Read
477, 484, 011 C6 and 032 D2/D15. Trace `squeal-cli/src/status_wait/`
and the local refresh owner on `14073f2a77`, not the parent. Reconstruct
the three failed cases and distinguish scheduled sleeps, scheduler
slip, refreshing a held local test, plain call cost and proof movement.
Does a real wait leave a usable pass unspent? Can this be shown without
late publication, an invalid cut, or simulated delay on the only read?
Use deterministic budget examples and focused disposable Boat controls
if needed. Compare the contract and earlier pacing repairs, identify the
smallest discriminating check and one owner for any proposed correction.
No assumption Linux reproduces Darwin. No retries of CI, weakening tests,
product changes, managed access or new candidate. Report evidence early.

### Candidate 6 CI and managed results

CI `51008485955` passed all six Node 22 shards, including 4/6, the Node
24 and 26 jobs, CI result and both results jobs. The version bump, nightly
and prior proof jobs were skipped. Parity `51008485939` passed six jobs.
The separate Rust workflow remains red on macOS.

[434](../research/beta-7-managed-r6.md) passed on 22.19.0 and 26.13.0.
On each Node, both the cold root and the queued sibling on the same guest
produced one failure and one recovery before any named wait. Each root
ended with seven current test files. The local lint provider recorded
9.39.5 and `no-unused-vars`, then a clean result. Complexity fell from 25
to 1. The runtime assertion changed only its expected literal on the
second Node. The lock stayed identical. Both guests were removed and
absence confirmed, the first before starting the second. Preserve the
9.39.1 failure and disclosure. No user dependency or host changes.

### 488 disposition

[Replay and timelines](../research/beta-7-status-deadline.md). All three
macOS answers were `timeout/unsynced`, never a stale pass. A deterministic
replay of the unchanged planner shows a separate, actionable gap. After
a 20 ms read finds a change with 50 ms left, the CLI sleeps to expiry.
After a 60 ms read finds one with 80 ms left, it sleeps 30 ms, leaving
only 50. A stable pending read with 59 ms left and a measured cost of
10 ms can also end without a final poll. None of the logs dates the
client decision precisely enough to prove a new read would have finished.

[348](beta-5-r6.md#032-348-wait-repair-4) was repair four. Ask before a
fifth. Keep one pacing owner, ordinary cadence, bounded work, complete
freshness proof, the original deadline and unchanged integration gates.
No test portability or daemon change implied. Keep candidate 6 failed.

### Independent review 6

[FAIL](../reviews/beta-7-r6.md) on `14073f2a77`. B1: three macOS named
waits returned no verdict. The reviewer independently reproduced 488's
scheduling gap. No other blocker. The former relay transport, watcher,
rollback and staged rename failures did not recur on their exact gates.
Neither the Linux controls nor a successful Node workflow clear macOS.

Of 15 local installed trials, 11 armed waiters woke and three interrupted
runs reported once at the next boundary after actual replacement. The
remaining Node 22 trial reported unknown lint at Stop, so it did not arm
an idle wait. Do not count it as a wake. Keep the 433 and 435 coordinator
results separate. No rerun or release.

## Candidate 7 checks

2026-12-22, decision 57743. One fifth production wait repair on
`14073f2a774674e88078ece649fa5de3106d4b91`. [Review 6](../reviews/beta-7-r6.md)
collected and integrated. No sixth portability change, daemon work,
extension or waiver. The planner already has the measured pass, call,
movement, remaining time and recheck state. Keep it the only owner of
sleep and admission. A second retry loop in the caller would bypass
that state. Cover both changed evidence and stable pending work. No
claim that pacing alone explains Darwin. If insufficient, stop and
report the remaining failure rather than retrying or widening scope.

Repeat the [candidate 6 checks](#candidate-6-checks) on the corrected
stamp. Use `-r7` reports, compare all assets with R6 (expect native binary
change only), fresh review of six prior rounds and delta, exact workflows
including macOS, both 435 schedules with matching source and harness,
full 433 and serial 434 with the same 9.39.5 lock, guest limits and cleanup.
No publication without a pass. Preserve the existing disclosures and 398.

## 489. Bounded final read

Use /worker. Read 011 C6, D2/D15, [488](../research/beta-7-status-deadline.md),
[348](beta-5-r6.md#032-348-wait-repair-4) and review 6 B1. Own only
`squeal-cli/src/status_wait/{pace.rs,pace_tests.rs,NOTES.md}`, dedicated
pacing test modules and additive tests in `squeal-cli/tests/status_wait/`.
First reproduce the lost budgets on unchanged code. In `Pace::next`,
spend the existing first changed-cut recheck immediately when time is
tight, once. Budget a last stable poll by measured whole-pass cost.
Keep the wake guard, ordinary cadence, snapshot behavior, promotion,
full fresh proof and original deadlines. No spin or unbounded extra reads.

Test the 488 budgets, unavailable first plain estimate, cheap, slow,
repeatedly moving and late cases. Replace only unit expectations directly
superseded by 57743 with explicit tighter bounds. Keep every real gate,
including 1950/2500, 1800/1500, 600/900 and 70 ms plain delay. Run focused
wait, deadline, promotion, 9/62 and manual controls on both Node orders,
with matching built host, fmt and strict Clippy. Report changed assertions
and gaps before commit. No production probes or timing-only green.

### 489 local results

`7f20f53b81` on `14073f2a77`, staged as `a9ea7ce872` after review 6.
A wait can skip the pause on one eligible changed read in its last
period. A stable poll with under 30 ms left after sleeping now needs
both the estimated whole pass and 10 ms wake floor. The 59 ms test with
1 ms of work now expects a 30 ms pause. The simulator allows one zero
pause on eligible movement and still checks every other gap. No change
to the real tests, deadlines, snapshots, daemon or freshness rules.

Isolated Linux, Node 22.19.0 and 26.13.0 primary in turn. On each, nine
regression assertions failed before the change and 15 passed. Final:
32 status units, 33 CLI and deadline tests and three explicit reader
controls (9, 62 and manual) passed. The direct cases observed the new
key by 2052 and 2044 ms. Rust fmt, strict CLI Clippy, build, typecheck
and lint passed (three warnings, two informational findings). Squeal
returned no verdict twice on those paths. No Darwin result. The repair
cannot make 491's unfinished workload complete.

### Candidate 7 joined Linux check

`checkpoint/032-beta7-join-r7`, `a9ea7ce8727c3d97bdfe4fe10ee7d2def1151515`.
Five files since R6: its failed review and the four 489 files. The staged
worktree had no Squeal daemon or affected verdict. Ran the focused checks
on a fresh Linux x64 Boat. `pnpm install --frozen-lockfile`, build, plugin
drift and preserved stable plugin comparisons, lint (three warnings and
two informational findings), typecheck, `sh -n install.sh`, Rust fmt,
locked CLI build and strict all-target Clippy on CLI, daemon, engine,
remote and policy passed. Both binaries reported `0.2.0-beta.7`.

On Node 22.19.0 and 26.13.0 in turn, `pnpm exec vitest run` passed
24 key, version and staged checks, 62 benchmark checks and 41 remote
setup checks per version. Focused `cargo test --locked` selections
passed 470 per version, including 32 status units, 44 CLI tests with
the three reader controls and all three R6 macOS failures, and explicit
ignored retirement and hook cases. The preliminary Rust selections
passed 26 including both real and symlinked store fixtures. Six ignored
there: four startup controls ran later on both Node versions, one pool
helper and one TS pool interoperability case were not selected separately.
Sandbox deletion confirmed. This is not a macOS result, full CI, an
installed recovery test or a release decision. See 494 before pushing.

### Candidate 7 packages

`cand/0.2.0-beta.7-r7`, exact joined commit `a9ea7ce872`.
The [bundle workflow](https://github.com/hearsay-tools/squeal/actions/runs/51032180966)
built and smoke-tested Linux and Darwin, x64 and arm64. Verified all
four downloaded archives against their descriptors and compared their
manifests to R6. Of 46 payloads per archive only `bin/squeal` changed.
Installer identical. Linux x64 SHA-256 for 432, 433 and 434:

```text
9307f8a4aed019074bd0d285ca907c700e633aa3daa01a13d8511d28b464b5a1  squeal-linux-x64.tar.gz
fb6cde4ff01405f266bc5cfe9941bf4e5d0d16df32ceacc3173a7f13bc37d9ca  squeal-linux-x64.sha256.json
716f13e379588ad102bbff3f198a8bdc1a21396f28b81093a772735f9568c9bf  bin/squeal
```

[Private material](https://github.com/hearsay-tools/squeal/actions/runs/51032180780)
passed. Rust and docs changes alone do not start Node CI. Dispatched
[CI](https://github.com/hearsay-tools/squeal/actions/runs/51032297109)
once on the same commit. The candidate is not a release.

### Candidate 7 macOS failures

[Cargo on macOS 26](https://github.com/hearsay-tools/squeal/actions/runs/51032180727/job/157558746321)
failed at `a9ea7ce872`. The CLI had 349 passes, three failures and three
ignored. All failures returned exit 3, timeout, unsynced and no verdict
despite a current pass in the snapshot. No stale pass. Under `tests/status_wait/`:

- `boundary.rs:184`: release at 2084 ms on the relay clock. The refresh
  opened at 29 ms expired. The next took 632 ms from 1727 ms. The two
  checkpoints differed: pending at 2424–2439, pass at 2450–2451. The
  plain call opened at 2454 and expired with a 70 ms delay. Stored pass
  first observed by 2450 ms. CLI waited 2517 ms for a 2500 ms request.
  The clocks have different origins. There was no 30 ms pause after the
  changed proof.
- `movement.rs:60`: the initial refresh opened at 38 ms and expired.
  No moved pair, so no changed-proof recheck to schedule. Injected delay
  600 ms, request 900 ms, waited 961 ms.
- `pace.rs:206`: the late control passed. The second release was scheduled
  for 200 ms. The 900 ms wait timed out at 902 ms. The log does not date
  publication or the last read.

The direct last-second case, late and crossing relay controls, native
watcher setup, both removed-worktree checks and the five `status_at`
comparisons passed. Both Linux jobs and all six [Rust parity jobs](https://github.com/hearsay-tools/squeal/actions/runs/51032180972)
passed. These failures do not establish host contention, a common cause,
or a TypeScript match. No further pacing change, CI retry or publication
under 57743.

[Managed verification](../research/beta-7-managed-r7.md) passed with
ESLint 9.39.5 on both Node versions. Each second worktree queued and
reused the first guest, with no runs before transfer. Both guests were
removed. The shared 9.39.1 failure remains on record.

## 490. Challenge the last read

Use /researcher. Own only `research/beta-7-r7-challenge.md`. On the same
baseline read 488, review 6 B1 and 489. Challenge one immediate changed-cut
recheck plus a costed final ordinary poll. Check for repeated admission,
unknown first plain cost, late wake, an invalid or mismatched proof,
stable pending work, and changed cadence on a long wait or snapshot.
Send the smallest concrete budget and test to the coordinator early. Check
the proposed correction if available. Static analysis only, no builds,
product edits or verdict. A fresh reviewer owns the final verdict.

### 490 disposition

[Static challenge](../research/beta-7-r7-challenge.md), not a verdict.
The selected file may publish after a different file moves. With 110 ms
left and a measured 60 ms pass, keep the 30 ms pause. With 80 ms left
it would leave only 50 ms. Check that the immediate read cannot rearm
even after an intervening ordinary poll. Keep the wake guard, the cap
on the estimate, the multi-page cadence and the snapshot path.

A first plain call has no measured cost. A slow Refresh does not price
it, nor does the page count. Test cheap and slow first calls separately.
No choice of pause guarantees the next publication. Check stable pending
work at the whole-pass and actual wake cutoffs too. These cases went to
489. The independent reviewer must check the final code and macOS results.

## 491. Six unfinished broad edits

Use /researcher. Diagnose 435 from retained evidence only. Both refs and
harness at `14073f2a774674e88078ece649fa5de3106d4b91`. The first Rust
stress leg reached every root. All six 300 s waits at step 23 exited 3.
The selections showed 404, 404, 404, 404, 204 and 204 current passes out
of 500. No exception under 45436. Do not equate this with the near-deadline
publication in 488 or with the startup failures in 472.

Read [351](../research/beta-5-r6-load.md), 353, 354, 355 and D15. Compare
sessions with process CPU, startup, pre-stop, closure and final evidence.
Separate measured work, estimated capacity and missing proof. Did the
work finish later? Distinguish lost work or starvation from a busy runner.
What can 489 affect? Identify any proven regression and smallest safe
next check or repair, including cost. Do not assume a cause from tier
sizes. Send findings early. No build, reproduction, rerun, product or
harness change. Commit only `research/beta-7-broad-stress.md`.

### 491 disposition

[Saved evidence](../research/beta-7-broad-stress.md) shows child activity
68–123 s after each worktree's own timeout. All 48 break and repair
push checks passed. The six starts settled without a Busy response. After
the last Stop hook one root was still executing. The later closed stores
proved 3,000 current passes at revision 19. All six CLI stops returned 0.
Keep the six timeouts failed. Neither an exact publication time nor a
scheduler regression follows from the samples. No TS stress leg ran.
Do not treat this as the TypeScript exception or as a last-read fix.

## 492. Remote hosts after lost SSH

Use /researcher. Static only. In 433 on `14073f2a77` the original
node:test and Vitest hosts survived the simulated traffic loss and
reconnection. They were still alive 133 s after provider release, though
replacement hosts, local daemon and leases were gone. Their sshd parents
still had writable stdin pipes. Read the R6 package report, 021 D20.5,
026, 029, D15 and 475. Compare the exact Rust client with stable 0.1.812
and their runner hosts. Distinguish SSH client liveness, server timeout,
host EOF and Close, guest ownership and tree reuse. Can a surviving host
still execute or write after replacement? What is proved vs possible?
Identify the narrowest safe control and owner. No settings changes,
product edits, builds, live access or experiments. Commit only
`research/beta-7-remote-survivors.md`.

### 433 installed observations on candidate 6

[Partial report](../research/beta-7-package-r6.md). Both roots were
active with positive remote lists before editing. The live stable waiter
blocked upgrade until SessionEnd. Mixed failures and repair, rollback
with a missing root and new stable runs all worked. The ordinary edit
retired the first waiter before Stop. A separate external edit showed
overlapping waiter processes, not lock contention. Both delayed Fast
controls proved Pending first. Restarting just A with B live delivered
once on the next batch, not at idle (48304). Both prior-ledger cases ran.

During permanent outage both roots were already bound. The five waits
had no verdict, stops and releases succeeded and leases cleared. With
restoration after a kill or dropped traffic, work resumed on the same
guest without a manual command. The dropped connection left both old
hosts alive after release. Do not equate empty local process and lease
lists with guest cleanup. Stopped the matrix and verified deletion of
the disposable Boat. No first-connect or post-edit kill result on R6.

### 492 findings

[Static comparison](../research/beta-7-remote-survivors.md), `adf26436ec`.
Stable asks OpenSSH to share one connection. In the native daemon the
suffix of the proposed socket path alone takes 98 bytes, over the 86-byte
limit. Rust therefore omits its sharing and master cleanup options. This
violates 026 D8.1 independently of the guest lifetime question. The driver
uses ordinary SSH. No live capture establishes the number of connections
stable would have used or whether it would have left fewer hosts.

Neither client can guarantee a guest sees Close or EOF through lost SSH.
The old hosts cannot pull work or answer the replacement channel, but
already dispatched work could still write. No continuing work or writes
observed. Restoring connection sharing alone would not ensure shutdown.
Hold for the operator. No experiment, product change or waiver from 492.

## 493. Six-worktree throughput

Decision 58756, 2026-12-22: “If this roughly matches how TS behaves today,
this should not block the release and should be recorded to fix later”.
**The timeout matches.** The current stable release is `0.1.812`
(`ace84ed8f3`). At `main` `5ccbbc7cc169`, the only `src/` delta from that
tag is the runner-host benchmark entry point. The local TypeScript
scheduler, capacity and wait code are unchanged through `a9ea7ce872`.
The benchmark session, project generator and load scripts match too.

Saved first stress legs, default four vCPUs, 100% load, 24 steps, Vitest
5.0.3. All six step-23 `src/core.ts` hashes matched across all three runs.
Each wait selected 500 test files, timed out at 300 s, exited 3 and
reported no verdict. Current passes at each worktree's own cutoff:

| Backend | wt0 | wt1 | wt2 | wt3 | wt4 | wt5 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [TS on main](../../../../bench/results/2026-12-21-ts-5ccbbc7cc169-vs-rust-6f326fb8652b-default-AMD-EPYC/INCOMPLETE.md) | 4 | 4 | 4 | 81 | 4 | 4 |
| [TS candidate 1](../../../../bench/results/2026-12-21-ts-f5d84456cfeb-vs-rust-f5d84456cfeb-default-AMD-EPYC/INCOMPLETE.md) | 4 | 4 | 4 | 105 | 4 | 4 |
| [Rust candidate 6](../research/beta-7-broad-stress.md) | 404 | 404 | 404 | 404 | 204 | 204 |

Different machines and schedules. This compares the symptom, not speed
or cause. Two earlier break steps also timed out on main. Candidate 1
TS and candidate 6 Rust passed all 48 break and repair checks. Rust's
closed stores had all 3,000 current passes without another request to run
tests. All six stops and integrity checks succeeded. Keep the failed
scorecard. For beta.7 only, apply D15 to that late completion and require
the same checks if repeated on the release candidate. No exception for
the TS startup failure, other workloads, wrong or lost results, missed
notifications, failed shutdown or the remote processes in 492.

**Deferred work, after 398.** Use /researcher first. Start with 491's
per-root trace proposal and 351. Separate waiting for capacity from
runner work and publication. Identify a measured repair before changing
policy. Keep 355 activation separate. Verify all six broad results within
the existing deadline on the unchanged paired benchmark, with no loss of
smaller edits, host headroom or delivery. No new run authorized here.

## 494. Compare idle hosts after lost SSH

Use /researcher. Read [492](../research/beta-7-remote-survivors.md),
[433 on candidate 6](../research/beta-7-package-r6.md), D15, 021 D20.5,
026 D8.1 and 029 D3. Compare installed stable 0.1.812 and candidate 6
in the same isolated two-root, two-runner fixture. One drop per build,
fresh disposable environments. Record both positive lists and active
registrations **before** loss. Observe effective transport sharing,
original host identities and children, recovery, work and alerts before
manual checks, replacement identities, exit and release. Separate guest
processes, server connections, local SSH, leases and daemon. Compare
both at common elapsed times through at least 133 s after release.
Record memory, activity and any observable surviving work or writes.
No inference from empty queues alone, no new requests to old hosts.

Preserve original 75 s isolated drop, workload, deadlines, connection
options and stop procedure. No extra fault, retry or in-flight probe.
Report any mismatch or missed condition immediately. Verify sandbox
deletion. No user infrastructure. Commit only sanitized
`research/beta-7-ssh-comparison.md`. No product or fixture changes in Git.

### Decision 59498, 2026-12-22

“Compare, defer if matched”. For the opt-in beta.7 only, defer the
idle runners and lack of connection sharing **if** stable also retains
the same idle runners, Rust shows no worse runner retention or active
overlap and recovery and release checks pass. Disclose and track both
fixes after 398 if met. Stop on worse or inconclusive evidence. No other
exception. The comparison uses the verified R6 package. R7 changes only
CLI wait pacing, tests, notes and the prior review. Its own installed
checks still apply. No comparison can establish that a request already
in flight is harmless from an idle drop.

### 494 disposition

[Matched comparison](../research/beta-7-ssh-comparison.md). Both builds
retained both original runners through at least 140 seconds after release.
Stable shared one SSH connection. Rust left two server sockets, one per
runner. The old runners had lower summed RSS on Rust in these samples.
There was no observed test work by the old runners during replacement,
no sampled children and no increase in recorded storage writes. This is
not literal silence. The Rust node:test host continued paired eight-byte
reads and writes after release. Similar small transfers began at the same
age on healthy hosts. No CPU tick accrued on that host in the first 135 s
after release. The descriptor and purpose are unknown.

Stable had no affected-root result before the first wait. Keep that miss
and the misleading progress message, not a TypeScript repair. Rust had
the failure, independent pass and alert before any named wait. Repair
results followed the repair waits. Rust warned about a degraded disk after
reconnection (84 ms per sync, limit 10). Command pools warn and continue
by default (026 D11). The fixture settings matched, not disk performance.
Earlier automatic recovery meant the
old and new hosts lived together longer on Rust, not that tests were
observed running twice. Stops and releases succeeded. Neither build's
natural exit time was measured. Both disposable environments were deleted.

Apply 59498 to the observed idle runner retention and absent sharing only.
This does not cover active overlap, unreported work, leaks of leases or a
worse result on candidate 7. Repeat the drop last in 433. Require the
same evidence through at least 135 s after release. Check the disposition
independently in 432. Disclose both limitations. Keep 398 first.

## 495. Restore native SSH sharing

After 398. Use /worker. Read 492, 494, 026 D8.1 and 029 D3. Reproduce
with real daemon registration paths, not a short test directory. Carry
two remote lanes through `machine_share/owner.rs` and `ssh/mod.rs`. Prove
that ordinary eligible targets share a single private socket and that loss,
target change, sleep and final release close the right master. Preserve
user option precedence, no sharing for a custom program, private path
ownership, registration isolation, abandoned-directory cleanup and the
Darwin socket limit. Do not use a predictable shared temporary path or
weaken path validation. Review the path design before implementation.
Test same and different roots, replacement while cleaning up the previous
registration and actual OpenSSH sharing. A shorter path alone does not
address 496.

## 496. Retire a disconnected guest session

After 398. Use /researcher first. Target a Rust fix, not a TS patch. Read 492, 494, 021 D20.5, 026 D15–16
and 029 D3. Start with `runner-host/host.ts`, `remote/tree-owner.ts` and
Rust `connect/channel.rs`. Bound retention after silent loss independently
of provider release or delayed EOF. Distinguish quiet healthy channels,
old buffered calls, active work and descendants from replacement or sibling
work. Propose a way to confirm shutdown of that session or isolate its
writes before reuse. No blanket process kills or new idle timeout for
healthy remote runners. Specify mixed-version behavior and any protocol
change for review. Test both an idle outage and a separately authorized,
attributable in-flight write across reuse. Neither 494 nor a successful
master close proves in-flight safety.

## 497. Installer inventory at startup

[Node 22 shard 5](https://github.com/hearsay-tools/squeal/actions/runs/51032297109/job/157559162615)
failed at `a9ea7ce872`. One failed, 4137 passed and 58 skipped. CI result
failed. Other five shards, Node 24 and Node 26 passed. The linked case at
`test/cli/install-sh-rust.test.ts:906` listed a foreground TS daemon, then
`install.sh:1444` or `:1446` refused before stopping it: `daemon list
changed; retry`. The log does not show both inventories. This is a failed
native upgrade check, not an established defect in TypeScript.

Use /researcher. Static only. Trace the two scans from `expectDrain` on
the exact stamp, including stable daemon startup, relative root, shared
store, process identity and exit. Which differences can trigger this
refusal? Is there a readiness condition that positively establishes the
writers under test? Distinguish a valid refusal from a false positive.
Propose the smallest discriminating check and safe correction without
changing product behavior, retrying installation, muting refusal or
changing TypeScript. Report uncertainties and cost. Commit only
`research/beta-7-installer-inventory.md`. No experiments or CI reruns.

### 497 findings

[Static comparison](../research/beta-7-installer-inventory.md). This test
launches the bundled TypeScript CLI stamped beta.7, not a 0.1.812 install.
The relevant startup and store logic matches stable. R6 and R7 share the
same installer, test and CLI. The lock file does not establish readiness
of either writer. Even an empty initial complexity pass can bring up a
second process after the first scan. That addition must block the switch.
The log does not establish which records changed. No reproduction, test
change or attribution to TypeScript. Keep the failed job.

### Candidate 6 paired results, final

[Scheduler](../../../bench/results/2026-12-22-ts-14073f2a7746-vs-rust-14073f2a7746-default-AMD-EPYC-2/RESULTS.md)
passed all 18 legs. All 30 broad verdicts were current. All 240 expected
pushes arrived. The nine Rust `wt-3` stops returned 0. No Busy reply in
15 Rust settlement observations. Separate [hooks run](../../../bench/results/2026-12-22-ts-14073f2a7746-vs-rust-14073f2a7746-default-AMD-EPYC/INCOMPLETE.md):
six passing reference legs, then six failed Rust stress waits. Its raw
report predates decision 58756. No TS stress leg on this build.

Matched means, TypeScript to Rust, milliseconds except score:

| Cell | Score | PreToolUse p95 | PostToolBatch p95 | Status p95 |
| --- | --- | --- | --- | --- |
| `size-l` | 65 → 86 | 98 → 302 | 251 → 1,088 | 228 → 144 |
| `wt-3` | 75 → 88 | 104 → 231 | 150 → 561 | 194 → 57 |
| `load-50` | 82 → 91 | 107 → 128 | 182 → 480 | 202 → 56 |

No 15-point score drop. The better scores hide slower tool hooks. Rust
PostToolBatch p95 exceeded the 200 ms warning limit in each scheduler
cell. The slowest hook was 1,543 ms. `size-l` broad waits on TypeScript
took 167–189 s here. Different machines and builds: this does not explain
or supersede candidate 7's 300 s TypeScript timeout.

## Candidate 8 checks

2026-12-22, decisions 60987 and 61400. One sixth portability round
on `a9ea7ce8727c3d97bdfe4fe10ee7d2def1151515`. Two test changes only.
No TypeScript or Rust product fixes. No change to the installer, bundles,
policy, deadlines or release criteria. Do not retry R7. Stage separately
and include the full R7 review before pushing a new candidate. Stop on
contrary evidence. Verify that shipped inputs did not change. Repeat
exact workflows, independent review and package verification on the new
stamp. Keep 433, 434 and 435 evidence tied to the actual builds. Do not
infer that serial success explains a parallel failure. Keep 398 first.

## 498. Require both writers in the installer fixture

Use /worker. Repair only `test/cli/install-sh-rust.test.ts` and, if
needed, a dedicated test helper. Decision 61400 permits this test-only
exception to the TypeScript freeze. Read [497](../research/beta-7-installer-inventory.md)
and D15. First control the linked store's arrival between the two real
inventories. Demonstrate that this defeats the old success assumption
and require refusal before signalling or switching. Keep that negative
control. No hidden or fabricated rows.

For both main and linked successes, require both ready identities in the
private fixture, then one real install listing and draining both. Keep
original time bounds. No sleep as proof, no blanket change to `withWriter`,
no retry. Verify cleanup on all paths. Preserve mismatch, omission, loaded
writer and replacement refusals. Run the focused file on both Nodes with
its native prerequisites, lint, typecheck and build. Report any skips,
failures and exact observations. Do not infer the original CI inventory.

## 499. Isolate macOS test scheduling

Coordinator, decision 60987. In `.github/workflows/rust.yml` pass
`-- --test-threads=1` only to the full macOS Cargo test step. Leave
Linux parallel, all test selectors, real concurrent workloads, watcher,
checks, deadlines and assertions unchanged. Check workflow structure,
commands on all three platforms and exact CI. Keep [the parallel failures](#candidate-7-macos-failures).
No pacing or daemon change. A serial pass cannot certify behavior under load.

### 499 local checks

`858c2a3f73` on candidate 7. Parsed both YAML files and compared all
but the final step for equality. Checked the last step with `bash -n`
and a recording stub in Bash for each matrix entry. Both Ubuntu commands
matched the prior argument list. Only Darwin gained the two arguments
`--` and `--test-threads=1`. The staged checkout has no Squeal daemon
(revision 0, exit 3). This does not substitute for running the workflow.

### Candidate 7 scheduler failure

435 reported a TypeScript `size-l` timeout in repetition 1. One worktree,
2,000 files, no injected load. Step 23, revision 19, waited 300437 ms,
exit 3, pending, no verdict. 1,404 current passes and 596 still pending.
All eight earlier break and repair pushes matched. No Rust result for that
pair. This is separate from the six-worktree stress case. Keep the failed
measurement and check later progress and closure. No TypeScript change.

`35d6e7f463` preserves the partial scheduler run. The daemon stopped with
no registered session. Both later checks lacked a current result for `m10`.
Store and code integrity passed, but the file set was not proved complete.
The stop client found no daemon. The remaining 17 legs did not run. CPU
steal was 22.54% and plain Vitest alone took 325.66 s. Earlier TS runs with
the same edit and bundle passed on other machines. That does not explain
this failure or establish a Rust result.

### Review 7 and candidate 8 verification

[Review 7](../reviews/beta-7-r7.md) failed. Retain all three findings.
B1: 499, exact macOS CI including all three positives and the late and
crossing controls. B2: 497–498, require both writers, not lock creation.
B3: `size-l` was an incomplete TS measurement. Do not repair TS or infer
Rust coverage from it. Check the same workload on Rust before drawing a
conclusion. This is not the six-worktree allowance. Keep the missing
proof separate from database integrity. Do not rerun R7.

On the new candidate use `-r8` reports. Repeat the candidate 7 gates
including all five workflows, 432 against the seven reviews and the full
delta, 433, 434 with the same isolated 9.39.5 lock, and 435 on matching
source and harness. Check the four manifests against R7, including every
payload. Investigate drift before use. Compare `size-l` against R7 B3,
including edit hashes, selection, progress, closure and stores. Keep 58756
and 59498 within their original limits. No change to D13, D15, the
post-publication work or the benchmark. Report any new failure immediately.

## 500. Retire the loaded-writer fixture stub

Held outside candidate 8. Decision 61400 allows 498 only. No TypeScript
changes here. The 498 worker reported a `hook codex stop-slow` shell under
an `sq-446-` home with parent PID 1 after each Node's three installer files
passed in a disposable Linux Boat. This is a shell stub, not the native
binary. Keep it separate from the worktree and code writers in 498.

If authorized later, use /worker. Read `test/cli/install-sh-loaded-writers.test.ts`.
The last test holds a forwarding process. Its shell child waits for a file
without a deadline. Teardown writes the file and signals the parent but
does not wait for the child before removing its home. A missed file would
leave it waiting. Confirm the ordering on a disposable machine. Require
both processes to exit before home removal, including on assertion failure.
Keep the actual native-entry acceptance and time limit, all early and late
refusals and the installer unchanged. Verify both Node versions. Do not
clean up by name or touch a process outside the fixture.

At the last sample, both homes were gone. Both shells had parent PID 1
and were asleep, aged 5m27s and 1m19s. The worker deleted the Boat and
confirmed `not_found`. No rerun or change to this test.

### 498 local checks

`d4db0240a8` and `0c27861480` on candidate 7, staged as `353b1a4615`
and `b20115f15d` after 499 and the full review. The old expectation of a
successful switch failed on Node 22 when the linked store started between
scans. Only the foreground daemon was listed. The installer returned 1
and asked to retry. The new control requires that refusal, no new launcher
or current pointer and both original writers still serving with the same
identities. It does not record signals directly or identify the original
CI inventory change. The two positive cases now wait for both writers,
require both listed and check both gone after one install.

In one isolated Linux Boat the worker built the native CLI and checked the
stamped JS CLI. Lint (existing warnings), typecheck and build succeeded.
`install-sh-rust`, `install-sh-loaded-writers` and `install-sh-native-stop`:
106 passed, none skipped on each of Node 22.19.0 and 26.13.0. No worktree
or store process left. See 500 for the separate shell stubs. Forced failure
before the first store ping on Node 22 in both worktrees left no writers
or fixture homes. An initial setup lacked Git metadata and stopped before
the installer. The worker restored the exact checkout. Squeal status twice
timed out before listing tests, last revision 6, exit 3. No Darwin claim.

### Candidate 7 stress and live check

[435](../../../../bench/results/2026-12-22-ts-a9ea7ce8727c-vs-rust-a9ea7ce8727c-default-AMD-EPYC-2/INCOMPLETE.md)
failed. All six reference legs passed, TS 91 and Rust 90. All six Rust
stress starts settled without Busy. All 48 break and repair notifications
matched. The six broad edits matched 493, but none had a verdict at five
minutes. Current passes: 399/404/204/404/204/204 of 500. TS stress did
not run on this candidate.

Unlike Rust candidate 6, the live check after another 120 seconds also
failed. It stopped on `wt5/m0`, pending in the same revision 19 selection.
The last sample before shutdown showed wt5 still pending, execution count
up from 204 to 404. After all six successful CLI stops the closed copies
proved 3,000 current passes and 21,000 checks with matching candidate 6
keys and intact stores. No new test request. This does not prove the work
finished before shutdown. The TS comparisons lost daemons before the
live check. Keep both failures. Asked the operator about the scope of
58756. No R7 retry or change to the scoring rules.

Decision 62579, 2026-12-22: “Allow closed proof”. For this opt-in beta
only, the additional live check miss on the same pending broad edits
can be deferred with 493 after 398. Candidate 7 met the closed proof,
notification, stop and integrity conditions. It still failed both schedules.
Retain both failures in the scorecard and release notes. On candidate 8,
verify the exact edits and selected files again. If the live check misses,
identify the missing result in the pending selection and verify all 3,000
passes at the expected revisions from the closed stores without another
test request. No exception for a different error, an omitted result,
notification or shutdown failure, startup, `size-l`, CI or review.

## 501. Bound guest lost after a completed edit

Use /researcher. Static only. Read 433, 457, D15 and 026 D20–21. In
`a9ea7ce872` the post-edit kill came after both guests were active and
A's mixed results arrived (11.181 s). Restored at 86.201. No g1 wake
until after repair at 349.405. A waited 350.511–410.518, exit 3, revision
3, 11 unknown, no verdict. Wakes 380.077 and 411.962. Same guest Vitest
380.917, node-test 412.920. Listing unreachable since about 381.249,
node-test host exit 255. PASS saved 413.111 and reported once at 420.559.
Both releases and stops clean. The driver returned 0 but the wait failed.

Trace the two lanes' recognition of lost hosts, reconnect clocks and
explicit wait in R7 versus stable `0.1.812`. Can two first delays consume
60 s? Distinguish that explanation from missed automatic work, a wait
that should bypass rest and a new regression. Identify what the artifacts
cannot settle and the smallest discriminating check. Earlier R3–5 post
cases did not establish binding. Commit only `research/beta-7-post-loss.md`.
No experiment, change, retry or waiver. Report first findings promptly.

### Candidate 8 combined Linux checks

`checkpoint/032-beta7-join-r8` is `b20115f15dd4ced4b2f3acc513bb041ed8b76a44`.
The four paths against candidate 7 are the failed review, 499 workflow
and 498 test and helper. No installer, runtime or bundle delta. The staged
worktree had no daemon (revision 0, exit 3). Local private screening passed
without the private denylist. The three recorded Cargo commands still
matched the expected Linux and Darwin arguments.

One fresh Linux Boat, focused checks with exact staged inputs, stable and
legacy fixture trees. Frozen dependencies, build and bundle comparisons,
lint (three warnings, two infos), typecheck, Rust fmt and Clippy passed.
Both CLIs reported `0.2.0-beta.7`. The initial Rust selectors passed 26
checks. With each of Node 22.19.0 and 26.13.0 first, 470 Rust and 216
Vitest checks passed, including all 89 native installer tests. Verified
the late store refusal and both positive drains by name. The three R7
macOS misses passed here on Linux. Not a Darwin result or a full suite.
Deletion completed and the sandbox lookup returned 404. Hold the push
for the installed post-edit loss finding in 501.

### 501 findings

[Static comparison](../research/beta-7-post-loss.md), `4a9c0ca49f`.
The ordinary status sample before the named wait already showed Vitest
loss at the new revision. Vitest came back before the listing reported
node:test loss. Thirty seconds from the latter observation would already
be past the wait deadline. R7 can recognize the two losses sequentially.
Stable can plan concurrently but need not relist on this edit. Neither
version promises a source wait will bypass these delays. Do not infer a
stable result, an exact trigger or intervention-free completion. Hold the
push for disposition. No retry or exception from 59498 or 62579.

### Candidate 7 installed result

[433 R7](../research/beta-7-package-r7.md), `f54be85196`, **FAIL**.
All 15 driver processes exited zero. The actual A repair wait after the
post-edit kill exited 3 at 60.007 s. Its pass arrived 2.593 s late and
was delivered once. Compare to 502 before deciding. Neither ordinary nor
external waiter control here proved overlap. Both delayed Fast controls
proved Pending before send. The A-only restart met 48304. The offline
stops released both guests and neither produced a false pass.

In the separate drop both roots reported failures and recoveries before
waits. Two original runners remained at release +145 s on two connections.
Through +135 s the old node:test process added one user tick and 16 pairs
of eight-byte reads and writes. No observed old test work, children or
storage transfer. This supports 59498 for idle retention and missing
sharing only. It does not show safe reuse or a bound on exit. The single
sandbox was deleted.

## 502. Stable post-edit loss control

Use /researcher. Decision 62929, 2026-12-22: “Compare stable first”.
One isolated `0.1.812` control, not a Rust retry. Read 433, [501](../research/beta-7-post-loss.md),
[494](../research/beta-7-ssh-comparison.md) and 026 D20–21. Use the same
installed two-root, two-runner fixture as R7 post. Verify both positive
lists, registrations, bindings, completed mixed results and alerts before
killing g1. Preserve the 75 s outage, 330 s observation, read batches,
pre-repair checks and exact source-only repairs. Keep both concurrent
60 s source waits about 1.1 s after repair and the subsequent Read batches.
Record actual offsets, earlier activity and every difference. Do not force
the outcome. Stop on a missing gate. No second trial.

Show whether stable settles in time. Record listing, loss recognition,
wakes, actual guest and host identities, key and verdict, delivery count,
stop and cleanup. Separate timed-out from missing work, and prior requests
from recovery. Report a miss or ambiguity promptly. No waiver, product
or harness change in Git, user access or extra probes. Verify sandbox
deletion. Commit only `research/beta-7-stable-post-loss.md`.

### 502. Correct the disposable setup

Decision 63450, 2026-12-22. Continue the same comparison. Correct routine
harness setup failures within the approved scope without waiting for a
new decision. Preserve [the first setup miss](../research/beta-7-stable-post-loss.md),
`13584a2d96`, before edits or fault. Apply the two corrections identified
there. Keep the actual socket and identity checks, distinguish the registry
and provider identifiers, and record each predicate separately. Check the
remaining predicates against retained evidence and source before the run.
Use the first pair of batches, not later requests to finish the first edit.
Allow the pair itself to finish if stable hooks take longer. Record offsets.

Use /researcher. Same scope, readiness, fault and deadlines as 502 above.
One measured stable comparison. Do not retry a product outcome, weaken
readiness, alter TypeScript, or touch a user's environment. Preserve the
first report in Git. Update it with the corrected run and deletion evidence.

### Comparison and candidate 8 disposition

[Stable](../research/beta-7-stable-post-loss.md) and [candidate 7](../research/beta-7-package-r7.md)
both returned exit 3, not a verdict, on the repaired A source after the
same completed work and 75 s outage. Stable had ordered startup to pin
A to g1. The source waits started about 1.2 and 1.1 s after repair.
Stable reported remote loss after 382 ms. The repaired key `5a6a7539`
was unknown through three Read batches and shutdown with no provider wake.
Candidate 7 used 60.007 s, then saved a current pass 2.593 s after return
and delivered it once on the next batch. Stable's observation ended sooner.
No claim that stable would still be unknown at the Rust completion time,
that the causes match or that the Rust wait was unnecessary.

Apply D13 to the shared lack of a verdict, not to the mechanism. Proceed
with candidate 8 verification. Retain the failed wait and disclose the
longer delay. Require independent review and fresh installed evidence.
The ordinary and healthy recovery checks still require 1 then 0. For this
post-loss case require correct remote work on the original guest, a current
repair result and exactly one delivery without another named request. No
exception for a wrong or missing result, lost delivery, fallback, lease
leak or new failure. No change to release CI. No TS repair.

## 503. Post-loss source verdict

Use /worker after 398. Start with [501](../research/beta-7-post-loss.md)
and the two installed timelines. Prove where each lane first notices
loss after completed work. Test two exited hosts on one restored guest
and one healthy sibling. Avoid cumulative first delays without resetting
backoff on repeated requests, waking healthy lanes or relaxing freshness.
Keep the source wait at 60 s. Prove current verdict, one delivery and
clean stops on both Node orders. Compare paired hooks and scheduler cells.
Rust only. No change to outage policy or substitution of a named test retry.

## Candidate 8 dispatch

2026-12-22, `cand/0.2.0-beta.7-r8`, checkout and remote both
`b20115f15dd4ced4b2f3acc513bb041ed8b76a44`. CI `51054198686`, Rust
`51054198676`, parity `51054198626`, private `51054198638` (passed).
Release bundles `51054318950` dispatched once because the four changed
paths did not trigger that workflow. No tag or publication.

432 @1825.187 independent review. 435 @1825.186 both TS and Rust at
that SHA, default profile, 24 steps and three repetitions on two separate
Boats: `ref,stress` and `size-l,wt-3,load-50`. Keep any partial results.
Read the corrected stable report `79eb2d5bd6` for 502. Before 433 and
434 require all four verified archives and payload comparisons against R7.

## 504. Own only the installer fixture writers

Use /worker. R8 `b20115f15d`, review blocker. First repair of 498's new
teardown, second pass over that fixture under 61400. The reviewer proved
that after a successful linked drain a harmless sleeper with one argument
ending in the store command received SIGTERM. The fixture flattened the
process list and signalled suffix matches. Not a product installer failure.

Own `test/cli/install-ts-writers.ts`, `test/cli/install-sh-rust.test.ts`
and a dedicated test helper if necessary. Prove red then green. Remove
ambient process matching from cleanup. Prefer fixture-owned child handles
or cooperative shutdown with exact private identity. Require positive
ownership through termination and any escalation, even on failure before
ping. Never signal ambiguous, replaced or unrelated processes. Prove the
sentinel stays alive after teardown and no actual fixture writer remains.
Preserve both real writers, the late-store refusal, original deadlines,
CLI and installer. No TypeScript product, loaded-writers or workflow edits.

Disposable isolated Boat only, both pinned Nodes, paths with spaces, real
native prerequisites. Run the installer file, lint, typecheck and build.
Report any skips. No host fixture runs. Commit locally. No push until
independent review 8 finishes and its verdict is folded in.

### R8 hold

The reviewer reproduced 504 on Node 26 in isolation after the original
installer tests passed 89/89 on both Nodes. Do not publish R8. Complete
its in-flight checks and measurements. Verify the bundles and supply the
reviewer's controls, but reserve the full installed and managed repeats
for the corrected stamp. No change to release gates, host or main.

### Candidate 8 CI

`b20115f15d`, first attempts. CI `51054198686` passed all six Node 22
shards, Node 24 and 26 and result jobs. On shard 5 (`157633698984`)
the installer file had 35 skips out of 89. All three 498 cases ran and
passed. That did not cover 504. All six parity jobs passed. The four
bundle manifests match R7 on all 46 payloads including native binaries.

Rust `51054198676` failed. Both Ubuntu jobs passed. macOS `157633695681`
used `--test-threads=1`. The watcher and five `status_at` comparisons
passed, as did the removed-worktree controls. CLI: 349 passed, three
failed, three ignored. R7's direct last-second case passed this time.
The late and crossing controls passed. Serial execution did not fix the
following waits. All three returned 3, not a false pass.

- `boundary.rs:184`: first refresh expired. Another started at 1782 ms
  and took 611 ms. Checkpoints changed from pending to pass at 2454
  and 2464 ms. The plain call at 2474 ms expired. No completed plain
  status. Selection timed out unsynced at 2518 ms.
- `movement.rs:60`: Stats succeeded, the refresh at 29 ms expired and
  the pair never formed. Timeout unsynced at 905 ms. No evidence that
  the recheck ran.
- `pace.rs:117`: timeout after 6009 ms. Expected pending, got unsynced.
  The assertion stopped the test before the read cap or final pass check.

No CI retry, change of deadlines, sixth pacing repair or new push.

## 505. Serial Darwin refresh failures

Use /researcher. Static only. Explain what the three candidate 8 failures
establish. Compare the candidate 7 traces and 488–490. Start with the
relay's forwarded and expired states. Follow the first refresh, the daemon
and real runner work, any serialization, and the wait's choice of timeout
reason. Distinguish evidence of a test setup problem from work that a
real named wait also pays. Is there a single owner before polling starts?
What would disprove that? Separate the new 6 s case from the short waits.

Identify the smallest decisive observation and a repair boundary with
costs, alternatives and preserved controls. Do not assume another pacing
change, a wider deadline or a better machine. No probes, retries, product,
fixture or workflow changes. Commit only `research/beta-7-serial-refresh.md`.

### 504 verification

`727baeff98`, isolated Linux with spaces in the checkout path. The old
teardown sent SIGTERM to an unrelated child whose single argument looked
like the store command, even after both writers had exited. Reproduced on
Node 22.19.0 and 26.13.0. Cleanup now uses only the daemon child handle.
A detached store registers before CLI entry and, if orphaned, signals
itself only on seeing its own marker in the closed fixture directory.
The parent uses the recorded numbers only to check exit. No product change.

Both pins passed lint, typecheck, build and all 90 installer tests with
a real native binary, no skips. In the trace the linked drain and late
refusal did not use the fallback. Only a store orphaned by killing its
daemon before ping needed it. A deliberate pre-ping throw also left no
writers. The unrelated children survived until stdin closed. A late start
could not register after closure. Sandbox deletion completed. Two path
waits on the worker checkout returned 3 with no listing. These are local
checks, not a review or a macOS result.

## 506. macOS after Linux verification

Operator 65484, 2026-12-22: “Let's defer all MacOS. Beta will be tested
on linux first anyway and I want to make sure the core works correctly
before we fix MacOS specific stuff”. Apply this only to the opt-in
beta.7. No macOS diagnostics, repairs or reruns now. Keep the failed
[serial](#candidate-8-ci) and [parallel](#candidate-7-macos-failures)
results. [505](../research/beta-7-serial-refresh.md) did not establish a
shared cause. It also did not prove these problems are unique to Darwin.

Keep the workflows unchanged. Record each actual conclusion, including
a red aggregate if only Darwin fails. Require both Ubuntu Rust jobs,
both Linux packages and smoke tests, full Node CI, private checks, parity,
independent review and the Linux functional and correctness evidence on
the exact stamp. No exception for Linux, a shared defect, false verdicts
or a missing check on the shipping platforms. Publish only verified Linux
x64 and arm64 archives and their descriptors. No Darwin assets, main,
latest, marketplace, hub, action tag or host changes. Disclose the scope
and failures. No change to 398 immediately after publication.

After Linux feedback and 398, revisit Darwin separately. Start with the
forward, refresh and final synchronized read timings suggested in 505.
Do not assume another pacing change. Require the original deadlines,
positive and negative controls and fresh macOS CI before claiming support.

## 507. Retire the Rust loaded-hook test shell

Held, outside 504. In R8 review, after `update::loaded` on both Node
versions, one orphaned `dash` stub per run still waited for a gate in a
deleted temporary home. These were test stubs, not native owners. The
reviewer deleted the disposable environment. Separate from [500](#500-retire-the-loaded-writer-fixture-stub).
When scheduled, start at `squeal-cli/tests/update/loaded.rs`: the last
case waits for the forwarder but not its shell. Require the fixture to
release and reap both before removing its directory, including on failure.
No process-list targeting. Keep the real refusal and cutover checks.

## 508. Candidate 8 large-worktree evidence

The scheduler schedule stopped on TypeScript `size-l`, repetition 1.
Revision 19, step 23: 300176 ms, exit 3 with no verdict, 1,804 current
passes, 196 pending. All eight expected notifications passed. The two
later checks differ from candidate 7. Both got past the test and coverage
checks: 2,000 files, 14,000 passing checks and 2,000 coverage manifests.
Both failed the function counts. One shared function plus 2,000 module
functions require 2,001 each. Complexity reached that count. CRAP and
uncovered each had 2,000 qualifying states. The evidence cannot say which
functions, whether they were the same or whether results were missing or
stale. No final digest or impact result. The CLI stop returned 0 with no
daemon running. Closed database integrity passed, not completeness.

The 19 edit hashes and baseline keys matched all six passing `size-l`
legs in candidate 6. That is not a measurement of Rust on candidate 8.
All 17 remaining legs were unmeasured, including both `wt-3` backends.
Retain this TypeScript failure under D13. No TypeScript change. Neither
stress decision covers this workload.

The TS bundle and launcher matched candidates 6 and 7. After the last
hook Stop, 155 more child processes were first sampled. The last was
visible at +27.77 s. The daemon logged no registered session and was last
seen at +35.07 s, before the CLI stop first seen at +120.29 s. These
are sampling bounds, not exact exits. No recorded write or lock failure
explains the missing counts.

Compare the next Rust measurement with both failed controls and the
passing candidate 6 runs. Under D13 track any shared shortfall for Rust
work after 398. No assumption of a match before measuring Rust. No change
to the TypeScript control or the benchmark.

## Candidate 8 review disposition

[FAIL on `b20115f15d`](../reviews/beta-7-r8.md). The 89 installer tests
passed on each Node, but teardown signalled an unrelated observer after
successful installation. This blocks candidate 8. Candidate 9 stages 504
and the review at `590d00a501`. It needs its own checks and verdict.
The 15 installed controls passed, including three interruptions. They do
not replace the package and managed checks in 433 and 434.

Keep the three failed Darwin waits in 506 under decision 65484. Retain the
failed TypeScript comparison in 508 and measure Rust before drawing a
conclusion. The two orphaned shell stubs in 507 belonged to the earlier
Rust test fixture, not 498 or 500. The reviewer deleted the sandbox.

## Candidate 9 checks

Use the R8 review and 504. The repair is limited to cleanup of the
installer test's own processes under 61400. No change to product code,
installer, workflows, time budgets or scoring. Keep both
real writers before installation and both real scans in the late-store
refusal. Verify the detached writer can retire on daemon death before
its first ping. Distinguish the installer's own drain from any cleanup
that happens after the assertions. Check that a harmless process with
the same flattened suffix lives through teardown. Isolated runs only.

432: use /reviewer. Check the exact new SHA against all eight prior
verdicts. Start at the R8 delta. Include the 504 failure paths, both
pinned Nodes, earlier release checks, 502 disposition and the narrow
D15 conditions. No production or unrelated fixture edits. Send blockers
immediately. Commit only `reviews/beta-7-r9.md`.

433 and 434: use /worker. Repeat the full installed and managed checks
on the verified R9 artifacts. Use `-r9` reports. Require both Linux payload
manifests to match R8, including the native executables. Retain the
9.39.1 failure and require 9.39.5 as before. Read 501 and 502 before
the post-edit loss, and 494 before the last drop. A failed wait remains
a failure, even with a later verdict. Keep the 398 commitment.

435: use /worker. Candidate 7 and 8 scheduler runs never reached Rust.
Use the unchanged paired driver on the new stamp. Choose disjoint groups
`ref,size-l`, `load-50,stress`, `wt-3`, each on its own default Boat.
This puts Rust first in the second cell of each two-cell group by the
existing alternate order. Keep TS first on each first cell, 24 steps,
three repetitions, the same time limits, scoring and fail-fast behavior.
No extra attempts. Preserve partial evidence and notify failures promptly.
Report any unmeasured legs. Compare individual pairs on the same machine,
not timings across machines. Check 508, 493, 509 and D15 separately.

Apply 65484 above in place of earlier macOS prerequisites for all rows.
No test suppression. The only approved distribution for this round is a
Linux-first prerelease after independent PASS and the required checks.

### Candidate 8 paired reports

435 (`0519d449`) preserved both schedules against `b20115f15d` on
separate default Boats. The [scheduler report](../../../../bench/results/2026-12-22-ts-b20115f15dd4-vs-rust-b20115f15dd4-default-AMD-EPYC/INCOMPLETE.md)
retains the failed TypeScript leg above. The [reference and stress report](../../../../bench/results/2026-12-22-ts-b20115f15dd4-vs-rust-b20115f15dd4-default-AMD-EPYC-2/INCOMPLETE.md)
records all six passing reference legs. The mean score rose from 87 to 91
with overlapping ranges. Status p95 fell from 175 to 52 ms, but
PostToolBatch p95 rose from 125 to 342 ms. All nine measured Rust startup
Busy counts were zero. There was no TS stress startup to compare with
candidate 2. Neither schedule completed.

## 509. Candidate 8 stress at shutdown

**Failed.** The first Rust stress leg on `b20115f15d` missed all six
300-second waits on the same broad edits as 493. Exit 3, no verdict,
revision 19. Current passes at each cutoff: 404/404/204/404/204/204.
The first two roots each reported 96 stale prior passes, none as current.
All 48 earlier notifications matched. No TypeScript stress leg ran here.

Unlike candidate 7, **both** the live check and the check of closed copies
failed at `wt4/test/m17.test.ts`, pending at the cutoff. The benchmark
checks in order. Roots 0–3 passed, including all 192 stale observations.
The first 17 paths in root 4 had qualifying rows, six of them pending at
cutoff. The check stopped before verifying witnesses for that root. We
cannot count later failures or credit root 5. Between the last hook Stop
and the sample before CLI stop about 121 seconds later, root 4 went from
204 to 404 in `trace.executedFiles` and
was executing at the last sample. Execution counts are not current passes.
A child of its runner was still visible 122.825 seconds after hook Stop,
during that root's CLI stop (sampled from +122.423 to +123.028 seconds).
This does not identify which file it was running.
All six CLI stops returned 0 and store integrity passed. No final result
or impact check. No evidence that this was the only missing result or
that the work would have completed without shutdown.

The TS controls lost daemons earlier, not a matching closed proof. Neither
58756 nor 62579 covers this. Candidate 9 changes tests and the review only.
Do not treat another measurement as a repair. Preserve the original
reports, with no retry or scoring change.

### Decision on active work at shutdown

66144, 2026-12-22: “I lean towards defer. Since we are testing it under
conditions that TS times out and it's broken as well, right?” Yes for the
broad waits. Both [TS controls](#493-six-worktree-throughput) missed all
six deadlines. The same six edits selected the same 500 paths per root
under full load on four cores. The machines differed. Neither TS run
reached the final checks. This compares the overload, not the cause or
what would have been saved after an explicit stop.

Apply the offered deferral only to that case in Linux beta.7. Candidate 8
made progress without another request and was still working during the
explicit stop. Keep the failed waits, live check and closed check. Report
that completion is unknown. Fix with 493 after 398.

On the release build, check the hashes, selections, revisions and earlier
notifications. If the closed check fails too, identify the first miss in
the pending selection. Require progress on that root after the timeout
and evidence of work in flight when stopped, not just a live daemon.
Check clean stops, owner and writer health and store integrity. No
exception for a stall, lost work, false verdict, unrelated error, startup,
normal load, `size-l`, review or CI. If evidence is insufficient, hold.

## Candidate 9 dispatch

`cand/0.2.0-beta.7-r9` points to `590d00a501afe8b07e31dfb26066639193de36ab`.
The only changes from candidate 8 are the three 504 test files and the
candidate 8 review. No shipped code, benchmark or CI change. The isolated
Linux checks passed: frozen install, lint (three warnings and two notes),
typecheck, build, 26 shared Rust cases, then 470 focused Rust and 217
Vitest checks on each of Node 22.19.0 and 26.13.0. All 90 installer
cases ran on each, including pre-ping loss, linked refusal and both real
drains. The staged checkout had no validating daemon. The Boat was
deleted and a lookup returned 404. These checks do not replace CI.

432 `6cce7960` independently reviews that commit against the checklist
at `241054fb9e`. 435 `3cf49c95` measures TS and Rust both at
`590d00a501afe8b07e31dfb26066639193de36ab` on separate default Boats
for `ref,size-l`, `load-50,stress` and `wt-3`, 24 steps and three
repetitions each. Apply 508 and 509 separately. Results pending.

CI `51069926680`, private material `51069925979` and parity `51069925964`
started on push. Dispatched path-filtered Rust `51069994096` and bundles
`51070001254` once each on the same ref. Require exact Linux results and
verified payloads before installed checks. No publication or main change.

### Candidate 9 Linux bundles

Private job `157687620629` passed. Bundle workflow `51070001254`,
attempt 1, passed at the exact candidate SHA. Both Linux jobs
(`157687881617` x64 and `157687881628` arm64) ran the unpacked CLI,
daemon, node:test and hook. Verified both descriptors and archives,
all 46 files per platform including the binary, and `install.sh` against
candidate 8. Payloads and installer matched. Only the Linux archives
and descriptors were staged. SHA-256 of each archive:

- x64: `96c17a38ff22787726933e0ffa424fc985ea59efb88405e006030be6136bfdd7`
- arm64: `5e6a495881aedd13b886cc4cf6d80aecd788af5acf4c0857a29c7b943a9186af`

433 `4296aabc` checks installed recovery on an isolated Boat. 434
`8ca5d2cb` checks the managed guest cold and reused with the 9.39.5
fixture, one guest at a time under 44164 and 54157. Both use the staged
x64 archive. No managed fault injection. Results pending.

### Candidate 9 managed verification and parity

[434 passed](../research/beta-7-managed-r9.md) on Node 22.19.0 and
26.13.0 with ESLint 9.39.5. Both guests ran the mixed tests before a
named request. On each, B waited with no runs until A released the only
slot. The same guest then ran B. Both roots reported failure and repair
once, with no stale tests at the verdicts. Lint found the unused variable
then cleared it. Complexity fell from 25 to 1. Both guests were removed
and the registries and locks cleared. The 9.39.1 failure stands.

All six jobs passed on the first attempt of parity `51069925964`,
including both Node orders for native hooks and the clone daemon.

### Candidate 9 Linux gates

Full CI `51069926680` passed (11 jobs, three skipped). Shard 5
`157687626096` included all four installer controls. The dedicated
installer checks on both Nodes ran all 90 without skips.

Rust `51069994096` failed. Ubuntu arm64 `157687857835` passed. Ubuntu
x64 `157687858097` failed at `movement.rs:126` (511). macOS `157687857495`
failed, deferred under 65484. No rerun or release. Investigate the Linux
failures separately. Keep the 435 schedules running.

## 510. Installed Stop without an idle turn

Use /researcher. Own only `research/beta-7-fast-r9.md`. Read 012 CC1–3,
[463](../research/beta-7-silent-end.md), 464 and the R7 Fast End timeline.
Use only the retained 433 timeline, driver delta and exact `590d00a501`
source. No run or product changes. Identify what the reduced trace can
prove about Fast entry, the first exchange, deadlines, Slow, admission
and durable End. Compare the undelayed control. Separate observer cost,
missed ordering, fail-open behavior and a lost wake. State which prior
repairs would count and give the smallest discriminating check.

On R9 the 350 ms delay preceded launch. Fast returned silently after
2,044 ms of shell time. The waiter first saw Pending **after** Fast
exited. No idle key was observed. The automatic failure surfaced only
on the next batch without a restart. Neither 48304 nor the 464 repair
establishes a disposition. A fourth requester-read correction needs a
decision. Hold the remaining installed cases. No repeat for a pass.

**Second result, 2026-12-23.** Cause proved with a frozen daemon and a socket relay: only the
fast Stop records the end of a turn. Cut off, refused or with its request lost, it leaves
the session in-turn, and its waiter polls Pending to its deadline. `828121d56c` (on
beta.18): the waiter Claude starts at the same Stop records the end 2.25 s after its own
start, if the same turn is still open and no hook of the session ran since (`.going`
mark). Eight new session tests on both Node orders; six fail without the fix. Stable has
the same gap (read from source). Goes into beta.19.

**Third result, 2026-12-23.** The repair `efd16cfa40` closes the r1 note (a working session taken
for idle) and shipped in beta.19. Its [review](../reviews/beta-19-r2.md) fails on one gap: after a
late end and new activity, the old waiter leaves quietly while the next Stop's waiter has already
given up on the lock, so an idle session is left without a waiter; the next batch tells the news.
Coordinator: published, because every order starts with an end lost to a frozen daemon, where
beta.18 loses the wake outright, although the reviewer shows one order in which beta.18 still wakes.
One more repair (a waiter that printed nothing only because the session went on keeps its place)
goes into a later beta. No landing before its review passes.

## 511. Linux moving cut at the deadline

Use /researcher. Own only `research/beta-7-linux-cut.md`. Read 011 C6,
348, 488, 489 and `590d00a501`. Reconstruct Ubuntu x64 job `157687858097`
lines 1495–1533. The second checkpoints moved at 20, 161, 1243 and
1387 ms. The next Status began at 2393 ms. The fresh pair at 2484 and
2501 ms was followed by `settled/pass`, `waitedMs: 2500`. The test
requires strictly less than 2500. Distinguish relay time, proof, decision
and reporting. Check whether R9 can admit or report a late pass. Identify
the smallest deterministic counterexample and options to preserve all
existing gates, cadence and complete proof. No reruns, code changes,
experiments, CI or Darwin work. Static evidence only. A sixth pacing
repair requires the human (57743). No change to tests or deadlines.

### Candidate 9 installed result

[433 failed](../research/beta-7-package-r9.md#fail-no-idle-turn-in-fast).
Six scenarios ran. The untraced first failure woke the original waiter.
Upgrade refused a live stable waiter, installed after SessionEnd and rolled
back after real mixed results. The external overlap control showed Pending
before Fast and one delivery. The failed control did not reach that order.
The 178 Pending poll replies do not show a wake was due while still in-turn.
A Read batch delivered the failure after the source wait. A later batch
reported recovery once. No title failure reached B. Both stops and
provider releases succeeded. The isolated Boat was deleted.

Nine cases remain unmeasured, including restart, offline stop and loss
recovery. No clearance under 48304, 59498 or 502. The six fixture lockfiles
match each other, not checked against R7. Do not equate the changed test
keys with a change to the binary.

### 511 findings

[Ubuntu x64 chronology](../research/beta-7-linux-cut.md). The relay
started before the CLI. The last proof reply passed the client's time
check. The log does not time the subsequent store check or the decision.
A current selection can settle after expiry, or settle just before expiry
and sample elapsed time afterwards. Either fits the reported 2500 ms.
Neither proves a stale pass. A timeout label alone cannot prevent a
pass result. An expiry guard alone cannot meet this test's required
early success. Hold for a decision on both timing and reporting.

### 510 findings

[Fast entry analysis](../research/beta-7-fast-r9.md). The eight `pending`
tokens match Stats field names for two populated roots. They do not prove
waiter admission. The trace lacks method IDs, exact native entry, cause
of exit and evidence of a committed End. The failed run exceeded the
installed two-second shell limit but the simulated host allowed 30 seconds.
A longer traced control saved an idle key and woke. Do not assign the gap
to the watchdog, a requester collision or a lost saved key. Both the
watchdog and requester mechanisms already have three repairs. A comparison
must separate the tracing effect from changes to the order of admission.
Keep 433 failed. No product edits or new runs authorized by this analysis.

## Decision 67676: Linux repair and Stop measurement

2026-12-22. “Approve bounded repair” (512) and “Measure only” (514).
One sixth wait correction, not a deadline extension. Keep 489's single
planner. It knows movement and measured cost, but after a moved recheck
it can spend a full second and leave room for only the last estimate.
Schedule the last check earlier in that case, with one timestamp for the
completed decision and its elapsed report. A faster loop or treating the
RPC time as completion would leave the local check unprotected. Preserve
every existing time, read bound and genuine test. No seventh correction.
No hook fix, trace waiver, TypeScript or macOS work. Hold the next push
for the full R9 verdict, both blockers and 435. Require new exact gates,
review, installed proofs and paired measurements on a repaired candidate.

## 512. Bound the last moving read and verdict

Use /worker. Repair only R9 `590d00a501` Rust CLI `src/status_wait/`
and additive tests under `tests/status_wait/`. Read 011 C6/C15, 032 D15,
[511](../research/beta-7-linux-cut.md), 348 and 489. Prove 511's proposed
counterexample first. In `Pace` consider one earlier read after repeated
movement when a normal gap loses a measured slot. Keep an opportunity for
later publication. No recurring cadence change. Use one real decision
instant after local proof for named waits. No verdict without timely
proof. Keep text, JSON and exit consistent, including at equality. Preserve
reasons, per-file evidence and known failures. Stop for a contract choice.

Prove timing, marker crossing, delayed reporting, rekey, permanent
movement, snapshots, focus, read caps and ordinary cadence. Both pinned
Node orders on isolated Linux, matching runner host, focused 489 tests
including actual deadline, 9/62 and manual controls, Rust fmt and strict
Clippy. Report any changed expectation before editing it. No weakening,
extra loop, new protocol, added timer or backdating. Parent owns 435.

## 513. Challenge the Linux deadline plan

Use /researcher. Static early challenge only, not a verdict. Own only
`research/beta-7-wait-challenge.md`. Read 512, 511, 489, 011 C6/C15,
032 D15 and R9. Find the smallest case where reserving a second slot
makes publication less visible, breaks a read cap, or changes the wrong
verdict. Check equality, store or marker movement after proof, an earlier
timely failure, public reason vocabulary, text/JSON/exit, focused and
snapshot calls. Distinguish the existing contract from a new choice.
Send actionable cases immediately, with a check for each. No product
runs, fixes, CI or experiments.

## 514. Measure Fast entry on Linux

Use /researcher. Own only `research/beta-7-fast-comparison.md`. Read
[510](../research/beta-7-fast-r9.md) and [433](../research/beta-7-package-r9.md).
One isolated comparison on one disposable Linux Boat. Same installed R9
bytes, fixture, active linked roots and 350 ms prelaunch delay as `fast`.
Compare minimal observation with the late descendant trace. Keep launch
order, timeouts, workload, host policy and observation windows identical.
Do not add an admission barrier. Record actual ordering, native deadline
and last accepted operation where observable, durable idle key, verdict,
vote and cleanup. Bound what cannot be observed. Compare keys and locks.
Do not count a missed ordering as targeted coverage. Keep the original
failure even if both controls wake. No repair, repeat for green, further
433 scenarios, restart, injected fault, tracing outside the isolated
fixture or changes to product bytes. Send measurement plan before running.

### Independent review 9

[FAIL](../reviews/beta-7-r9.md), `590d00a501`. B1: the Ubuntu x64 named
wait missed the strict deadline. 511 separates the clocks. 512 and 513
address timing and verdict consistency under 67676. B2: uninterrupted
installed Stop missed idle delivery. 510 and 514 investigate. No proof
of a lost saved key. No restart exception. The 504 installer repair held
on both Nodes. In the independent installed controls, 15 cases armed,
two did not. No additional blocking finding. The cutoff for this report
was 14:05 UTC. Complete the separate 435 evidence even on this failed SHA.

### 514 setup before measurement

The first isolated setup stopped before any edit, Stop or late trace.
Both roots had ten keys. B reported `degraded-disk` at 13 ms per sync
against the 10 ms limit. The policy warns but permits work. The original
fixture requires both roots awake. Keep that precondition and the failed
setup. Both CLI stops and releases succeeded, with no leases, consumers,
runs or results left. Under 63450 correct only the environment for the
unrun comparison after cleanup. Keep the same strict checks on a fresh
Boat. No new trial after a measured result.

### 513 challenge disposition

[Static counterexamples](../research/beta-7-wait-challenge.md) sent to
512. Preserve the later launch where feasible. Publication at 2457 ms
can fall between two selection reads just 2 ms apart. Count actual starts:
a single early read can break the cap. Even R9 can make nine starts with
variable costs assigned by index. Test that sequence too. Both Node orders
reproduced the nine red timing and decision checks before the repair.
The named decision must include focus and failure classification before
sampling, not formatting. The published reasons are a closed set. Leave
the late-only reason undecided pending the operator's contract choice.

### 514 measurement result

[Both cells](../research/beta-7-fast-comparison.md) saved the exact key
and woke once before the named wait. The minimal Fast shell took 62 ms,
the traced one 141 ms. Only the traced cell established Pending before
Fast Admit. It also showed the silent Answer within budget, the saved
idle turn and a confirmed positive vote after completion. Neither cell
lost a title or duplicated its report. Same generated locks and matching
key prefixes as R9. Both Boats were deleted.

This does not explain the 2,044 ms miss. Do not infer tracing caused it
or that a watchdog, requester or wake repair would prevent it. R9 remains
failed. No further diagnostic run, hook change or exception under 67676.
Keep B2 open for independent assessment and the complete 433 matrix on a
corrected candidate. Require the exact order, real idle key and single
delivery, preserving the original failure separately.

## 515. Missing stress recovery at step 4

Use /researcher. Static diagnosis only. Own only
`research/beta-7-stress-recovery.md`. Read 435, 493, 509, D15 and the
R9 (`590d00a501`) benchmark and hook sources. The first Rust stress leg
recorded no recovery push for `wt5` step 4 (`m135`), then a settled pass
at revision 4. This is a separate correctness failure, not a broad edit
or a restart. Hold the candidate.

Use the saved lines from 435. Check the original failure, delivery text,
identity, order, time bounds, later steps and the matched path on other
runs where available. Which operations can read or consume a recovery?
What would distinguish slow execution from a lost notification, an
unobserved hook result or a scoring error? Trace the narrowest explanation
supported by evidence. Identify applicable repair counts, the smallest
discriminating check, risks and cost. Do not equate the named wait with
a push or infer publication time from its answer. No new runs, product
changes, benchmark changes, retries or deferrals. Report blockers early.

Also check step 8 on that worktree: no failure push for `m223`, then a
settled failure at revision 7. Check whether one break in session continuity
could explain both misses. Keep the two delivery obligations separate.

### 515 interim result

The first Rust stress leg delivered 41 of 48 pushes. Five worktrees
received all eight. `wt5` had no SessionStart text, registered on the
first PostToolBatch, received the failure at step 3 and missed all seven
later pushes (4, 8, 9, 13, 14, 18, 19). Every corresponding wait settled
correctly. Before step 4's wait, 54 consecutive PostToolBatch calls
returned zero with no text. The first two took 1834 and 1841 ms. The
session field did not change. That does not prove consumer identity,
accepted output, a lost ticket or the time a result was saved.

## 516. Does one late silent write block later pushes?

Use /researcher. One test-only reproduction on isolated Linux, not a
repair. Own only `research/beta-7-silent-write.md`. Read 515. On a scratch
copy of exact R9 add a temporary Rust daemon test beside `tests/service/`
using existing writer gates. Start with `settlement/sides`, `prelude/races`
and the ordinary live boundary. Pay a prior failure. Delay completion of
a silent PostToolBatch write beyond its ticket deadline. Prove acceptance
before expiry, actual durable outcome and drain, then check whether the
same registered consumer can see a recovery and a subsequent failure.
Compare a timely control and an independent consumer. Distinguish stale,
refused, ambiguous and confirmed. Separate a delayed guarded no-op from
a committed write. Check after offer expiry. No changing production code,
forcing receipt state, benchmark rerun, Stop experiment or blind replay.

Use one disposable Boat. Save the exact test patch and logs for the
parent, not in product files. Report the first result and limits. This
can establish a mechanism, not attribution to `wt5`. Stop if existing
gates cannot exercise it. No deadline changes or retries for green.

### Decision 68546: late verdict

2026-12-22. “Yes, add deadline”. This resolves the open 512 and 513
question. An otherwise decisive Rust named wait whose decision finishes
at or after expiry gets `timeout/none/3` with `reason: deadline` under
[D15](../spec.md#d15-which-differences-matter-2026-12-13). The daemon may
already have stored its pass and every file may be current. Neither
`unsynced` nor `pending` describes that case. Existing no-verdict reasons
stand. Use the same timestamp for the deadline and elapsed time. No late
pass or failure, no hidden evidence, no clamping and no penalty for a
slow renderer. Keep `--check` in advice. Test both sides of equality.

Document the extra reason in the native prerelease notes. A consumer
that validates a closed list must allow it before switching. The native
archive contains no copy of the stable skills. The TypeScript reference,
plugins, commands, flags, settings and defaults stay unchanged. No waiver
of the Linux timing assertion, 433, 435 or independent review.

### 512 and 513: staged result

`2d4edabff7` on R9, staged with the R9 FAIL review and D15 at
`7375b0df91`. Sixth correction to named wait timing, not a Linux CI
pass. Both Node hosts failed all nine deterministic R9 controls. The
[challenge](../research/beta-7-wait-challenge.md) showed why moving the
last launch earlier alone could miss a publication at 2457 ms. After a
second moving cut with little slack, Pace can fit one earlier read and
keep the old later target if feasible. No second immediate retry. R9
could make nine reads with variable work. After movement the ceiling is
`max(8, 2 * floor(wait seconds) + 4)` paced passes counted from the first.
The floor preserves short waits after an overestimate. Discovery, wake,
ask and promotion can spend time outside this count. Arbitrary cost or
wake delays can still exhaust the budget. The decision uses the clock
once after classification. No rounding before the eligibility check.

The first cap also limited steady polls (31 passed, one failed on Node
26). It now applies only after movement. The new reverse rekey test first
blocked a proof until it expired. The command returned the right new pass,
but the test lacked its required first reply. It now moves the first proof
and changes the key between cuts, checking the old failure and fresh pass.
No existing assertion relaxed. On the final bytes, `cargo fmt` and strict
Clippy passed. `cargo test --locked -p squeal-cli` on Node 22.19.0 and
26.13.0 passed 53 status units, 34 CLI status and deadline tests and the
three ignored reader controls run explicitly on each. New keys seen by
2060.805 and 2030.310 ms, reported waits 2103 and 2078 ms. Affected status
on all 11 paths: exit 3, remote dormant, tests not listed. Separate from
CI, independent review and installed checks.

### 515: retained stress evidence

[Static review](../research/beta-7-stress-recovery.md) checked all 468
wt5 rows against the archive at `28e233f52c`. All 432 hooks after the
step 3 failure returned zero with no recognized text, including Stop.
The 72 notifications count committed transitions, not delivery. No
receipt or preflight trace survives. A timed-out write could keep one
consumer busy. This is a hypothesis, not a finding about that run.
All six broad waits returned no verdict. Both later live and closed
checks proved 3,000 current passes without another request. That does
not cover the missing registration header or the seven missing pushes.

### 516: no result

The runner stopped the research task on a safety flag. No test result,
patch or report was delivered. The worktree was clean at its baseline.
No Boat created during the task was present on the account list at
15:12 UTC. Do not retry the stopped experiment. The 515 hypothesis is
unverified. Do not attribute the seven misses to one mechanism or weaken
the rule that an unknown write outcome is not cancellation. Hold R9.

## 517. Count ordinary delivery outcomes under stress

Decision 70562, 2026-12-22: “Diagnostic only (recommended)”. Use
/researcher. [515](../research/beta-7-stress-recovery.md) has the R9
failure and the limits of existing evidence. On a disposable local ref
from `590d00a501`, add only test-build Rust counters. Count registration,
refusals, write outcomes and delivery by synthetic worktree. Prefer
bounded in-memory counters read with existing passive Stats samples.
Check what the unmodified harness actually retains. No private content,
hook text changes, new requests, changed decisions, forced delays,
replays or retries. Do not resume 516. Submit design and exact diff for
inspection before provisioning. Wait for the coordinator's go.

One normal paired stress run on one default Boat via the exact R9
`bench/boat-run.sh`, TS R9 and diagnostic Rust, default profile, 24 steps,
one repetition. Keep all deadlines, order, harness and scoring. No
separate build run. Report all failures and skipped legs. Compare header,
first push, later failures and recoveries with the recorded verdicts and
counters. Distinguish attempted output from delivery. Preserve raw results
and both SHAs. Own only `research/beta-7-delivery-counts.md` and this run's
results and trend entries. Do not integrate the diagnostic ref. No
production change or waiver, even on a clean run.

### 517 dispatch

Decision 70707, 2026-12-22: “Include lead-in (recommended)”. Run one
`load-50` pair before the single `stress` pair. The unchanged R9 scheduler
alternates which implementation starts each cell. With stress alone a TS
failure would end the run before Rust. Keep every failure and mark any
unrun legs. No second attempt. Worker `5e619e30` owns this diagnostic.

The local Rust ref is a direct child of R9 with 49 aggregate counters
per receipt book. Passive Stats snapshots do not establish event order
or show that a user received a message. The full-index diff SHA256 is
`005ddcf2daafc12f778a9b1683e9a61187d086dd3058118df182a414e5cc8de7`.
The 29 harness files match R9. Do not ship or merge this ref.

```sh
export GIT_NO_REPLACE_OBJECTS=1
bench/boat-run.sh --ref 590d00a501afe8b07e31dfb26066639193de36ab --rust 1efeab21604714beb31d79eabeea3a43fc509785 --profile default --cells load-50,stress --steps 24 --repeat 1
```

### Candidate 9 paired results

**Hold.** On `590d00a501` the [first Rust stress leg](../../../../bench/results/2026-12-22-ts-590d00a501af-vs-rust-590d00a501af-default-AMD-EPYC/INCOMPLETE.md)
failed. See 515 for the missing SessionStart header, 41/48 pushes and
six timeouts. All six started with zero startup Stats Busy replies. The
last worktree began its broad edit about 295 seconds after the previous
one. No wrong verdict observed. Later live and closed checks passed, as
did the six stops and store integrity. No TS stress leg ran. Neither the
previous stress deferrals nor diagnostic 517 turns this into a pass.

[Three worktrees](../../../../bench/results/2026-12-22-ts-590d00a501af-vs-rust-590d00a501af-default-AMD-EPYC-2/RESULTS.md): 18 sessions, 144/144 pushes and nine
Rust stops passed. No evidence that a stop coincided with expiry (474).
[Reference and large](../../../../bench/results/2026-12-22-ts-590d00a501af-vs-rust-590d00a501af-default-AMD-EPYC-3/RESULTS.md): 12 legs, 96/96 pushes. All six
large legs verified 2,000 current passes at revision 19, 14,000 checks,
none inherited, 2,000 manifests, 11,920 parts and 2,001 each for complexity,
CRAP and uncovered. The 19 edit hashes match R6 through R8. R9 keys match
between implementations but differ from the earlier runs. Cause unknown.
This addresses the comparison in 508, not the failed TS runs on R7 or R8.

Matched means, TS to Rust. Scores improved but tool batches got slower.

| Cell | Score | Status p95 ms | PostToolBatch p95 ms |
|---|---:|---:|---:|
| ref | 83 to 91 | 219 to 57 | 148 to 353 |
| load-50 | 74 to 90 | 287 to 73 | 258 to 657 |
| wt-3 | 71 to 91 | 260 to 81 | 224 to 627 |
| size-l | 66 to 78 | 266 to 167 | 301 to 1,362 |

### 517 result

**Hold.** The [diagnostic](../research/beta-7-delivery-counts.md) separated
two failures. On wt3 the header appeared but all eight pushes were missing.
All eight direct queries were correct. One silent Main write returned an
uncertain result. The daemon refused 500 requests because a write was
marked in progress, 484 of them before reading the news. An Edit peek fits.
No ordinary batch completed the read needed to submit a silent write.
The counters cannot identify the exact call, the saved state or the cause
of the original R9 failure.

On wt5 startup reached header collection but made no offer. The first
batch registered and all eight pushes arrived. Both load-50 legs passed.
Rust stress failed, five broad waits timed out and TS stress did not run.
All 3,000 files were current after shutdown. Keep 435 and 517 separate.
No rerun, product change or waiver.

### Decision 71425: bounded receipt recovery

2026-12-22. The operator approved one bounded Rust repair, independent
challenge and a separate read of the startup evidence. This is the first
repair for a receipt left busy by an ambiguous write after settlement
(103), not another change to requester admission, hook budgets or Stop.
Use [517](../research/beta-7-delivery-counts.md) as evidence, not proof
of the call or the cause of [435](../research/beta-7-stress-recovery.md).
Work from `590d00a501afe8b07e31dfb26066639193de36ab`, not the diagnostic.

Only a later request for the affected consumer may recover it. Exclude
conflicting changes, prove prior writes have finished and read saved state
before deciding anew. Never guess a result, replay the write, clear a live
writer, reset a sibling or extend the deadline. Stop if existing lifecycle
rules cannot provide this. No 516 retry, TypeScript change, startup or Stop
fix, new benchmark, push, waiver or release. R9 remains failed.

## 518. Recover one blocked consumer

Use /worker. Repair. Read 032 D3, D5, D13–D15, 011 C9, decision 71425
and the daemon's `settlement`, `receipts` and `lifecycle` notes. Start
at `settlement/mod.rs` where a lost reply skips `finish`. Distinguish an
ambiguous write from one still being settled. On later ordinary live
entry, check identity and exclusion, revoke only the affected pin, drain
outside locks and restore only from validated durable state. Retain the
fence across interrupted recovery. Preserve active waits and owed news.
Propose the plan before editing. Raise any crossing first.

Own only the necessary Rust daemon receipt, settlement and live service
files, local notes and focused tests. Regress on R9 first. Prove late
committed and unapplied writes, no double delivery, normal delivery,
sibling progress, invalidated identities, failed drain and competing
requests. One disposable Linux Boat, focused checks per Working rules.
Future paired group `@hooks` (ref, wt-3, stress) with 435, not now.

## 519. Challenge receipt recovery

Use /researcher. Independent read-only challenge of 518 against 71425,
032 D3, D5 and D13–D15, 011 C9. Start at `receipts/submission.rs` and
follow a dropped reply through the next live request. Find minimal races
and checks for stale pins, active writers, lost or duplicated news,
concurrent waits, interrupted drains, retirement and sibling progress.
Distinguish Main, side and turn state. Can the existing lifecycle rules
support this scope? Send counterexamples early. Record parity, evidence,
limits and tests in `research/beta-7-recovery-challenge.md` only. No
execution experiment or verdict.

## 520. Locate the missing startup header

Use /researcher. Saved evidence only. Compare the wt5 SessionStart and
first batch in 435 and 517 with successful controls. Read 032 D15–D16
and 011 C9. Trace R9 `service/hooks/drive/boundary.rs` from successful
Open through collection, offer and output. Which paths can account for
517's missing offer? Distinguish startup from later registration and
from receipt blocking. Identify the smallest discriminating check and
any contract issue. Own `research/beta-7-start-header.md` only. No new
measurement, product change or waiver.

### 518 scope after early challenge

[519](../research/beta-7-recovery-challenge.md) examined R9, not the repair.

A failure can reach the host before the daemon receives its positive
vote. If that write never takes effect, a fresh read still shows the old
pass. Another offer would repeat the failure. A later pass could instead
hide the missed recovery. Do not recover displayed offers, side writes or
immediate actions. An empty report slot does not prove silence.

For 71425, identify a standalone silent Main write at its ordinary origin
(Edit peek or ordinary news), not from the next request or a Busy refusal.
Keep Stop callers and turn changes out. A live report or wait, including
a checked-out poll, prevents recovery. Do not transfer a token. Test
progress after cancellation or expiry. This does not resolve a wake owed
while a wait remains live.

Test native preflight, not just direct admission. Keep the original prior
through the drain. To let siblings enter, reserve the exact slot while
releasing clone-wide exclusion. Neither lookup nor enrollment may bypass
the reservation. Recheck under exclusion before restoring. Even the same
durable generation can have a different live pin after a raced expiry.
These are implementation constraints, not evidence that R9 passed.

### 520 result

**Hold.** In [the saved runs](../research/beta-7-start-header.md), the
three missing headers were the only Starts whose estimated intervals
overlap a peer hook (42 Starts). Those intervals include process startup
and callback delays. They cannot establish what ran concurrently inside
the daemon. The diagnostic reached collection but did not make an offer.
Changed shared inventory could invalidate the read. The exact branch and
whether the unmodified candidate failed there are unknown.

The first batch showed the header after the first edit. This does not
meet the SessionStart requirement. Also distinguish the inherited roots'
zero current files in the header from the 500 in the baseline. Do not
infer a lost result or parity from that display. No new run or fix in 520.

### 518 result

Staged locally as `523249d61c`, not pushed. Source `42e5f1a2ec` on R9.
The 17 changed files and full 865-file daemon manifest match the tested
bytes. The earlier 512 CLI files match their own tested bytes. This is
not a test of the combined build.

The active-turn regression failed with Busy at native EnginePreflight on
R9. An earlier idle fixture also returned Busy. It stays a negative control:
a write that can advance the turn is ineligible. With the repair, both a
late commit and an unapplied write allow a later ordinary request. The
recorded view test paid a failure, observed one recovery, then silence,
then a distinct failure. The runner stub returned Unavailable on a live
follow-up. The durable registration check proves payment, not a live push.

[519](../research/beta-7-recovery-challenge.md) supplied the counterexamples.
Controls covered original stamped admission, a late epoch change, expired
restoration, same-generation replacement at the receipt boundary, competing
claims, sibling entry, cancellation, expiry and both lost positive vote
outcomes. Side and immediate writes cannot opt in. Queue refusal, failed
reads and failed re-entry leave the slot fenced by construction. Not every
failure was injected. No wake guarantee with a live overlapping wait.

One disposable Linux Boat, Rust 1.100.1, each Node PATH (22.19.0, 26.13.0):

```sh
cargo test --locked -p squeal-daemon --features dev-harness --lib --test hooks_and_settlement -- driver::control:: idle::admission:: receipts:: settlement:: test_news::accepted_silent_pass --test-threads=1
cargo fmt -p squeal-daemon -- --check
cargo clippy --locked -p squeal-daemon --all-targets --all-features -- -D warnings
```

Each test run passed 57 library and 55 integration tests, five ignored.
These are Rust fixtures, not two live host runs. Formatting and strict
Clippy passed, including a separate `daemon-allocator` check. Extra strict
Clippy without features failed in untouched `socket/message/js_routes.rs`
(`test_settings` gated out) and `registration/handle.rs` (dead code).
No baseline comparison for that failure. Both affected Squeal waits gave
no verdict. Boat deletion verified. Neither 435 nor 517 was repeated.

## 521. Startup during a peer publication

Use /researcher. Decision 72487, 2026-12-22. One focused test-only fixture
on one disposable Linux Boat. Use `git archive` of R9
`590d00a501afe8b07e31dfb26066639193de36ab`, not the coordinator's Rust.
Read [520](../research/beta-7-start-header.md), 032 D15–16, 011 C9 and
012 CC2. Start at `service/hooks/drive/boundary.rs` in `squeal-daemon`.

Compare the same peer inventory publication before the target's Start
read versus between that read and its inner recheck. Keep target inputs
unchanged. Use a real scratch store and existing test seams. Record the
first failed check and refusal, time left, changed growth or trusted walk,
registration debt, offer and payment. Does a later batch deliver once?
Explain the inherited roots' zero current files versus 500 at baseline.
Separate verified fixture behavior from possible causes of 435 and 517.

Keep production logic, deadlines and guards unchanged. No other experiment,
benchmark, repair, push or release. Preserve the test-only patch, commands,
hashes, failures and sanitized output outside Git. Verify cleanup. Own only
`research/beta-7-start-fixture.md`. Report limits rather than forcing a miss.

### 521 result

[The R9 fixture](../research/beta-7-start-fixture.md) reproduced a missing
Start header and primer. A linked checkout published the same paths under
a different key. The target file, key, revision and inventory growth stayed
unchanged. The daemon correctly stopped trusting the earlier paths. Its
inner recheck refused the stale read with 1,714 ms left. It made no offer.
The first batch replaced the consumer generation, offered registration and
cleared the debt on acceptance. The second batch stayed silent. Publication
before the read allowed an unconfirmed header at Start, not a live claim.

One observation per order in separate stores. The keys differed between
stores. This was an offline service fixture with simulated acceptance, not
a host run. The inherited count explanation comes from source only. Neither
435 nor 517 recorded the failed comparison. Keep R9 on hold and keep the
guard. Decision 72487 authorized no product change.

The retained patch reproduced the 2,616-file Boat input digest on a clean
R9 archive. The focused test passed as an observation, not as a startup
acceptance test. Boat deletion verified. Both affected report waits gave
no verdict (remote dormant).

## 522. Real Cezar release check

Use /worker. Decision 73344, 2026-12-22. Freeze beta.7 on R9
`590d00a501afe8b07e31dfb26066639193de36ab`. Use the verified Linux x64
package from `51070001254`, not local source. Follow [434 isolation](../research/beta-7-managed-r9.md)
and [433 rollback](../research/beta-7-package-r9.md). One private Proxmox
guest at a time. Never use live checkouts, installations, guests or leases.

Fresh clone of `hearsay-tools/squawk` main at
`a4eb4d54469b8e3676287a9e6bed5c35d603933e`, two linked worktrees, actual
config and locked dependencies. Show Vitest and node:test listing. Exercise
both roots and both runners with real, narrow edits. Prove automatic remote
execution before any manual run, correct failures and fixes, installed
hook delivery once each to the right session, no repeats on the next batch.
Verify actual rollback to 0.1.812 in the isolated install and usable results.
Preserve times, commands, versions and cleanup evidence. Stop on product
failure. No repair, selective rerun for green, real project changes or push.
Own only `research/beta-7-cezar-r9.md`. Report early.

### Decision 73344: frozen Linux beta.7

2026-12-22. The operator chose the unmodified candidate 9 above. If 522
fails, stop and report what failed in Cezar. No repair round. If it passes,
publish that commit as an opt-in GitHub prerelease without a further vote.
Only Linux x64 and arm64 archives and descriptors. No main, latest, stable,
hub, marketplace, install or live checkout changes.

Disclose the failed 2,500 ms Linux check and review, the missed idle alert,
silent sessions and missing startup under six-worktree load (recommend at
most three), the nine unmeasured installed scenarios and no macOS. These
are accepted limitations, not successful checks. See [D15](../spec.md#d15-which-differences-matter-2026-12-13)
for beta blockers. Keep 512 and 518 out of beta.7. Record the 521 finding
for later. Start candidate 10 as beta.8 after publication, 398 first.

### 522 result

**Stopped. No beta.7 release.** [The isolated Cezar check](../research/beta-7-cezar-r9.md)
found an affected Vitest file without a usable result in both trials.
The edit selected `packages/cezar/src/cli-references.test.ts` four times
per trial, twice alone. It had no verdict and nothing pending. The run
label `completed` includes cancellation. We do not know whether this
file finished or why no result was saved. This is a normal-use gap,
not the accepted six-worktree overload.

A listed 2,471 files. Vitest and node:test ran automatically. The induced
failure reached A once in the observed batches, never B. The first driver
stopped on an extra no-wait snapshot returning no verdict. In the fresh
trial the next Read, not Edit, reported the failure. The driver stopped on
that ordering, which 73344 did not require. No duplicate observed. Neither
trial reached the fix, B's edit or rollback. Those checks remain unverified,
not failed. Both guests and disposable trees were removed. No repair round
or beta.8 start.

## 523. Save the result of a test that lists directories

Use /worker. Shape: repair. 2026-12-22. Baseline candidate 9 `590d00a501`.

**Cause, read from source, to be shown by a failing test first.** `Evidence::covered`
in `rust/crates/squeal-engine/src/outcomes/report.rs` returns `Unstable` for
every report with a `recursive` directory read, and for every remote run
that listed any directory. No rerun can change that, so Squeal runs the file
again, gives up and saves nothing. `tests/keying/accept.rs` pins the refusal
as "unsupported". The stable keeps a recursive listing as the listing of
each directory below it (`inputsOfReads`, `src/core/scheduler/observed.ts`)
and accepts the result when those inputs did not move.

**Outcome.** Such a run saves its result, local and remote, when the
selection's key already covered every listing it read, including each
directory below a recursive one, and nothing moved during the run. A run
that first learns the inputs may still rerun once.

Keep the proof at both ends: same names digest at selection and after the
completion pass, any intervening listing change still refuses. Remote runs
need the lane's existing tree proof as well. Check how the stable treats
`rewritten`. Include it only if it is the same few lines, otherwise report it.

Own `squeal-engine/src/{outcomes,keying,assembly}` and the tests. Done when:
a local and a routed remote test, each with declared directory inputs and a
recursive read, fail on candidate 9 and pass; a file added below the listed
directory during the run is still refused, also when it is reverted; the
crate's tests, fmt and strict Clippy pass on Boat.

### 523 result

Fixed in `8d26db0af5` on candidate 9, pushed as `cand/0.2.0-beta.7-r11`.
Wider than the lead: a local flat `readdir` was never saved either, because
a quiet local run ends in `verify_tier`, which leaves the epoch alone while
the listing proof demanded a later one. Containers lost their listings when
the current key was rebuilt. On candidate 9 the new tests got `Stale,
Unstable, Unstable`; now `Stale, Accepted`. A file added, or added and
removed, below a listed directory during the run is still refused, local
and routed. On Boat: all squeal-engine tests including ignored ones, 59
squeal-daemon journal and inventory tests, fmt and strict Clippy pass.
No real guest or Docker in these tests. Rewritten reads: row 526.

## 524. Correct the Cezar check driver

Use /worker. Shape: finish. 2026-12-22. Same isolation as 522, private copy
of its driver. Fix the two wrong expectations (522 result). Add: a saved
result for `packages/cezar/src/cli-references.test.ts`, the fix reported
once, an edit and its fix in the second worktree with node:test, and an
actual rollback to 0.1.812. Also list every file that ran and has no saved
result. Try it on the candidate 9 package, which is known to fail the first
of these. That run tests the driver and looks for later failures early. It
is not a release check.

### 524 result

The corrected driver ran end to end on candidate 9 (21 minutes): the saved
result steps failed as known, everything else passed, including the real
rollback. Besides `cli-references.test.ts`, `pid-file.testkit.test.ts` had
no saved result. Private driver copy: `cezar-check-r11`, with its README.

Then on r11 (`8d26db0af5`, packages from workflow run `51158744254`), once,
2026-12-22 21:23 to 21:41 Warsaw: every step passed up to and including the
rollback, and all 10 files that runs selected had a saved result. The run
was then stopped from outside by a cockpit restart, during the first edit
on the restored stable. So failure and fix on the restored stable were not
seen in this run. Guest, locks and trial tree removed.

| Saved result to alert, seconds | Candidate 9 | r11 | Stable 0.1.812 |
| --- | ---: | ---: | ---: |
| A failure | 6.4 | 7.6 | 1.9 |
| A fix | 68 | 74 | 1.6 |
| B failure | 68 to 185 | 60 | 2.0 |
| B fix | 69 to 169 | 133 | 1.5 |

On r11 42 of 50 batches during a run were cut at 1.8 s, and 6 of 23 with no
run active. So 523 did not remove the delay. r11 is not published: row 525
is on the blocking list. CI on r11: `ci.yml`, parity, packages and Linux
arm64 passed. Linux x64 failed one test, `a_cut_moving_on_every_read_to_the_
deadline_is_no_verdict`: the answer was right (exit 3, timeout), but the
last read ended 3 ms after the limit, which the test does not allow for.

## 525. Batch hooks run out of time while tests run

Use /worker. Shape: survey, then repair if small. 2026-12-22. Baseline
candidate 9 `590d00a501`. Found by the first 524 run on Cezar (2,471 listed
files): while a test run is active, most PostToolBatch hooks end at the
1,800 ms budget (`squeal-cli/src/hook/mod.rs`) and print nothing. An alert
came 65 to 185 s after its result was saved. With no run active a batch
still takes 1.3 to 1.5 s. A worktree with no listed files answers in 0.02 s.

**Outcome.** Name what a batch waits for, with timings per phase, on a
worktree of about 2,500 listed files with and without an active run. Then
make a batch deliver a saved change while tests run, well inside the
budget. No longer budget, no weaker freshness or once-only rule.

Stable 0.1.812 on the same tree is the comparison. Done when a test shows a
saved failure delivered on the next batch during an active run in a large
worktree, failing on candidate 9.

**Result, 2026-12-22.** `bcbec8b419` is published as 0.2.0-beta.7. Cezar
check on its package, 22:46 to 23:06 Warsaw, load 6 to 20 on 16 CPUs: all
required steps passed. Saved result to alert: A failure 7.0 s, A fix 6.3 s,
B failure 87.1 s, B fix 64.4 s (r11: 7.6, 74, 60, 133; stable in the same
run: 2.1, 2.1, 2.3, 1.6). Batches cut at 1.8 s while another run was active:
A fix 7 of 12, B failure 12 of 15, B fix 9 of 12; stable 0. The worker's own
sample (n=4) has 18 s against 20 s for r11, so no better on average. The
goal of this row is not met. What a cut batch waits for: a run whose tests
ended but which is not settled, while Squeal asks the lane again for files
and environment and rekeys all files (46 s after 33 s of tests in one probed
run). Next candidates, best first: a directory a run reads for the first time
lists everything (`listing/`); an edit that cuts a run drops its runner's
walks, and sometimes ends the run as crashed with a cold listing of 80 to
95 s (cause not traced); the first listing runs twice after a start (cause
not investigated).

**Second result, 2026-12-23.** Published as 0.2.0-beta.17 (numbers above). Third part, for
beta.18: a test file's first run in one worktree commits reads the shared store did not
have. `journal/shared.rs` `publish` then sets every key of the project to NULL in every
other worktree, and their engines list everything again without the kept walks: 9.6 to
9.8 s in the model, 9.0 of it asking the lane. Those reads enter only that file's key;
startup reads and glob listings reach further. Plan: withdraw only the files the growth
reaches, the whole project when in doubt. No key format or schema change.

## 526. Save the result of a test with scratch files inside the repository

Found by 523, not fixed there. A test that creates and removes an ignored
directory inside the repository (`mkdtempSync('scratch-')`), reads a file a
child process wrote there, or writes a temporary file into a tracked
directory it lists, never gets a saved result in Rust. The stable saves it
after one run: it counts only files git tracks as rewritten and leaves the
run's own scratch out of the inputs (`scratchOf`, `trackedRewrites`).
Seams: `squeal-engine/src/outcomes/report.rs`, `covered`. Also tell the
user when a file is given up, as the stable does.

Result, 2026-12-22, from @1773: `cand/032-526` = `02657d97aa` on r13, review
PASS (`reviews/wave-161.md`, `wave-161-r2.md` on main); Linux CI running, the
Cezar check not run. For the release notes: a test that leaves its scratch
file behind stays refused, with the reason shown (stricter than the stable).
Each run sent reads the directories: 21 ms at 2,700, 126 ms at 20,000. As in
the stable, a file another process creates during the run, which the test
reads, rewrites and deletes, cannot be told apart. `cand/011-500` =
`efb7461016` sits on top as a separate beta: a full run still open when
Squeal is upgraded ends abandoned and must be requested again; a scratch file
in a directory a covered test lists still ends the checkpoint.

## 527. An edit during a remote run waits for the whole run

From @7127, 2026-12-22, read from source and not reproduced. The second
listing and the backlog cut of [beta.5](../research/beta-5-r6-busy.md), which
let an edit start before a running backlog tier ends, exclude routed hosts
(`squeal-engine/src/assembly/drive.rs`, "Never a routed or remote host" and
the `!f.routed` conditions). So on a remote pool an edit made while tests
run waits for them. The Cezar driver edits only when nothing runs, so its
times do not show this. First measure an edit made during a run on r13
or later against the stable, then decide.

## 528. A lock file that is being deleted refuses the call

Found by r13's Linux x64 Rust job (run 51176330409, 2026-12-22):
`reverted_on_disk_is_not_changed_since` got exit 3, "no verdict", with the
reason `unsafe store path .../checkouts.lock-journal`. `open` in
`squeal-cli/src/lifecycle/store.rs` refuses a file whose link count is not 1.
SQLite deletes its journal while another process holds it, so a read at that
moment can see a count of 0. That mechanism is read from source, not
reproduced. Beta.6 has the same code, so it does not block beta.7. Treat 0
as "gone", keep refusing 2 and more; `check` in `lifecycle/remove.rs` has the
same test. First a test that shows the refusal with a count of 0.

## 529. The wait relay fails when a call gives up before reading the greeting

Test only. Run 51177489389 (`88eb70fe5b`, Linux x64, 2026-12-22):
`a_publication_crossing_the_last_pass_is_never_a_stale_verdict` and
`a_cut_moving_on_every_read_to_the_deadline_is_no_verdict` printed the right
answer (no verdict, deadline) and failed on the relay's own error "request:
Connection reset by peer". Read from source: a Unix-socket client that closes
with the greeting unread resets the relay, and `read_frame` in
`squeal-cli/tests/status_wait/relay/transport.rs` accepts only EOF before the
first byte. Accept a reset there too, only before the first byte, with a
socket-pair test like `a_partial_header_is_not_a_ping`.

Measured by @9720, 2026-12-22: 20 interleaved rounds each on the beta.7 tag
and `88eb70fe5b`. Both failed the crossing test 1 of 20 in `relay.rs:237`
("client EOF: Connection reset by peer" on beta.7, "write greeting: Broken
pipe" on the other), never the moving-cut test. So it does not come from
that change. Accept a client that left (reset or broken pipe) in all three
places: the greeting write, the first request byte and the client EOF.

Seen again on beta.15 (`96b9fce9f4`, run 51233086406, Linux x64, 2026-12-23): the
crossing test, "request: Connection reset by peer", with the right answer printed.
Beta.15 changes nothing in `status_wait/` or the relay. Not rerun.

## 530. A new directory in an empty one is missed by a recursive read

Blocking; beta.7 was withdrawn for it on 2026-12-22, about 15 minutes after
publishing. Found by the independent review (task 48f8a520), caused by 523.
A test reads `data` recursively, `data/empty` is empty, and `mkdir
data/empty/new` happens during the run. The run is accepted as a current
pass; a fresh run on the same disk fails. `listing::below` derives
directories from known files, so nothing covers an empty directory. The
repair is the only change of beta.8, on `bcbec8b419`; `003-51` moves to
beta.9, 526 to beta.10, `011-500` to beta.11. A tree with empty directories
must still get a saved result, or 523 comes back.

Also proven by the reviewer: with nothing running, a saved pass stays current
under the same key after `mkdir data/empty/new`. So the key must move too.
@1773 reproduced the during-run case on the packages of beta.7 and
`efb7461016`, also when the test itself makes the directory and leaves it.
Beta.6 refuses every recursive read (`report.rs`, `recursive` must be empty),
so it is not affected. Fallback if the repair does not settle: restore that
refusal for recursive reads only and keep the rest of 523.

Stable 0.1.812 has the same defect, during a run and between runs (reviewer,
real bundle, 2026-12-22). By the human's rule it is fixed in Rust only. The
beta stays withdrawn: 6d withdraws on a wrong result, and beta.6 did not have
this one.

**Result, 2026-12-23.** `9136e5ead9` (fix) and `7d7a9e9eb5` (rerun limit) on
`bcbec8b419`; candidate `b4582e9ea9`, `cand/0.2.0-beta.8-r2`. A pass follows
each recursively read root on disk; what it reaches becomes a listing input,
neither stored nor shared. Refused: a tree with a link to a directory, a
nested checkout, an unreadable directory or over 20,000 directories. A test
that keeps moving its key without an edit is given up after four runs. Pass
cost with 2,471 test files: 220 to 225 ms tracked only, 285 ms with 2,500
ignored directories, 550 ms with 17,000.

Left for later: following links that stay inside the worktree; a reason text
for a given-up test (the Rust daemon stores no refused runs, status says only
"never run at this key"); a test that leaves new ordinary files on each run
still reruns without end (as beta.7).

## 531. A post-edit hook test takes a busy daemon for a repeated alert

Test only. Parity run 51185176796 (`00c7915afb`) failed the last assertion of
`post_edit_hook_beside_a_flight_refuses_and_leaves_recovery_owed`
(`squeal-daemon/tests/service/boundary/post_edit.rs:152`), which wants a
silent answer after the news was told. The reviewer repeated it with the real
reply printed: `bcbec8b419` 30 of 30 passed, `590d00a501` 25 of 30. The five
replies were 3 `Busy` and 2 `Unavailable`, never a second report. The CI
failure did not print its reply, so it stays unclassified. Accept a refusal
by polling until an answer, keep failing on any second report, and print the
reply.

**Second attempt, 2026-12-23.** The review of `b4582e9ea9` proved two gaps:
`node_modules` and `.git` below a root were skipped while the tree counted as
whole, and a directory that cannot be listed had the key of one that is gone.
`9ef5d169c7` (`cand/0.2.0-beta.8-r3`) keys a tree not listed whole as partial,
which no saved result has. `b4582e9ea9` itself passed Linux CI, parity and the
Cezar check (59 steps).

**Published in beta.8, 2026-12-23 00:33Z**, tag `squeal--v0.2.0-beta.8` =
`9ef5d169c7`. Review `reviews/beta-8-r3.md`: PASS. Packages 51204650287,
parity 51204650293 and Rust 51204650273 (Linux) passed; CI 51204747890 failed
one TypeScript daemon timeout, `leaves no scan mark when the start pass
fails`, which passed on `b4582e9ea9` with the same TypeScript tree. Cezar
check: 59 steps, alerts 5.5, 41.9, 42.6 and 5.0 s after the saved result,
stable 1.5 to 2.3 s. Published files match the tested ones.

## 532. A listed directory that is itself a link stops all keying

Found by the 530 worker on an end-to-end build, 2026-12-23; the same keying
error is on beta.7. When a test lists a directory that is a link, no test of
that worktree gets a key: status says "no key" and later requests time out.
First compare with stable and beta.6. One such test must cost only its own
result.

## 533. A wrong pass that stable saved survives the upgrade

Proven by the review of beta.8, 2026-12-23, also on beta.6. Stable saves a
pass for a recursive read and records the directories, not that the read was
recursive. A directory made in an empty one while nothing runs, then an
upgrade: the beta shows the pass as current until the test runs once there.
Reviewer's proposal: do not reuse a result with directory reads from a store
without recursion metadata until the test has run on the beta. Measure how
many tests of Cezar that reruns after an upgrade before choosing it.

## Order of the next betas

As of 2026-12-22, 23:55 Warsaw. Numbers are final only at publishing.

| Beta | Change | State |
|---|---|---|
| 8 | 530, empty directories, on `bcbec8b419` | repair running, review before publishing |
| 9 | 003-51 (#381, first part), `88eb70fe5b` | review PASS, package and Cezar check passed on `00c7915afb`; rebase on beta.8 |
| 10 | 032-526 (#382), `02657d97aa` | review PASS, Linux CI green on beta.7's base; rebase, rerun @1773's three cases |
| 11 | 011-500 (#382), `efb7461016` | as 10 |
| 12 | 003-52 (#381, second part), `9b37341018` on `fix/381-failed-runner` | not ready: a second product gap fixed after the PASS, full CI and delta review running; needs 011-500 below it, @9720 rebases and squashes after beta.11's tag |

Then the human's list: lost-reply silent sessions, late short waits, the idle
session after a restart, the missed startup message.

## 534. Warm-up waits for a test that will get no result

Found by the review of 003-52 (spec 003, wave 6, N2) and reproduced on the
published beta.9 and on the beta.10 candidate: one Vitest test lists a tree that
contains `node_modules`, so it ends without a result (530). `squeal warmup` was
still waiting when the probe stopped it at 40 s; by the source it waits up to 600 s.
`registration/analysis/checkpoint.rs:244` counts every file without a current
result as pending, also after the scheduler has given up. No wrong result.

## 535. A node:test test keeps its pass when a file it opens changes

Measured 2026-12-23 on stable 0.1.812 and beta.9, Node 22, 24 and 26: a
node:test test that opens `data/f` with `readFileSync`, or lists a directory,
keeps its pass after the file changes so that `node --test` fails. The same
listing under Vitest is seen. This is stable's design (`src/runners/node-test/run/reads.ts`:
"Only module loads key a node:test file; these reads key nothing").

Two things are wrong beside the design:

- Stable adds a note to `squeal status --full` that tells the user to declare such files
  in `inputs`. The Rust daemon prints no such note.
- The skill's `references/policy.md`, `observe.runtimeInputs`, says that reads are
  recorded for node:test too.

Not a blocker for a beta: stable gives the same result (fixed later, in Rust).

### 512 seen again on beta.12

CI 51221147771 on `18f0577d45`, Linux arm64: `status_wait/movement.rs:128`
`a_cut_that_stops_moving_in_time_settles_on_a_fresh_read` got exit 3 instead of 0. The
cut stopped moving at 1500 ms; the last pass began at 2385 ms and its proof expired at
2501 ms. Same exhaustion as run 51211985890 on beta.8's Rust (last pass at 2392 ms, both
Linux targets), so not caused by 003-52. Not rerun. The 512 repair reserves an earlier read.

## 536. An installer stop test fails when its own process is slow

CI 51215074968 attempt 1, Node 22 shard 2/6: `install-sh-native-stop.test.ts:251`
expected "timed out stopping 4242" and got "Stats timeout". The fake daemon runs in
the Vitest process and answered after `install.sh`'s 2 s limit; the late write then
raised an unhandled `ECONNRESET`. Attempt 2 passed. Test only: the refusal is right.

## 537. A waiter outlives a session closed without a daemon

Found by the [beta.15 review](../reviews/beta-15.md), notes 2 and 3; new with 398.
Stop the daemon, then close the session: SessionEnd pings first
(`hook/provider.rs:376`), so the consumer stays, and its waiter reads and pings
every 750 ms until its deadline, up to one hour. It starts and writes nothing.
Use the guarded offline departure from this provider. `squeal ps` recognises only
Node waiters as orphans (`snapshot/flags_processes.rs:109`); add native ones.

## 538. Late hand-over between idle waiters

Same review, notes 1 and 4. Not reproduced. Ten seconds after a loss the old waiter
looks every 750 ms and may spend 2 s on the owner lookup, while a new Stop's waiter
waits 1 s. If both end, the failure waits for the next prompt or batch. First a
deterministic test with a delayed lookup. Also decide what a policy-only change
(`stop.waitMs`) does to a returning waiter, which now binds the new policy.

## 539. A start rereads for damaged stored data

Found by the [beta.16 review](../reviews/beta-16.md). `projection.rs:62` treats every
`InvalidQuery` of `cache::live` as a moved publication, also a malformed row or a size
limit. The start still refuses, after up to four extra reads and 150 ms. Separate the
two. `boundary/NOTES.md:35` also needs a sentence on a policy edit between two reads:
it can give one cautious "Recorded at revision …" message.

Two starts in run 51237604220 printed nothing, and their logs do not say why (moved
evidence, or no time left). Turn on hook debug in the `register` helpers, so the next
silent start in CI names its refusal.

## 540. A Codex hook gives up after half a second on a frozen daemon

`blocked_and_healthy_two_second_hooks_exit_inside_the_host_limit` freezes the daemon and
expects each hook to wait out its 1.8 s. The Codex PostToolUse hook sometimes ends
silently after 518 or 519 ms: arm64 at beta.7 (r13 review), x64 in run 51185176641
(a beta.8 candidate, 518 ms) and in run 51261526312 (beta.18, 519 ms). The hook program
is unchanged between beta.17 and beta.18. Nothing is lost: an early end votes no
report. Find what ends it at about half a second, turn on hook debug in the test, then
repair the hook or the test. A failure here also stops every later test binary of the job.

Cause found on 2026-12-24 (@6524.26), a product fault: the first hook of a session writes its route file under an exclusive lock on the clone's sessions directory, with two fsyncs inside the lock (`session_roots/files.rs`). Every other hook of the clone waits for that lock at most 250 ms and then ends as "hook unavailable", exit 0, with nothing printed. One lost wait is 260 to 390 ms, two about 520. With the disk held to 8 writes per second, 11 of 12 runs were red; with the wait raised to 1500 ms, 12 of 12 green. A user meets it when several sessions start at once in one clone on a slow disk: one of their hooks says nothing, and at a session start that session is registered only by a later hook. Nothing wrong is stored.

Repair ordered: a hook whose route is already written takes no exclusive lock; any other waits until its own deadline. The test stays strict.

Done when: a hook that meets a lock held for 400 ms still tells its message, two sessions that start at the same moment are both registered, no other caller of the lock waits longer in its own turn, and the test passes 50 times on both Nodes with a slow disk.

## 541. A slow Stop whose reader is gone sometimes ends before it takes its hold

`history::waiting::private_lost_output` (`tests/hook_process`, dev harness, daemon absent) closes
the output of a slow Stop, waits for its private step, runs the fast Stop and expects the hold to
be counted. Run 51280400104 (dev-first, the landing of beta.18) got turn epoch 2 and no hold
instead of 3 and 1, after 2.3 s, so no budget ran out: the slow Stop had left. An older failure of
the same test, `hook already gone` (run 50476878063, before beta.8), is the same early end. Seven
other CI jobs on the same code and 182 local repeats passed (86 with several copies on one CPU).
Nobody reads that hook's output any more, so no news is lost; the hold is not charged. Print the
hook's stderr and exit code in the test's failure, then name what ends it.

## 542. A start beside a stop ends with an error

`squeal start` while the old daemon is still leaving ends with "no daemon could be reached or
started for …". A second start works. Found in Rust 51284221505 (beta.20), one test per Linux
runner, both at `handover.rs:87`: "Connection reset by peer" in
`resumed::hooks_of_the_same_turn_beside_the_restart_do_not_end_the_waiter`, "unsafe clone layout:
….sock" in `late_end::the_daemon_restarts_between_the_cut_off_stop_and_the_failure`. `start`,
`launch`, `scratch` and `socket` are byte-identical from beta.7 to beta.20.

Published packages, `start` launched 0 to 180 ms after `stop` began: beta.19 failed 14 of 19 starts,
beta.20 13 of 60 (and 4 of 5 in a first try), with "No such file or directory" or "daemon refused
request: Unavailable". The shares are not comparable: other work ran on the host. After a returned
stop: 0 of 60 on both. The two CI messages were not reproduced there. Read in the source:
`launch::observe` takes a reset for fatal, `socket_path` refuses the just-unlinked socket (nlink 0),
and `start` ends on any error after it saw a ready owner.

Rule: the order at the daemon decides, as in stable. A start that only found a daemon and lost it
before being served looks again and may launch. A start that launched or registered and then lost it
ends: the stop came later. Also open: a stop beside a start sometimes reports after 30 s that the
daemon "still holds its lock".

## 543. A commit order test runs out of its own barrier

`registration::commit::ordering::stalled_initial_and_obsolete_update_keep_observation_order` failed at
`ordering.rs:50` with "fixture barrier timed out" on main `bcc1459b04` (parity 51286295022, attempt 1),
and at the same line in parity 50506083995 (see `reviews/wave-11a-3-r4.md`). It passed in the six runs
of the three parity workflows before. The test waits for the fake Git to report `ls-tree`. Print which
step it reached, then lengthen the barrier or name what is slow.

Again on 2026-12-25, same line, in beta.80's second parity run (51732502994, one of two jobs; 180 others passed). It passed in the other job, in beta.79's repeat and in both jobs of beta.81, which contains beta.80's code.

## 544. A lost-vote test is refused while it sets up

`votes::recovery::news::a_lost_positive_vote_cannot_be_recovered_even_when_its_guard_missed` failed once
on Linux x64, on main `bcc1459b04` (Rust 51286294938): `Conflict` at `recovery_news.rs:61`, in the step
that prepares the offer, before the lost vote itself. The same commit passed on both Linux runners as a
candidate (51280400148). 192 local repeats passed, 32 of them with the whole `votes::recovery` group. A
Conflict confirms nothing, so no news is lost by it. Name what moved between the read and the write.

## 545. Hooks are refused in a worktree with many checks

Found on 2026-12-23, when the human used beta.20 on this host. Every hook in a worktree with more than
16,384 recorded checks is refused ("registration unavailable", "hook unavailable"): no session message, no
alert, for new and resumed sessions. This repository has about 26,500 checks per worktree, Cezar about 45,800.
Causes: `CHECKS = 16384` (`test_news/budget.rs`) and, behind it, the byte budget in `sql_budget.rs`. All
betas from 2 on have the limit. Reproduced on a copy of the real store. Beta.2 to beta.20 are withdrawn.

Done when every hook event works within its normal time with 26,500 and with 46,000 checks, a test with a
generated store of about 50,000 checks fails without the fix, and too much data shortens an answer but never
refuses a session.

## 546. One Windows-style file name stops the test listing for ever

Found on 2026-12-23 by a user session in Cezar on beta.20: no test, lint or complexity check ever started.
Two tests there fake a Windows path, so the shared row `observed.server` holds two POSIX file names with
backslashes. `normal()` in `keying/plan.rs` refuses them, the engine step fails after all closures are listed
(67 s), and `retry_discovery` starts from zero after one second, with no reason in `squeal status`. This hits
every worktree that shares the store. TypeScript leaves such names out (#166); the port did not.

Done when such a name, new or already stored, costs no listing; a step error that repeats shows its reason in
`squeal status` and waits longer each time; and `squeal run lint` gives an answer or a real reason instead of
"unexpected end of file".

**Why the release check missed 545 and 546**: it started from a fresh clone with an empty store, and it only
noted a missing session message. It now takes `--store <dir>`, copies of a real store, and requires the
message. On beta.20 it fails with the Cezar store at the first session start.

## Publications after beta.7

- beta.8, 2026-12-23 00:33Z, `9ef5d169c7`: row 530, see there.
- beta.9, 2026-12-23 01:04Z, `0408d7fb63`: row 003-51 (`88eb70fe5b`, same
  patch, review in spec 003 wave 6). CI 51209713248, parity 51209713288,
  packages 51209713281 passed; Rust 51209713318 passed on Linux, three known
  timing tests failed on macOS. Cezar check: 59 steps, alerts 6.0, 24.9, 86.0
  and 57.4 s after the saved result, stable 1.3 to 2.3 s.
- beta.10, 2026-12-23 01:40Z, `d9324486e7`: row 526 (`067c554c3d`, same patch as
  the reviewed `6a508f89d5`) and two test-only repairs (`11dde8cd10`). CI
  51215517600, parity 51215517583, packages 51215517725 passed; Rust 51215517719
  passed on Linux, four timing tests failed on macOS. Cezar check: 59 steps, alerts
  5.5, 5.9, 74.1 and 51.7 s after the saved result, stable 1.3 to 2.1 s.
- beta.11, 2026-12-23 01:58Z, `f35caefb43`: row 011-500 (`adf94018da`, same patch as
  the reviewed `85854b0fda`). CI 51219053092, parity 51219052964, packages
  51219053142 passed; Rust 51219053080 passed on Linux, three timing tests failed
  on macOS. Cezar check: 59 steps, alerts 5.4, 24.0, 78.0 and 5.2 s after the saved
  result, stable 1.6 to 2.0 s. The public download installs over stable.
- beta.12, 2026-12-23 02:17Z, `18f0577d45`: row 003-52 (`ccbf16c51c`, same patch as
  the reviewed `0ca7da9b54`). CI 51221147887, parity 51221147729, packages
  51221147980 passed; Rust 51221147771 passed on x64, one known short-wait test (512)
  failed on arm64, three timing tests failed on macOS. Cezar check: 59 steps, alerts
  5.5, 5.3, 74.1 and 51.8 s after the saved result, stable 1.4 to 1.8 s. The public
  download installs over stable.
- beta.13, 2026-12-23 02:55Z, `4728e19bae`: row 518 (`9568d6bf33`, same patch as
  `42e5f1a2ec`, [review](../reviews/beta-13.md) PASS). CI 51223032513, packages
  51223032527 passed; Rust 51223032533 passed on Linux, four timing tests failed on
  macOS. Cezar check: 59 steps, alerts 5.6, 41.6, 74.6 and 52.4 s after the saved
  result, stable 1.2 to 2.2 s. Parity 51223032525 failed in one job (`hook_process`,
  floor-first). Two tests ended because `git init` and `git clone` passed the
  helper's 5 s limit. In the third, `child_block_and_release`, a session start
  printed nothing; starts do not enter the path 518 changed. The dev-first job
  passed, and the three tests passed 25 of 25 local runs. Runner stall. GitHub left
  the job's rerun queued; the whole workflow passed on the same commit (51229533837).
- beta.14, 2026-12-23 02:58Z, `8008a0139d`: row 512 (`9b8291b7e9`, `75aaddd480`,
  `d19fdd1244`, `f47aa38f3e`; one conflict with 003-52 resolved by hand),
  [review](../reviews/beta-14.md) PASS. CI 51225124039, parity 51225123810, packages
  51225123862 passed; Rust 51225123920 passed on Linux, three timing tests failed on
  macOS. Cezar check: 59 steps, alerts 5.6, 6.7, 43.0 and 38.6 s after the saved
  result, stable 1.3 to 2.2 s. The public download installs over stable.
- beta.15, 2026-12-23 03:52Z, `96b9fce9f4`: row 398, second attempt (`49223d3ed4`, a new design,
  not r1). Until an Answer the waiter keeps its lock, deadline and turn and admits
  again at whichever engine serves the root; it never launches one. Restart cases
  120 of 120 (20 each, both Node orders); 7 of 8 new cases fail on beta.14. One waiter
  after `squeal stop` costs about 0.4% of a core (debug build). Not covered: a daemon of
  another version after an upgrade; SessionEnd without a daemon.
  Review [PASS](../reviews/beta-15.md). CI 51233086189, parity 51233086254, packages
  51233086259 passed; Cezar check: 59 steps, alerts 6.5, 24.7, 42.9 and 58.3 s after the
  saved result, stable 1.7 to 2.2 s. Rust 51233086406 passed on arm64 (3,491 tests) and
  stopped on x64 at 529 after about 650. The whole workflow again (51237604220) stopped
  on x64 at two session starts that printed nothing: `restart.rs:270` and the sibling's
  start in `resumed.rs:142`, before any restart. Starts do not enter the changed path.
  Published on the full x64 pass of beta.16 (51239450167, 3,494 tests), a superset.
- beta.16, 2026-12-23 04:04Z, `80100ae1ab`: row 521 (`fbad206c2d`, same patch as `299061ee26`) and
  the test-only repair of 529 (`23d0f1ea84`). A registration rereads when its evidence
  moved. Real CLI hook 20 of 20 per Node; peer during the read 50 of 50; peer during
  every read 40 of 40. Not covered: a start that runs out of its 1.8 s, a config change
  during the read, an engine still settling its listing.
  Review [PASS](../reviews/beta-16.md). CI 51239450084, parity 51239449996, packages
  51239449929 passed; Rust 51239450167 passed on Linux, three timing tests failed on
  macOS. Cezar check: 59 steps, alerts 5.5, 5.3, 74.7 and 51.5 s after the saved
  result, stable 1.5 to 2.0 s. The public downloads of beta.15 and 16 install over stable.
- beta.17, 2026-12-23 05:27Z, `149d40527d`: row 525, second part (`a09bda75c4`, same patch as
  `0837b43ad0`). A hook read uses the publication from before the listing that follows a
  routed run. Model, 2,500 files, six pairs: saved failure to alert 11.6 to 12.2 s before,
  4.6 to 4.7 s after; batches cut 47 of 84 before, 3 of 65 after.
  Review [PASS](../reviews/beta-17.md). CI 51252159966, parity 51252159814, packages
  51252159795 passed; Rust 51252160003 passed on Linux (3,494 tests each), macOS still
  running at publication. Cezar check: 59 steps, alerts 5.4, 5.7, 5.8 and 5.5 s after the
  saved result, stable 1.3 to 2.4 s. The public download installs over stable.
- beta.18, 2026-12-23 06:47Z, `a8a73318cc`: row 525, third part (`b58bab5d8a`, same patch as
  `b135c6f081`). A peer's growth withdraws the grown files only. Model, two worktrees, six
  pairs: saved failure to alert in the second 25.4 to 28.2 s before, 8.1 to 8.9 s after.
  Review [PASS](../reviews/beta-18.md). CI 51261526542, parity 51261526369, packages
  51261526355 passed. Rust 51261526312 passed on arm64 and stopped early on x64 at row 540;
  the whole workflow again (51265643072) passed on both (3,500 tests each). Cezar check: 59
  steps, alerts 5.6, 5.3, 5.5 and 5.0 s after the saved result, stable 1.4 to 1.8 s. The
  public download installs over stable. Mixed versions on one store: source audit only.
- beta.19, 2026-12-23 07:41Z, `28c9668b30` (second candidate): row 510 (`828121d56c`, `efd16cfa40`).
  Review [FAIL](../reviews/beta-19-r2.md) on one gap; published with it named, see section 510. First
  candidate `0553e0c291`: review [PASS with five notes](../reviews/beta-19.md), not published. Parity
  51274012310 and packages 51274012242 passed; Rust 51274012221 passed on Linux, macOS still running
  at publication. CI 51274012351 failed in one unchanged TypeScript test
  (`test/daemon/serve-before-lookup.test.ts:243`, also beta.8); rerun started. Cezar check: 59 steps,
  alerts 6.2, 6.0, 5.6 and 5.3 s after the saved result, stable 1.6 to 2.0 s. The public download
  installs over stable.

- beta.20, 2026-12-23 08:45Z, `844e6ef79d` (second candidate): the rest of row 510 (`2d216a00df`,
  `b79ae49f2f`). Review [PASS](../reviews/beta-20.md) in round 2, for beta.19 and beta.20 together; the
  first candidate `600560186c` failed it and was not published. CI 51284221423, parity 51284221621,
  packages 51284221458 passed. Rust 51284221505 stopped early on both Linux runners at row 542; the
  complete suite passed on both in 51286848979, on `9db9c1ef01`, whose `rust/` and workflows are
  identical. Cezar check: 59 steps, alerts 6.0, 5.9, 6.1 and 6.3 s after the recorded result, stable
  1.4 to 1.9 s; a fix told 38.4 and 36.5 s after the edit, stable 11.6 and 16.6 s. The public
  download installs over stable.

- beta.21 to beta.24, 2026-12-23: 16:51Z `efe0ef9e9f` (rows 545, 546, 549), 17:48Z `46d8bfd361` (546, 548),
  18:45Z `1b19fdf0e9` (548) and 20:15Z `9d303d6df5` (550, 555). Their checks stand in the release notes and
  in "Landing" below. From here on each beta also upgrades a copy of a long-used store.
- beta.25, 2026-12-23 21:17Z, `a2dd53086e`: row 553. Review [PASS](../reviews/beta-25.md). CI and packages passed,
  Rust passed on Linux, parity failed in one test race (`second_edit::an_edit_during_the_first_listing...`,
  counted requests instead of answers; repaired in beta.26). Used store: failure and fix told once in both
  worktrees, rollback and second upgrade passed; a fix had its result after 24.8 to 33.8 s (stable 17.8 s), a
  first failure after 291.7 s. Two stable steps after the rollback failed because the check edited 0.08 s before
  the first scan of the restored stable, which takes what it finds as its baseline; the check now waits 5 s.
  `test-task-env.test.ts` got no saved result, as in beta.24. Fresh clone: all steps passed, a fix after 22.8 to
  25.1 s, stable 11.7 and 14.8 s. No gain for a single edit; the gain is for the save after a wide edit.
- beta.26, 2026-12-23 22:26Z, `1a7ce227b1`: row 554. Review [PASS](../reviews/beta-26.md). Parity and packages
  passed, Rust passed on Linux; CI on Node 22 failed twice in TypeScript tests this beta does not change
  (`pi-silence.test.ts:91`, 5 of 5 passes alone). Used store: first failures after 328.1, 172.0 and 134.1 s on an almost
  full disk, fixes after 55.5, 25.8 and 29.3 s, stable 15.5 and 15.8 s; all alerts once, rollback and second upgrade
  passed. Fresh clone: all steps passed, fixes after 25.0, 21.8 and 23.5 s, stable 10.0 and 18.7 s.
- beta.27, 2026-12-23 23:21Z, `707d116b10`: row 552. Review [PASS](../reviews/beta-27.md). CI, parity and packages
  passed; Rust failed one test on x64 (`daemon::budget::blocked_and_healthy_two_second_hooks...`, a silent hook after
  321 ms). The reviewer made the same silence on beta.26 and beta.27 with a locked route directory; the cause of that
  one failure is not proven (row 558). Used store: first failures after 260.1, 114.8 and 118.8 s, fixes after 35.9, 23.4
  and 32.4 s, stable 26.1 s; all alerts once, rollback and second upgrade passed. After the rollback stable's own
  `squeal start` found its database locked once and asked to be run again; the beta did not run then. Fresh clone: all
  steps passed, results 20.5, 19.6 and 21.5 s after a fix, stable 11.1 and 14.3 s. `test-task-env.test.ts` got no
  saved result in either used-store check, as before.
- beta.28, 2026-12-24 00:13Z, `af556b9485`: row 547. Review [PASS](../reviews/row-547.md). CI, parity and packages
  passed, Rust passed on Linux; macOS failed the new test that counts exactly three requests (row 558, loosened in
  beta.30). Used store: first failures after 250.7, 112.0 and 117.2 s, fixes after 31.6, 22.5 and 22.8 s, stable 11.5
  and 15.5 s; all alerts once, rollback and second upgrade passed. Three red steps, none from this beta:
  `test-task-env.test.ts` as before; one Cezar test failed on an assertion that the stable had also recorded as
  failed; and one test that an edit reaches only indirectly was not yet run after 117 s, because such tests start after
  120 s without an edit. The check now waits for them. Fresh clone: all steps passed, results 20.3, 18.9 and 21.3 s
  after a fix, stable 9.2 and 13.8 s.
- beta.29, 2026-12-24 02:37Z, `ffd52e80a2`: row 557. Review [PASS](../reviews/row-557.md). Linux CI, parity and packages
  passed. Used store: `status --full` after 7 to 23 s (beta.28: 63 to 87; stable: 11 to 14), first failures after 246.7,
  109.6 and 170.1 s, fixes after 39.1, 21.2 and 29.5 s (stable 10.8 and 24.5), rollback and second upgrade passed. Known
  findings: one alert told twice (row 569), `test-task-env.test.ts` without a saved result (row 570). Fresh clone: fixes
  after 22.3, 18.6 and 21.1 s (stable 10.1 and 13.3).
- beta.30, 2026-12-24 03:27Z, `e199d0da94`: row 551. Review [PASS](../reviews/row-551.md). Linux CI passed after one arm64
  test was run again. Used store: first failures after 299.1, 119.2 and 105.8 s, fixes after 41.7, 21.9 and 24.5 s (stable
  11.2 and 13.3), rollback and second upgrade passed; `test-task-env.test.ts` as before. While local test runs kept the host
  busy and two remote runs were open, 16 of 20 hooks were cut at 1.8 s and a fix was told 82 s after its result (beta.29: 30);
  on a calm host 14 to 33 s. Fresh clone, host load 30 to 44 from another project: fixes after 35.7 and 25.3 s (stable
  25.5 and 21.8); the last step, a session start after the second upgrade, was cut at 1.812 s and said nothing (known, in the
  notes since beta.16); cleanup proven at the second try.
- beta.31, 2026-12-24 04:30Z, `82679823c8`: row 559, first part. Review [PASS](../reviews/row-559.md). Linux CI passed after one
  installer test was run again. Used store, calm host: first failures after 244.0, 118.1 and 119.3 s (stable 65.9 and 98.9),
  fixes after 35.6, 17.7 and 28.3 s (stable 11.7 and 13.9), rollback and second upgrade passed; `test-task-env.test.ts` as
  before. In one phase 19 of 28 hooks were cut and a fix was told 139 s after its result (row 571); else 13 to 27 s, stable 11
  to 12. Fresh clone, all steps passed: first failures after 135.0, 110.1 and 100.2 s (stable 55.5 and 53.1), fixes after 21.9,
  15.6 and 21.6 s (stable 9.4 and 13.0).
- beta.32, 2026-12-24 05:17Z, `b6b1629ae4`: row 556. Review [PASS](../reviews/row-556.md), Linux CI passed. Used store, calm
  host: the fix in worktree A was never told in the 138 s that the check watched (row 571); the other alerts once, 13 to 27 s
  after their results, stable 11. First failures after 258.8, 112.4 and 104.9 s (stable 56.4 and 88.6), fixes after 35.6, 17.4
  and 19.2 s (stable 10.7 and 12.3), rollback and second upgrade passed; `test-task-env.test.ts` as before. Published because
  every beta from 24 on is late in the same phase; named in the notes. Fresh clone, all steps passed: first failures after
  145.8, 107.1 and 99.9 s (stable 52.7 and 53.3), fixes after 22.2, 14.1 and 21.6 s (stable 9.0 and 12.7).
  Found after publishing, in the same used-store check: after the second upgrade one file's background run ended as crashed
  after 0.3 s and was repeated every 20 s, eight times (row 574, in every beta). The coordinator had overlooked this second FAIL line.
- beta.33, 2026-12-24 06:01Z, `8f82718278`: row 560, part 0. Review [PASS](../reviews/row-560.md); Linux Rust and packages
  passed, the TypeScript tests lost one timing test in each of two runs, a different one. Used store: first failures after
  246.7, 74.6 and 73.8 s (stable 60.0 and 90.3), fixes after 33.9, 17.2 and 19.2 s (stable 10.6 and 11.3), alerts once, 12 to
  27 s after their results (stable 11 to 12), rollback and second upgrade passed. Known: `test-task-env.test.ts`, the
  background run of row 574, and two tests of `card-decision.test.tsx`, which also failed in the checks of beta.24 and beta.28.
  Fresh clone, all steps passed: first failures after 109.6, 69.5 and 67.6 s (stable 51.0 and 53.7), fixes after 21.3, 14.1
  and 21.6 s (stable 8.6 and 14.2).
- beta.34, 2026-12-24 07:43Z: `5ad8603ab9865321cf2057fd9fd54ec2f7e807d5`, row 574 (a background run ends while manual files are queued). [Review](../reviews/row-574-r3.md) PASS in round 3; rounds 1 and 2 failed before any check ran, and the second repair went into this build. Used store: one FAIL line, `test-task-env.test.ts` (row 570); `cli-references.test.ts`, never saved in the checks of beta.32 and beta.33, was saved. First failures 255.5, 77.8 and 70.9 s, fixes 34.8, 17.4 and 18.7 s (stable 60.4 and 91.5, 10.1 and 12.8); one message 104 s after its result (row 571). Fresh clone: PASS, first failures 110.1, 71.7 and 67.6 s, fixes 21.1, 14.3 and 21.5 s (stable 52.6 and 56.9, 10.6 and 13.0). Linux CI passed; the parity engine step first reached its limit of 15 minutes with all tests green.
- beta.35, 2026-12-24 08:24Z: `842131dbdb768370a9ee47eba7c98b089050d6e9`, row 571 (tool hooks read only what changed). [Review](../reviews/row-571.md) PASS. Used store: one FAIL line, `test-task-env.test.ts` (row 570). Messages 12 to 26 s after their results (beta.34 up to 104, stable 11 to 12); tool hooks 0.78 s at the median with no run and 1.22 s beside one, 8 of 60 cut (beta.34 0.88 and 1.57, 17 of 64; stable 0.1, none), the rest is row 577. First failures 251.8, 78.1 and 75.5 s, fixes 35.8, 17.1 and 27.6 s (stable 62.8 and 95.3, 10.5 and 12.9). Fresh clone: PASS, first failures 108.4, 72.0 and 69.2 s, fixes 21.8, 14.6 and 22.1 s (stable 51.7 and 57.0, 9.7 and 13.1). CI: timing tests only, see row 558.
- Main, 2026-12-24 09:33 Warsaw: betas 29 to 34 landed as merge `0e0ff3e793` ([PASS](../reviews/land-beta-34.md)); CI, Rust and parity green on Linux.
- beta.36, 2026-12-24 09:07Z: `090f3627640ce13057e7f926c998ee9f15a02355`, row 573 (a file written during a look no longer drops all runs). [Review](../reviews/row-573.md) PASS. Used store: one FAIL line, `test-task-env.test.ts` (row 570). First failures 267.7, 80.6 and 105.8 s, fixes 33.6, 17.9 and 29.1 s (stable 68.1 and 107.4, 10.9 and 12.1); messages told once 12 to 27 s after the results (stable 11 to 18); tool hooks 0.89 s with no run and 1.04 s beside one, 9 of 61 cut (stable 0.12, none). Fresh clone: PASS, first failures 117.8, 80.4 and 73.1 s, fixes 24.3, 14.0 and 22.7 s (stable 51.6 and 54.2, 9.2 and 13.1). Linux CI passed.

- beta.37, 2026-12-24 09:51Z: `cacb71bd7cdf384da64ae396d134cc94ddac34bc`, row 576 (a failure after a proven pass is told, also when the "recovered" before it was never confirmed). [Review](../reviews/row-576-r2.md) PASS in round 2. Used store: one FAIL line, `test-task-env.test.ts` (row 570). First failures 275.0, 82.4 and 75.1 s, fixes 36.1, 18.7 and 19.9 s (stable 60.4 and 98.1, 10.1 and 13.3); messages told once 12 to 28 s after the results (stable 12 to 14); tool hooks 0.84 s with no run and 1.15 s beside one, 9 of 59 cut (stable 0.12, none). Fresh clone: PASS, first failures 113.5, 92.3 and 87.2 s, fixes 22.5, 15.4 and 24.7 s (stable 59.8 and 61.5, 10.3 and 15.9); tool hooks 0.42 and 0.70 s, 1 of 60 cut. Linux CI passed. Its notes name row 583.
- beta.44, 2026-12-24 11:07Z, `abb9633ef0640a25bc0d9313f29fc90e31fb8678` (row 580: one Vitest walk for all related tests; CI goes on after a failed Rust test): checked used store: every failure and fix told once, 14 to 52 s after the result (stable 12 to 13), the 52 s one held back as in row 584; first failure 284.5 s in the used worktree, 84.5 in the other, 75.8 after the second upgrade (stable 63.6 and 101.1); fixes 27.7, 10.4 and 21.8 (11.4 and 13.8); one file without a saved result (row 570). Fresh clone PASS: failures 113.9, 73.2 and 72.0 s (60.0 and 57.8), fixes 15.1, 7.4 and 16.7 (10.7 and 15.4). Linux CI: one test fault on x64, repaired in beta.46. The numbers 38 to 43 are not published.
- beta.45, 2026-12-24 11:54Z, `683757161ca20f60edb08afb69c914504d579895` (rows 542 and 578: `squeal run` and `squeal start` right after a stop, and the stop mark): used store: every failure and fix told once, 15 to 26 s after the result (stable 12 to 20); first failure 259.2 s in the used worktree, 80.1 in the other, 81.3 after the second upgrade (stable 65.3 and 119.3); fixes 29.6, 10.0 and 23.3 (12.0 and 15.9); tool hooks 1.01 s idle and 1.05 beside runs, 11 of 60 cut; one file without a saved result (row 570). Fresh clone PASS: failures 111.4, 74.1 and 73.0 s (66.9 and 76.3), fixes 15.3, 7.6 and 17.3 (11.5 and 16.2). Linux CI green.
- beta.46, 2026-12-24 12:38Z, `96a927d469c14c2441dfb655aa78a262d976601d` (row 579: a late file at save time no longer drops all runs): used store: every failure and fix told once, 13 to 31 s after the result (stable 12 to 22); first failure 275.1 s in the used worktree, 147.3 in the other, 74.2 after the second upgrade (stable 66.8 and 102.9); fixes 32.9, 14.0 and 24.4 (11.5 and 16.2); tool hooks 0.81 s idle and 1.08 beside runs, 9 of 61 cut; one file without a saved result (row 570). The 147.3 s are disturbed: leftover test daemons held the host's inotify instances, the new worktree's daemon got EMFILE and listed again. Fresh clone PASS: failures 115.4, 68.0 and 70.3 s (55.5 and 61.6), fixes 17.2, 9.1 and 18.7 (10.1 and 14.1). Linux CI: one time limit in a test.
- beta.47, 2026-12-24 13:23Z, `61ba37caf185c0d3ef0ebd8dfc186b0358328375` (row 569: an alert is not told twice): checked used store: every failure and fix told once, 13 to 26 s after the result (stable 11 to 13); first failure 290.4 s in the used worktree, 80.4 in the other, 72.9 after the second upgrade (stable 64.9 and 105.5); fixes 28.5, 12.4 and 26.0 (10.5 and 13.5); hooks 0.85 s idle and 1.17 beside runs, 12 of 60 cut; one file without a saved result (`test-task-env.test.ts`). Fresh clone: PASS, 124.5, 81.1 and 69.1 s (53.5 and 54.4), fixes 17.7, 9.1 and 16.6 (10.1 and 13.6). 31 test shells left over from our own version checks used about one CPU during this check and the ones before it that day.
- Main, 2026-12-24 14:46 Warsaw: betas 35 to 46 landed as merge `0f7c7f71a2` ([PASS](../reviews/land-beta-46.md)); CI and parity green on Linux, Rust green on Linux arm64 and, in attempt 2, on x64 (attempt 1 failed only `join_pending_does_not_repeat`, which compares two time estimates; row 558). macOS failed four timing tests and does not gate.
- Main, 2026-12-25 20:19 Warsaw: betas 47 to 104 landed as merge `46b51dd400` ([PASS](../reviews/cursor-104.md) of the joint review and the single reviews before it); CI, parity, Rust and the packages green on Linux on that commit; the macOS Rust job, which does not gate, was still running.
- Main, 2026-12-26 00:29 Warsaw: betas 105 to 117 landed as `9f9641b92f` ([PASS](../reviews/cursor-117.md) of the joint review of 114 to 117 and
  the one before it), a merge of `e41074d218` and the test-only commit for the private check; CI, parity, Rust on Linux and the packages green
  on that commit, macOS left to the night.
- beta.49, 2026-12-24 14:04Z, `3b222829a9915965a032f835afc11a636aa731a2` (row 583: results with `vitest.exclude`): checked used store: every failure and fix told once, 12 to 28 s after the result (stable 11); first failure 251.7 s in the used worktree, 81.5 in the other, 66.7 after the second upgrade (stable 58.0, 91.5); fixes 23.4, 9.6, 11.6 s (stable 10.9, 13.1); tool hooks 0.89 s idle, 1.0 while tests ran, 4 of 61 cut. Two FAIL lines: `test-task-env.test.ts` without a saved result (known) and one test of `card-decision.test.tsx`, which failed in the checks of beta.24, 28 and 33 too, in 33 also with stable. Fresh clone: PASS; first failure 103.8, 66.4, 69.5 s (stable 52.6, 60.7); fixes 14.0, 7.1, 16.2 s (stable 9.3, 12.9). Downloads identical.
- beta.50, 2026-12-24 14:45Z, `e5a7db5435382cfe4b485fb7fcaa10188cecc99d` (row 575: status shows the real queue): checked used store: every failure and fix told once, 12 to 25 s after the result (stable 10 to 12); first failure 251.1 s in the used worktree, 68.8 in the other, 68.3 after the second upgrade (stable 61.3, 102.4); fixes 24.4, 9.7, 11.7 s (stable 11.0, 13.4); tool hooks 0.80 s idle, 1.28 while tests ran, 9 of 60 cut. One FAIL line, `test-task-env.test.ts` without a saved result (known). Fresh clone: PASS, no FAIL line; first failure 103.6, 70.5, 80.9 s (stable 53.7, 56.4); fixes 13.8, 7.0, 14.5 s (stable 9.4, 13.5); told 2.6 to 15.4 s after the result (stable 1.5 to 2.0); tool hooks 0.39 s, 1 of 60 cut (stable 0.08). Downloads identical.
- beta.51, 2026-12-24 15:27Z, `a8575c5ac4ec29d2e47d12d9837f59820d1050e6` (row 584, second half: a message looks only at the files it names): checked used store: every failure and fix told once, 12 to 25 s after the result (stable 10 to 11); first failure 267.5 s in the used worktree, 81.4 in the other, 68.4 after the second upgrade (stable 62.7, 92.2); fixes 24.7, 9.7, 11.7 s (stable 10.8, 13.1); tool hooks 0.83 s idle, 1.08 while tests ran, 6 of 59 cut. Two FAIL lines: `test-task-env.test.ts` without a saved result (known) and one test of `card-decision.test.tsx` (known unreliable). Fresh clone: PASS, no FAIL line; first failure 101.8, 67.6, 62.0 s (stable 54.0, 61.1); fixes 14.3, 7.0, 14.5 s (stable 9.7, 13.0); told 3.1 to 13.4 s after the result (stable 1.5 to 2.4); tool hooks 0.41 s, 2 of 61 cut (stable 0.1). Downloads identical.
- beta.52, 2026-12-24 16:07Z, `968d6ca95d9c1968fb450a45af0119fa127bc3c7` (row 585: a test that changes its own input waits between runs): checked used store: every failure and fix told once, 12 to 24 s after the result (stable 11 to 12); first failure 249.0 s in the used worktree, 69.8 in the other, 66.7 after the second upgrade (stable 57.5, 88.2); fixes 27.1, 9.8, 11.6 s (stable 10.3, 11.8); tool hooks 0.77 s idle, 1.0 while tests ran, 7 of 60 cut. FAIL lines: `test-task-env.test.ts` without a saved result (known) and two tests of `card-decision.test.tsx`, one of which failed with stable too in this check: they read a notice before the page has drawn it. Fresh clone: PASS, no FAIL line; first failure 101.0, 67.1, 65.9 s (stable 56.1, 57.0); fixes 14.2, 6.9, 16.1 s (stable 10.9, 13.0); told 2.8 to 11.7 s after the result (stable 1.6 to 2.2); tool hooks 0.40 s, 1 of 59 cut (stable 0.09). Downloads identical.
- beta.53, 2026-12-24 16:48Z, `c0d058930eb1ea41f5f97de6bc2c68d277ab7ef3` (row 586: a lock file that is just going away): checked used store: every failure and fix told once, 12 to 25 s after the result (stable 11 to 12); first failure 249.6 s in the used worktree, 69.8 in the other, 67.8 after the second upgrade (stable 58.7, 95.4); fixes 23.7, 9.8, 11.5 s (stable 10.1, 17.8); tool hooks 0.85 s idle, 1.29 while tests ran, 6 of 60 cut. One FAIL line, `test-task-env.test.ts` without a saved result (known). Fresh clone: PASS, no FAIL line; first failure 103.8, 71.4, 63.5 s (stable 51.9, 54.2); fixes 15.3, 6.7, 15.1 s (stable 9.1, 13.1); told 2.8 to 12.5 s after the result (stable 1.3 to 2.6); tool hooks 0.41 s, 1 of 60 cut (stable 0.08). Downloads identical.
- beta.54, 2026-12-24 17:34Z, `51bc9f82c009579379803969ac0c16e5db585c20` (row 587: an incomplete list of a remote runner is refused): checked used store: every failure and fix told once, 11 to 28 s after the result (stable 11 to 14); first failure 262.6 s in the used worktree, 69.5 in the other, 68.6 after the second upgrade (stable 62.2, 97.0); fixes 26.6, 11.0, 13.6 s (stable 10.8, 13.0); tool hooks 0.98 s idle, 1.29 while tests run (stable 0.1), 8 of 58 cut at 1.8 s; no saved result: `test-task-env.test.ts`. Fresh clone: first failure 102.1 and 71.0 s (stable 79.4, 77.9), fixes 14.8 and 9.1 s (stable 12.5, 18.8). The last step failed: after the second upgrade the session start said nothing and `squeal stop` was refused as busy; the edit after it did not run in this check. Beta.53 does the same in 1 of 14 starts, like beta.54 (paired, same clone, same minutes), so it does not block; row 604. The computer was busy with another task's test run at the time, load 28 of 16 processors.
- beta.56, 2026-12-24 18:20Z, `c61abb5c209cce773e5877eadb253a6f46dd36f0` (row 589: a deleted clone's daemon ends, a new clone at its path works): checked used store: every failure and fix told once, 15 to 26 s after the result, one fix 111.5 s (stable 12 to 15; row 584 has the cause); first failure 264.0 s in the used worktree, 89.9 in the other, 80.3 after the second upgrade (stable 72.1, 126.1); fixes 27.2, 10.4, 23.3 s (stable 12.4, 29.7); tool hooks 0.96 s idle, 1.03 while tests run (stable 0.1), 12 of 66 cut at 1.8 s; no saved result: `test-task-env.test.ts`. Fresh clone: every step passed; first failure 111.5 and 72.3 s, 72.5 after the second upgrade (stable 60.7, 65.0), fixes 14.2, 7.6, 16.8 s (stable 11.0, 15.4), tool hooks 0.42 s idle, 0.60 while tests run (stable 0.1), 2 of 60 cut.
- beta.67, 2026-12-24 21:18Z, `e4cba328686a76d173f093dd17e2e5c47c244e5f` (rows 577 and 607: a tool hook reads only what changed and proves a held-back fix itself): checked used store: every failure and fix told once, 13 to 41 s after the result (stable 14 to 16); first failure 286.6 s in the used worktree, 89.2 in the other, 89.6 after the second upgrade (stable 102.8, 70.5); fixes 63.2, 11.5, 23.1 s (stable 12.8, 15.7); tool hooks 0.54 s idle, 0.62 while tests run (stable 0.13), 2 of 57 cut at 1.8 s; no saved result: `test-task-env.test.ts`. Its last steps ran beside local builds. Fresh clone: every step passed (94, none failed); first failure 110.5 and 71.1 s, 64.9 after the second upgrade (stable 59.4, 55.7), fixes 15.7, 7.3, 14.8 s (stable 14.2, 9.5), told 3 to 4 s after the result (stable 1 to 2), tool hooks 0.03 s idle and while tests run (stable 0.09), 0 of 56 cut. Linux CI is green on the exact commit. Published before the 607 review ended: the reviewer's own cases (inputs changed, replaced, deleted, restored, added; a failure or a run saved between snapshot and look) never told a false fix. The review ended with PASS the same evening (eight breakages, all red).
- beta.68, 2026-12-24 22:04Z, `9e1cf3d8ce968a8b46280e811b206b2fa4634e98` (row 606: a hook beside a starting run reads again): checked used store: every failure and fix told once, 14 to 38 s after the result (stable 13 to 15); first failure 285.2 s in the used worktree, 87.2 in the other, 88.1 after the second upgrade (stable 111.9, 74.6); fixes 33.6, 12.1, 25.4 s (stable 11.6, 15.8); tool hooks 0.31 s idle, 0.60 while tests run (stable 0.13), 3 of 57 cut at 1.8 s; no saved result: `test-task-env.test.ts`. Fresh clone: every step passed (94, none failed); first failure 146.7 and 81.5 s, 82.4 after the second upgrade (stable 71.3, 65.0), fixes 17.8, 8.2, 17.4 s (stable 18.6, 11.6), told 3 to 7 s after the result (stable 2 to 4), tool hooks 0.04 s idle, 0.18 while tests run (stable 0.14, 0.18), 0 of 56 cut. The stamps of betas 71 and 72 were built beside the first edit of the fresh check, and stable was slower too, so its times are not compared with beta.67's. Linux CI: two test faults, `history::arrival::lost_live_vote` in parity and the 180 ms lock test in Rust x64, both repaired later in the line.
- beta.69, 2026-12-24 22:53Z, `d3374ce2f357009bc0c88cd16611999a492a79c9` (row 590: a forgotten `await` on a failing file call fails; saved Vitest, Jest and node:test results are dropped once): checked used store: every failure and fix told once, 12 to 50 s after the result (stable 14 to 30); first failure 350.6 s in the used worktree (the dropped results run again), 99.0 in the other, 86.0 after the second upgrade (stable 107.5, 116.5); fixes 35.9, 12.0, 26.3 s (stable 13.4, 19.0); tool hooks 0.19 s idle, 0.99 while tests run (stable 0.13, 0.15), 4 of 58 cut at 1.8 s; no saved result: `test-task-env.test.ts`. Fresh clone: every step passed; first failure 128.5 and 81.8 s, 78.4 after the second upgrade (stable 88.7, 67.9); fixes 17.6, 8.3, 15.3 s (stable 10.3, 17.4); told 3 to 5 s after the result (stable 1); tool hooks 0.03 s idle, 0.33 while tests run (stable 0.09, 0.09), 0 of 56 cut.
- beta.70, 2026-12-25 00:21Z, `5f715f19981afb4f76a68eaf700a02ce6bc6b87d` (row 592: a start waits for a store that another process writes to): checked used store: every failure and fix told once, 12 to 43 s after the result (stable 13 to 26); first failure 277.8 s in the used worktree, 83.1 in the other, 92.1 after the second upgrade (stable 99.4, 107.0); fixes 35.3, 12.2, 20.6 s (stable 11.4, 15.2); tool hooks 0.57 s idle, 0.90 while tests run (stable 0.20, 0.15), 4 of 57 cut at 1.8 s (stable 1 of 42); no saved result: `test-task-env.test.ts`. Fresh clone: every step passed; first failure 111.0 and 72.8 s, 91.0 after the second upgrade (stable 98.7, 66.2); fixes 16.2, 8.1, 19.5 s (stable 11.4, 16.7); told 3 to 8 s after the result (stable 1); tool hooks 0.03 s idle, 0.33 while tests run (stable 0.11, 0.10), 0 of 57 cut.
- beta.71, 2026-12-25 01:15Z, `83d651fddfaadfd6313baa212e786283199373c7` (rows 593 and 540: sessions that start together all get the start message; a hook waits for its turn): checked used store: every failure and fix told once, 12 to 38 s after the result (stable 12 to 16); first failure 299.2 s in the used worktree, 95.8 in the other, 89.7 after the second upgrade (stable 97.5, 108.8); fixes 38.0, 12.1, 27.9 s (stable 15.0, 21.5); tool hooks 0.62 s idle, 0.63 while tests run (stable 0.13, 0.16), 3 of 57 cut at 1.8 s; no saved result: `test-task-env.test.ts`; two tests of `card-decision.test.tsx` failed and were told, as in the checks of 40, 49, 51 and 52. Fresh clone: every step passed; first failure 109.5 and 80.3 s, 69.6 after the second upgrade (stable 98.4, 66.8); fixes 24.0, 9.3, 16.0 s (stable 10.6, 16.3); told 3 to 4 s after the result (stable 1 to 2); tool hooks 0.04 s idle, 0.08 while tests run (stable 0.10, 0.11), 0 of 56 cut.
- beta.72, 2026-12-25 01:59Z, `60d75190748094725ec67e25914a92b4c45e0b1a` (rows 595 and 596: a start beside a blocked store registers its worktree; two starts after a stop both work): checked used store: every failure and fix told once, 10 to 29 s after the result (stable 11 to 18); first failure 275.7 s in the used worktree, 90.7 in the other, 84.9 after the second upgrade (stable 96.2, 106.9); fixes 32.1, 10.2, 24.1 s (stable 11.2, 15.1); tool hooks 0.04 s idle, 0.61 while tests run (stable 0.14, 0.14), 3 of 57 cut at 1.8 s (stable 0 of 42); no saved result: `test-task-env.test.ts`; one test of `card-decision.test.tsx` failed and was told, as in earlier checks. Fresh clone: every step passed; first failure 119.4 and 76.4 s, 76.7 after the second upgrade (stable 97.9, 65.5); fixes 15.3, 7.5, 15.9 s (stable 11.9, 15.9); told 2 to 4 s after the result (stable 1); tool hooks 0.03 s idle and while tests run (stable 0.08, 0.08), 0 of 56 cut.
- beta.73, 2026-12-25 02:43Z, `167060ada36502004ccfc06904eac8c97da1e584` (row 591: a worktree with nothing to do sleeps): checked used store: every failure and fix told once, 11 to 26 s after the result (stable 11 to 14); first failure 297.4 s in the used worktree, 82.0 in the other, 72.8 after the second upgrade (stable 96.5, 102.6); fixes 27.8, 11.5, 22.1 s (stable 13.0, 14.6); tool hooks 0.53 s idle, 0.63 while tests run (stable 0.11, 0.11), 1 of 57 cut at 1.8 s (stable 0 of 42); no saved result: `test-task-env.test.ts`. Fresh clone: every step passed; first failure 117.2 and 74.7 s, 74.7 after the second upgrade (stable 97.6, 64.9); fixes 15.8, 7.8, 14.3 s (stable 11.5, 14.5); told 3 to 4 s after the result (stable 1); tool hooks 0.03 s idle, 0.04 while tests run (stable 0.09, 0.08), 0 of 56 cut.
- beta.74, 2026-12-25 03:34Z, `28f62342961c2b934d24d29e596b9f6fa71109a1` (row 597: `squeal stop` ends another version's daemon, a start names what is wrong): checked used store, on a busy host: every failure and fix told once, 12 to 37 s after the result (stable 16 to 33); first failure 299.7 s in the used worktree, 89.3 in the other, 78.8 after the second upgrade (stable 120.2, 121.3); fixes 42.5, 12.1, 21.3 s (stable 12.6, 22.9); tool hooks 0.62 s idle, 0.74 while tests run (stable 0.14, 0.2), 3 of 57 cut at 1.8 s (stable 1 of 42); no saved result: `test-task-env.test.ts`. Fresh clone: every step passed; first failure 117.4 and 73.9 s, 71.7 after the second upgrade (stable 93.9, 61.6); fixes 15.2, 7.7, 15.9 s (stable 11.2, 14.4); told 3 to 4 s after the result (stable 1); tool hooks 0.03 s idle, 0.09 while tests run (stable 0.09, 0.09), 0 of 56 cut.
- beta.75, 2026-12-25 04:15Z, `1dd26167831a57b91abe29b4b105653fe5fb1be1` (row 601: local test runs at low priority): checked used store: every failure and fix told once, 11 to 27 s after the result (stable 11 to 14); first failure 302.8 s in the used worktree, 87.8 in the other, 72.9 after the second upgrade (stable 92.5, 101.2); fixes 27.8, 10.7, 20.8 s (stable 10.9, 14.5); tool hooks 0.63 s idle, 0.56 while tests run (stable 0.09, 0.11), 2 of 57 cut at 1.8 s (stable 0 of 42); no saved result: `test-task-env.test.ts`. Fresh clone: every step passed; first failure 105.8 and 71.1 s, 75.5 after the second upgrade (stable 85.6, 59.6); fixes 14.8, 9.7, 16.1 s (stable 9.4, 14.7); told 3 to 4 s after the result (stable 1); tool hooks 0.03 s idle, 0.04 while tests run (stable 0.09, 0.1), 0 of 56 cut.
- beta.76, 2026-12-25 05:46Z, `8972d01708f6ba7ce51c0214ea6f897e6f6a6cbf` (row 560: the edited test is listed and run first; row 559, second and third part): each check ran twice, the second time with longer waits (`d000d04054`, `88afb8e8d3`). Used store, second check: every failure and fix told once, 2 to 31 s after the result (stable 14 to 44); first failure 110.9 s in the used worktree, 32.1 in the other, 15.2 after the second upgrade (stable 143.9, 111.8); fixes 17.1, 28.8, 6.4 s (stable 10.9, 15.0); tool hooks 0.38 s idle, 0.63 while tests run (stable 0.14, 0.13), 3 of 57 cut at 1.8 s (stable 0 of 42); part "A fix" ran beside a search of ours, so the notes take the hook times of the first check; no saved result: `test-task-env.test.ts`; `project-migration/engine.test.ts` saved. Fresh clone, second check: every step passed; first failure 118.8 and 29.1 s, 16.2 after the second upgrade (stable 86.4, 59.7); fixes 13.1, 11.7, 4.2 s (stable 10.4, 13.4); told 1 to 2 s after the result (stable 1); tool hooks 0.03 s idle, 0.33 while tests run (stable 0.1, 0.1), 0 of 56 cut; `pid-file.testkit.test.ts` was overtaken again and saved 142 s after the second edit (row 631).
- beta.77, 2026-12-25 06:22Z, `fa8bfc723acb67c53f5c6eb0f3238fc8e5755d21` (row 600, a typical edit reads only what changed). Used store: every failure and fix told once, 2 to 33 s after the result (stable 11); first failure 112.3 s in the used worktree, 23.7 in the other, 16.8 after the second upgrade (stable 92.3, 80.2, after the way back); fixes 51.1, 15.9, 7.2 s (stable 12.5, 9.9); tool hooks 0.07 s idle, 0.66 while tests run (stable 0.11, 0.11), 2 of 57 cut at 1.8 s (stable 0 of 42); no saved result: `test-task-env.test.ts`. Fresh clone: every step passed; first failure 101.9 and 21.6 s, 16.2 after the second upgrade (stable 78.6, 59.7); fixes 10.5, 19.1, 4.1 s (stable 10.1, 15.6); told 1 to 2 s after the result (stable 1); tool hooks 0.03 s idle, 0.31 while tests run (stable 0.09, 0.10), 0 of 56 cut.
- beta.78, 2026-12-25 07:06Z, `0dcbcbaa84eaa67b83003738a822f156fc6291a6` (row 604, a start that runs short of time tells the recorded results; `stop` waits for a starting session). Used store: every failure and fix told once, 2 to 29 s after the result (stable 13 to 16); first failure 115.8 s in the used worktree, 29.1 in the other, 13.2 after the second upgrade (stable 91.3, 109.8, after the way back); fixes 23.0, 25.3, 5.9 s (stable 12.6, 10.9); tool hooks 0.32 s idle, 0.65 while tests run (stable 0.12, 0.15), 0 of 57 cut at 1.8 s; the first start after the upgrade was silent, its message came after 8.7 s with the third hook (7.5 s with beta.76 and beta.77), after the second upgrade with the second hook (stable after the way back: 4.2 s, second hook); no saved result: `test-task-env.test.ts`. Fresh clone: every step passed; first failure 112.6 and 23.8 s, 14.8 after the second upgrade (stable 80.7, 60.5); fixes 10.9, 22.4, 3.5 s (stable 11.5, 14.9); told 1 to 3 s after the result (stable 1); tool hooks 0.03 s idle, 0.31 while tests run (stable 0.08, 0.08), 0 of 56 cut.
- beta.79, 2026-12-25 07:54Z, `fff9f9e8506d1db1f0e5e2f2fa03bdee0ad2f678` (row 562, an idle Pi or OpenCode session is woken by a failure of its last edit). Used store: every failure and fix told once, 2 to 21 s after the result (stable 13 to 25; both hold the check's own `status --full`, row 661); first failure 103.6 s in the used worktree, 23.8 in the other, 14.8 after the second upgrade (stable 106.3, 85.3, after the way back); fixes 14.8, 22.5, 5.1 s (stable 14.5, 10.0), readable 3 to 4 s later with the beta; tool hooks 0.32 s idle, 0.63 while tests run (stable 0.12, 0.12), 0 of 59 cut; no saved result: `test-task-env.test.ts`. Fresh clone: every product step passed; first failure 106.5 and 21.3 s, 14.7 after the second upgrade (stable 75.7, 55.3); fixes 10.6, 11.9, 3.2 s (stable 9.4, 13.0); told 1 to 2 s after the result (stable 1); tool hooks 0.03 s idle, 0.30 while tests run (stable 0.08, 0.09), 0 of 56 cut. The last `stop` failed (row 664); the cleanup was proven afterwards. Published with row 662 open, as beta.67 to beta.78 have it and it needs more than 6,000 fresh failures at once.
- beta.80, 2026-12-25 08:33Z, `56336aca74ed9ccaec03739657d612eafd5cfd1c` (row 611, packages installed from a local folder are part of a test's inputs). Used store: every failure and fix told once, 2 to 23 s after the result's stamp (stable 17 to 31; both hold the check's own `status --full`, row 661); first failure 106.2 s in the used worktree, 34.3 in the other, 14.3 after the second upgrade (stable 150.7, 93.7, after the way back); fixes 47.5 (beside a removal of 78 worktrees on the same disk), 14.5, 7.1 s (stable 25.1, 13.8); tool hooks 0.12 s idle, 0.82 while tests run (stable 0.15, 0.45 of 4), 0 of 56 cut; no saved result: `test-task-env.test.ts`. Fresh clone: every step passed, cleanup proven; first failure 130.0 and 25.3 s, 19.2 after the second upgrade (stable 66.6, 94.9); fixes 11.8, 12.8, 4.1 s (stable 17.3, 11.3); told 1 to 2 s after the result (stable 1); tool hooks 0.03 s idle, 0.32 while tests run (stable 0.08, 0.09), 0 of 56 cut. Published with rows 662 and 665 open, as every beta since 67 has them.
- beta.81, 2026-12-25 09:13Z, `69e12f5fe07413bf5b924d947961d65a8161e114` (row 603, tests run when `node_modules` is a link out of the worktree). Used store: every failure and fix told once, 2 to 28 s after the result's stamp (stable 13 to 15; row 661 for both); first failure 124.0 s in the used worktree, 31.6 in the other, 16.3 after the second upgrade (stable 107.4, 103.5, after the way back); fixes 37.3, 14.8, 7.2 s (stable 15.4, 10.9); tool hooks 0.50 s idle, 0.75 while tests run (stable 0.12, 0.12), 1 of 61 cut (stable 1); five hooks in a row said nothing beside a saved fix (row 672); no saved result: `test-task-env.test.ts`. Fresh clone: every step passed, cleanup proven; first failure 119.6 (row 671) and 22.0 s, 16.5 after the second upgrade (stable 59.9, 105.5); fixes 12.2, 13.0, 3.7 s (stable 13.2, 10.8); told 1 to 2 s after the result (stable 1); tool hooks 0.03 s idle, 0.34 while tests run (stable 0.09, 0.09), 0 of 56 cut. Published with rows 662 and 665 open, as every beta since 67 has them.
- beta.82, 2026-12-25 10:00Z, `c3b47dad16af40ba7195d9cc42679cdaf0672d2c` (rows 615, 635 and 632: a command that waits for a result ends with the right answer and without long pauses). Used store: every failure and fix told once, 3 to 35 s after the result's stamp (stable 13 to 27; row 661 for both); first failure 122.7 s in the used worktree, 33.3 in the other, 15.6 after the second upgrade (stable 143.9, 97.9, after the way back); fixes 18.8, 27.5, 5.8 s (stable 23.8, 12.0); tool hooks 0.58 s idle, 0.87 while tests run (stable 0.14, 0.13), 3 of 62 cut (stable 0); five hooks in a row said nothing beside a saved fix (row 672); no saved result: `test-task-env.test.ts`. The disk was busy for both sides (`status --full` 27 s). Fresh clone: every step passed, cleanup proven; first failure 120.1 (row 671) and 24.0 s, 18.8 after the second upgrade (stable 73.7, 98.7); fixes 11.9, 13.1, 4.1 s (stable 17.4, 11.3); told 1 to 3 s after the result (stable 1 to 2); tool hooks 0.03 s idle, 0.33 while tests run (stable 0.10, 0.10), 0 of 56 cut. Published with rows 662 and 665 open, as every beta since 67 has them.
- beta.88, 2026-12-25 10:39Z, `529669b97af577c0ad13e3b74ab856578eb751b0` (row 665, a session that starts beside very many failures). First check with the repaired timing (`c565423d9f`: times count until the result can be read, and no slow status call sits before the next tool call), so its fix and message times do not compare with the lines above. Used store: every failure and fix told once, 0.4 to 1.0 s after the result was readable (stable 0.6 to 1.2); first failure 125.4 s in the used worktree, 33.7 in the other, 14.5 after the second upgrade (stable 99.7, 98.6, after the way back); fixes 24.7 (while older tests ran; stable 73.4), 12.6, 7.4 s (stable 11.1); tool hooks 0.33 s idle, 0.85 while tests run (stable 0.12, 0.15), 0 of 46 cut; no saved result: `test-task-env.test.ts`. Fresh clone: every step passed, cleanup proven; first failure 121.0 (row 671) and 24.9 s, 18.4 after the second upgrade (stable 64.5, 87.9); fixes 24.9 (while older tests ran; stable 17.4), 7.4, 4.3 s (stable 11.1); told 0.3 to 0.8 s after readable (stable 0.1 to 0.3); tool hooks 0.03 s idle, 0.34 while tests run (stable 0.09, 0.12), 0 of 46 cut. Published with row 662 open, as every beta since 67 has it. Its review runs.
- beta.89, 2026-12-25 11:13Z, `61fc44970a080ed185871bd79ad8892513535968` (row 609, two cases of an old pass). Used store: every failure and fix told once, 0.4 to 0.6 s after the result was readable (stable 0.5 to 1.1), one 4.5 s because the hook before it was cut; first failure 119.8 s in the used worktree (row 676), 27.0 in the other, 15.8 after the second upgrade (stable 97.4, 87.7, after the way back); fixes 21.1 (while older tests ran; stable 14.2), 13.5, 6.9 s (stable 10.4); tool hooks 0.32 s idle, 0.66 while tests run (stable 0.09, 0.15), 1 of 47 cut; no saved result: `test-task-env.test.ts`. Fresh clone: every step passed, cleanup proven; first failure 112.5 (row 671; the coordinator removed old folders on the same disk during its first minute) and 22.1 s, 17.4 after the second upgrade (stable 54.8, 80.2); fixes 22.9 (while older tests ran; stable 14.8), 7.2, 3.7 s (stable 9.7); told 0.3 to 0.9 s after readable (stable 0.1 to 0.2); tool hooks 0.03 s idle, 0.33 while tests run (stable 0.08, 0.08), 0 of 46 cut. Published with rows 662 and 677 open, as earlier betas have them; both are in its notes.
- beta.93, 2026-12-25 11:46Z, `441d21557559019bf2d935d26d7696e07b84c4b1` (row 671, the first result in a fresh clone is kept). Used store: every failure and fix told once, 0.3 to 0.6 s after the result was readable (stable 0.5 to 1.0), one 4.4 s with the third tool call; first failure 124.6 s in the used worktree (row 676), 33.7 in the other, 15.4 after the second upgrade (stable 91.8, 84.5, after the way back); fixes 20.1 (while older tests ran; stable 14.5), 12.1, 7.6 s (stable 10.4); tool hooks 0.04 s idle, 0.83 while tests run (stable 0.10, 0.11), 0 of 47 cut; no saved result: `test-task-env.test.ts`. Fresh clone: every step passed, cleanup proven; first failure 45.0 and 25.1 s (beta.89: 112.5, 22.1), 18.4 after the second upgrade (stable 63.5, 86.3); fixes 3.3, 7.8, 4.3 s (stable 16.1, 10.7); told 0.3 to 0.8 s after readable (stable 0.1 to 0.2); tool hooks 0.31 s for about 50 s after the first result, while the rest was still listed (before, that listing ended ahead of the first result), then 0.03 (stable 0.09), 0 of 46 cut. CI: one Pi test with a dead daemon failed on Linux, unrelated, and passed in the two later candidates. Published with rows 662 and 677 open, both in its notes. There are no beta.90 to beta.92.
- beta.97, 2026-12-25 12:21Z, `e7ceefbe8077d3ca5e38d8e72667205f21e55aa7` (row 677, a commit during the first part no longer drops the other tests), alone. Used store: every failure and fix told once, 0.3 to 0.6 s after the result was readable (stable 0.5 to 0.9); first failure 115.1 s in the used worktree (row 676), 32.2 in the other, 18.0 after the second upgrade (stable 104.5, 83.5, after the way back); fixes 22.3 (while older tests ran; stable 19.0), 11.7, 7.3 s (stable 10.2); tool hooks 0.32 s idle, 0.63 while tests run (stable 0.09, 0.12), 3 of 46 cut, all while older tests ran after the first fix (earlier betas 0 to 3); no saved result: `test-task-env.test.ts`. Fresh clone: every step passed, cleanup proven; first failure 50.6 and 24.8 s, 18.0 after the second upgrade (stable 60.3, 80.2); fixes 3.5, 7.2, 4.7 s (stable 15.1, 9.9); told 0.3 s after readable (stable 0.1 to 0.2); tool hooks 0.31 s while the rest is listed, 0.69 while tests run (stable 0.08, 0.10), 0 of 46 cut. All Linux CI green. There are no beta.94 to beta.96.
- beta.98, 2026-12-25 12:56Z, `73f7bf0ec5291b56b37dda21db8e6862f44d3506` (row 662, an edit that breaks thousands of tests is told), alone. Used store: every failure and fix told once, 0.3 to 0.6 s after the result was readable (stable 0.6 to 1.0), one 4.2 s because the hook before it carried the late start message (the same explains beta.93's 4.4); first failure 123.0 s in the used worktree (row 676: mostly the check's copy), 31.7 in the other, 19.6 after the second upgrade (stable 101.2, 91.6, after the way back); fixes 24.4 (while older tests ran; stable 18.6), 14.6, 7.0 s (stable 10.7); tool hooks 0.32 s idle, 0.58 while tests run (stable 0.09, 0.12), 0 of 47 cut; no saved result: `test-task-env.test.ts`. Fresh clone: every step passed, cleanup proven; first failure 47.9 and 25.4 s, 18.8 after the second upgrade (stable 62.4, 87.0); fixes 3.5, 7.8, 5.4 s (stable 16.5, 10.6); told 0.3 to 0.4 s after readable (stable 0.1 to 0.2); tool hooks 0.31 s while the rest is listed (stable 0.09), 0 of 46 cut. "Not confirmed" (row 669): 12 of 12 told results, stable 0 of 8. All Linux CI green; macOS failed in the Rust tests, as on the betas before.
- beta.99, 2026-12-25 13:34Z, `b3ed3eee3547a7c1c30ec6a43023b0962bb024e5` (rows 616, 623 and 624, waits at tool calls), a group of three; nothing new in its checks. Used store: tool hooks 0.03 s idle (beta.98 0.32, stable 0.12), 0.55 while tests run (0.58, stable 0.14), 0 of 47 cut; every failure and fix told once, 0.3 to 0.6 s after the result was readable (stable 0.5 to 0.9), one 4.8 s because the hook before it carried the late start message; first failure 120.1 s in the used worktree, 35.3 in the other, 19.1 after the second upgrade (stable 110.5, 102.0, after the way back); fixes 23.9 (while older tests ran; stable 18.7), 12.1, 6.4 s (stable 13.7); no saved result: `test-task-env.test.ts`. Fresh clone: every step passed, cleanup proven; tool hooks 0.02 s (beta.98 0.31 while the rest is listed, stable 0.08), 0.32 with a message, 0.71 at most, 0 of 46 cut; first failure 53.0 and 32.3 s, 19.0 after the second upgrade (stable 68.1, 111.8); fixes 3.9, 8.2, 3.9 s (stable 16.9, 12.1); told 0.3 to 0.4 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 12 of 12 told results, stable 0 of 8. All Linux CI green; macOS failed in the Rust tests, as on the betas before.
- beta.100, 2026-12-25 14:52Z, `afa251cac3c969b08a437c707f23af0610f6acd9` (rows 668 A and B, messages beside tens of thousands of known failures, and 675, a test), published alone. Used store: tool hooks 0.03 s idle (stable 0.13), 0.73 while tests run (beta.99 0.55, stable 0.15), 0 of 48 cut; every failure and fix told once, 0.3 to 0.8 s after the result was readable (stable 0.6 to 1.1), one 8.8 s: the hook before it carried the late start message and the one after ran out of time while it read; first failure 133.6 s in the used worktree, 33.7 in the other, 15.0 after the second upgrade (stable 103.9, 91.1, after the way back); fixes 22.0 (while older tests ran; stable 20.7), 13.7, 6.6 s (stable 16.3); no saved result: `test-task-env.test.ts`. Fresh clone, second run: every step passed, cleanup proven; tool hooks 0.02 s (stable 0.10), 0.3 with a message, 0.81 at most, 0 of 46 cut; first failure 47.0 and 24.8 s, 17.8 after the second upgrade (stable 84.3, 62.1); fixes 3.9, 7.2, 3.9 s (stable 10.6, 15.7); told 0.3 to 0.8 s after readable (stable 0.1 to 0.4). Fresh clone, first run: stopped at the first session's start, which said nothing (hook 1.655 s; the daemon had not made its store after 2.2 s), and its cleanup was not proven until it was run again; about 87 GB of old check stores had been unlinked on that disk one minute before. Then six installs of beta.99 and six of beta.100 in turns with two starts each: 24 of 24 starts with their message, 0.08 to 0.52 s. "Not confirmed" (row 669): 11 of 12 told results, stable 0 of 8. All Linux CI green; macOS failed in the Rust tests, as on the betas before.
- beta.101, 2026-12-25 15:32Z, `44b16235afa3a95dab0392a8283e0da643703a7c` (row 669 A, a busy engine no longer keeps a hook silent), published alone. Used store, on an overloaded computer (load up to 33, partly our own builds and a worker's suite): tool hooks 0.04 s idle (stable 0.16), 0.94 while tests run (beta.99 0.55, beta.100 0.73, stable 0.17), 4 of 47 cut and the first start silent (stable 1 of 37 cut); the cut hooks lost their time while they read, not while they waited for the engine; every failure and fix told once, 0.1 to 0.9 s after the result was readable (stable 0.8 to 2.7), one 4.6 s after the late start message; first failure 133.4 s in the used worktree, 34.4 in the other, 15.8 after the second upgrade (stable 124.5, 112.3, after the way back); fixes 27.7 (while older tests ran; stable 29.3), 14.8, 6.8 s (stable 11.9); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.03 s, also with a message (beta.100 0.3; stable 0.12), 0.92 at most, 0 of 46 cut; first failure 45.1 and 24.9 s, 19.9 after the second upgrade (stable 102.9); fixes 4.1, 10.1, 4.1 s (stable 11.2); told 0.0 to 0.4 s after readable (stable 0.2 to 0.3). Not required and red: after the rollback one session start of the stable said nothing (1.785 s), so its steps in that worktree were left out. "Not confirmed" (row 669): 12 of 12, stable 0 of 6. CI: one test of the Pi extension with a stand-in for Squeal failed (`pi-silence.test.ts`, also red on 79 and 93) and passed when its job ran again; all other Linux jobs green; macOS failed in the Rust tests.
- beta.102, 2026-12-25 16:19Z, `c9f1a3cf0ec80dfcf2fd8c30af0ce76b35ef985a` (row 685, a new worktree of a large store hears its messages while tests run), published alone. Used store: tool hooks 0.04 s idle (stable 0.12), 0.89 while tests run (stable 0.15), 1 of 47 cut (stable 0 of 37); every failure and fix told once, 0.1 to 0.7 s after the result was readable (stable 0.7 to 1.5), one after 4.8 s with the third hook; first failure 120.4 s in the used worktree, 34.2 in the other, 28.2 after the second upgrade (stable 92.3 and 131.1, after the way back); fixes 25.6 (while older tests ran; stable 29.2), 13.5, 7.1 s (stable 11.5); no saved result: `test-task-env.test.ts`. Fresh clone: every step passed, cleanup proven; tool hooks 0.02 s idle, 0.04 while tests run (stable 0.10, 0.11), 0 of 46 cut; first failure 49.0 and 25.5 s, 19.8 after the second upgrade (stable 61.8, 77.4); fixes 3.7, 7.5, 4.3 s (stable 17.9, 10.9); told 0.0 to 0.3 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 12 of 13, stable 0 of 9. CI: all Linux jobs green; macOS failed in the Rust tests.
- beta.103, 2026-12-25 17:00Z, `5a01a8db03d0cbad5cb6347ba1a0d2d1541773e3` (rows 730 and 733, a remote pytest run that comes back here crashed the daemon, and its saved result was not current). Used store: tool hooks 0.04 s idle (stable 0.11), 0.86 while tests run (stable 0.12), 1 of 47 cut (stable 0 of 37); every failure and fix told once, 0.1 to 0.6 s after the result was readable (stable 0.5 to 1.0), one after 4.9 s with hook 3; first failure 125.6 s in the used worktree, 33.9 in the other, 18.9 after the second upgrade (stable 84.2 and 100.6, after the way back); fixes 21.7 (while older tests ran; stable 16.1), 13.7, 6.2 s (stable 10.9); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.08), 0 of 46 cut; first failure 38.2 and 23.2 s, 18.0 after the second upgrade (stable 54.7, 75.2); fixes 3.7, 6.6, 3.9 s (stable 14.5, 9.6); told 0.0 to 0.8 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 11 of 12, stable 0 of 8. CI: one TypeScript test that this beta does not touch (`forgotten-await.test.ts`) failed once and passed when its job ran again; all other Linux jobs green; macOS failed in the Rust tests.
- beta.104, 2026-12-25 17:28Z, `ce8056ac5198bc6809a723a93716645800fbb190` (rows 676, 672, 673, 674: a rewritten package file with the same content keeps the runners, looks that find nothing new prove nothing again, a test edited during its first run starts at once). Used store: tool hooks 0.04 s idle (stable 0.09), 0.92 while tests run (stable 0.14), 2 of 47 cut (stable 0 of 37); every failure and fix told once, 0.1 to 0.4 s after the result was readable (stable 0.6 to 1.0), one after 3.4 s with hook 3; first failure 52.0 s in the used worktree, 31.9 in the other, 17.4 after the second upgrade (stable 90.3 and 97.0, after the way back); fixes 7.2 (the first after the switch; stable 15.7), 12.4, 5.9 s (stable 10.6); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.08), 0 of 46 cut; first failure 47.3 and 25.7 s, 17.6 after the second upgrade (stable 54.9, 84.3); fixes 3.7, 7.0, 3.7 s (stable 13.5, 9.9); told 0.0 to 0.3 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 12 of 12, stable 0 of 8. CI: all Linux jobs green; macOS failed in the Rust tests.
- beta.105, 2026-12-25 17:58Z, `9f18f75fbb721ae24703dc638f70cd08079f9e2a` (rows 680, 684, 688: an open session keeps its daemon, status calls no edited file current without a daemon, queued files stand under Pending). Used store: tool hooks 0.04 s idle (stable 0.10), 0.83 while tests run (stable 0.17), 1 of 47 cut (stable 0 of 37); every failure and fix told once, 0.1 to 0.4 s after the result was readable (stable 0.6 to 1.7), one after 3.4 s with hook 3; first failure 50.4 s in the used worktree, 25.0 in the other, 18.1 after the second upgrade (stable 101.4 and 94.5, after the way back); fixes 7.2 (the first after the switch; stable 20.0), 12.6, 6.8 s (stable 12.1); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.10), 0 of 46 cut; first failure 48.8 and 26.1 s, 18.7 after the second upgrade (stable 56.9, 83.8); fixes 3.5, 6.8, 4.1 s (stable 14.1, 10.6); told 0.0 to 0.3 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 12 of 12, stable 0 of 8. CI: all Linux jobs green (parity after one rerun); macOS failed in the Rust tests.
- beta.106, 2026-12-25 18:27Z, `b276ffa27ea7b45dc82a68b8e08c6254d0fab3c4` (row 681: start, status and run ask again when all places of the daemon are taken). Used store: tool hooks 0.04 s idle (stable 0.09), 0.64 while tests run (stable 0.14), 0 of 47 cut (stable 0 of 37); every failure and fix told once, 0.1 to 0.4 s after the result was readable (stable 0.5 to 1.2), one after 3.3 s with hook 3; first failure 49.3 s in the used worktree, 33.4 in the other, 19.4 after the second upgrade (stable 82.5 and 104.9, after the way back); fixes 7.6 (the first after the switch; stable 20.0), 15.1, 5.9 s (stable 11.0); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.09), 0 of 46 cut; first failure 45.7 and 24.2 s, 18.8 after the second upgrade (stable 62.6, 84.4); fixes 3.7, 6.4, 4.1 s (stable 16.6, 11.6); told 0.0 to 0.3 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 12 of 12, stable 0 of 8. CI: all Linux jobs green, `pi-silence.test.ts` and `store/prune-vacuum.test.ts` after a rerun; macOS failed in the Rust tests.
- beta.107, 2026-12-25 18:57Z, `95497aae2f0dac9bd2176573095125da2f3dfdfb` (row 686: a listing opens a missing folder once, one look at the sessions proves the clone once). Used store: tool hooks 0.04 s idle (stable 0.10), 1.26 while tests run (stable 0.15), 2 of 47 cut (stable 0 of 37); every failure and fix told once, 0.1 to 0.4 s after the result was readable (stable 0.5 to 1.2), one after 3.4 s with hook 3; first failure 51.7 s in the used worktree, 34.1 in the other, 18.1 after the second upgrade (stable 96.1 and 87.9, after the way back); fixes 7.9 (the first after the switch; stable 14.9), 13.3, 6.8 s (stable 10.4); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.08), 0 of 46 cut; first failure 47.9 and 24.0 s, 18.0 after the second upgrade (stable 57.7, 92.0); fixes 3.9, 6.8, 4.1 s (stable 16.5, 13.7); told 0.0 to 0.6 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 11 of 12, stable 0 of 8. CI: all Linux jobs green, `daemon/exec-requests.test.ts` and `late_ready` after a rerun; macOS failed in the Rust tests.
- beta.108, 2026-12-25 19:26Z, `3366849fa4e89910734c7cb47f00cd9e995aa12d` (row 679: a start message names the newest failures first). Used store: tool hooks 0.04 s idle (stable 0.09), 0.56 while tests run (stable 0.11), 1 of 47 cut (stable 0 of 37); every failure and fix told once, 0.1 to 0.4 s after the result was readable (stable 0.5 to 1.0), one after 3.4 s with hook 3; first failure 53.2 s in the used worktree, 33.2 in the other, 19.7 after the second upgrade (stable 98.8 and 109.3, after the way back); fixes 7.1 (the first after the switch; stable 26.8), 10.9, 5.9 s (stable 13.7); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.08), 0 of 46 cut; first failure 47.8 and 24.9 s, 15.6 after the second upgrade (stable 54.7, 75.2); fixes 3.7, 6.3, 3.7 s (stable 13.5, 10.1); told 0.0 to 0.6 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 11 of 12, stable 0 of 8. CI: all Linux jobs green in the first run; macOS failed in the Rust tests.
- beta.109, 2026-12-25 19:52Z, `411b823afd8a5bc7d53d8a5896fa5d449e9d4278` (row 690: an owed commit line no longer makes each silent hook read everything). Used store: tool hooks 0.03 s idle (stable 0.10), 0.05 while tests run (stable 0.12), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.1 to 0.4 s after the result was readable (stable 0.5 to 0.9); first failure 47.3 s in the used worktree, 23.9 in the other, 17.2 after the second upgrade (stable 86.4 and 92.1, after the way back); fixes 5.8 (the first after the switch; stable 25.5), 11.1, 6.1 s (stable 10.7); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.08), 0 of 46 cut; first failure 44.0 and 22.4 s, 17.6 after the second upgrade (stable 52.6, 73.8); fixes 3.3, 6.3, 3.9 s (stable 13.0, 9.5); told 0.0 to 0.6 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 11 of 12, stable 0 of 8. CI: all Linux jobs green, Rust and parity in the second run; macOS failed in the Rust tests.
- beta.110, 2026-12-25 20:19Z, `5f738fe82f26b39a25cd423154b8e8e5662f2f3e` (rows 625, 634, 640: the hook before an edit asks for news first, a proven fix is told at once, a slow comparison costs one hook). Used store: tool hooks 0.03 s idle (stable 0.09), 0.06 while tests run (stable 0.11), 0 of 47 cut (stable 0 of 37); every failure and fix told once, 0.1 to 0.4 s after the result was readable (stable 0.5 to 1.0), one after 3.3 s with hook 3; first failure 47.9 s in the used worktree, 29.1 in the other, 17.2 after the second upgrade (stable 75.4 and 84.7, after the way back); fixes 6.6 (the first after the switch; stable 13.5), 11.1, 5.9 s (stable 10.0); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.08), 0 of 46 cut; first failure 43.2 and 21.6 s, 16.2 after the second upgrade (stable 50.4, 71.3); fixes 3.3, 6.3, 3.9 s (stable 12.6, 9.7); told 0.0 to 0.6 s after readable (stable 0.1). "Not confirmed" (row 669): 11 of 12, stable 0 of 8. CI: all Linux jobs green, parity in the second run (row 699); macOS failed in the Rust tests.
- beta.111, 2026-12-25 20:48Z, `e8c7f806ef74cbc3381c0558c35b50a143e0b997` (row 740: a Python syntax error is told, a computed import no longer hides results). Used store: tool hooks 0.04 s idle (stable 0.10), 0.05 while tests run (stable 0.12), 0 of 47 cut (stable 0 of 37); every failure and fix told once, 0.1 to 0.4 s after the result was readable (stable 0.5 to 1.0), one after 3.3 s with hook 3; first failure 41.9 s in the used worktree, 31.0 in the other, 17.0 after the second upgrade (stable 94.5 and 102.5, after the way back); fixes 7.5 (the first after the switch; stable 15.0), 11.7, 5.9 s (stable 11.0); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.09), 0 of 46 cut; first failure 47.2 and 24.2 s, 17.3 after the second upgrade (stable 61.6, 78.0); fixes 3.7, 6.1, 4.1 s (stable 13.9, 9.7); told 0.0 to 0.6 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 11 of 12, stable 0 of 8. CI: all Linux jobs green in the first run; macOS failed in the Rust tests.
- beta.112, 2026-12-25 21:15Z, `f995cc2f1db38c6b3d1854447c933fa71e7ac8cb` (row 602: waiting files of one worktree run side by side, a run that waits for its save holds nobody). Used store: tool hooks 0.04 s idle (stable 0.09), 0.06 while tests run (stable 0.12), 0 of 47 cut (stable 1 of 37); every failure and fix told once, 0.1 to 0.4 s after the result was readable (stable 0.5 to 2.0), one after 3.3 s with hook 3; first failure 52.3 s in the used worktree, 31.7 in the other, 15.3 after the second upgrade (stable 86.4 and 80.2, after the way back); fixes 6.2 (the first after the switch; stable 15.1), 11.0, 5.9 s (stable 10.1); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.08), 0 of 46 cut; first failure 37.6 and 25.4 s, 19.0 after the second upgrade (stable 54.7, 80.3); fixes 3.5, 6.8, 4.3 s (stable 13.9, 10.1); told 0.0 to 0.7 s after readable (stable 0.1). "Not confirmed" (row 669): 11 of 12, stable 0 of 8. CI: all Linux jobs green in the first run; macOS failed in the Rust tests.
- beta.113, 2026-12-25 21:44Z, `a25bbd8c8f143b6b88b58a8f3c5304e5d3649e17` (row 734: a branch switch counts as catch-up; one Python import graph and one compiled installation over the runs). Used store: tool hooks 0.04 s idle (stable 0.10), 0.16 while tests run (stable 0.11), 0 of 47 cut (stable 0 of 37); every failure and fix told once, 0.1 to 0.4 s after the result was readable (stable 0.5 to 1.2), one after 3.3 s with hook 3; first failure 52.5 s in the used worktree, 37.5 in the other, 20.4 after the second upgrade (stable 93.0 and 95.3, after the way back); fixes 7.4 (the first after the switch; stable 20.0), 11.7, 6.1 s (stable 19.6); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.08), 0 of 46 cut; first failure 40.4 and 24.3 s, 17.6 after the second upgrade (stable 55.5, 77.8); fixes 3.5, 6.3, 3.7 s (stable 13.8, 10.1); told 0.0 to 0.3 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 12 of 12, stable 0 of 8. CI: all Linux jobs green but one test, `project_node::changed_at_inventory_ack_bars_the_report_even_if_restored_before_next_step`: row 704, repaired in beta.114 (forced order: 0 of 242 with the repair); macOS failed in the Rust tests.
- beta.114, 2026-12-25 22:13Z, `fdd20c5937a2cfd134ff2fc51856cbeab9554e53` (row 701: Vitest results in a repository that does not ignore node_modules; row 704: a commit during a listing no longer starts the runner again). Used store: tool hooks 0.04 s idle (stable 0.09), 0.17 while tests run (stable 0.15), 0 of 47 cut (stable 0 of 37); every failure and fix told once, 0.1 to 0.4 s after the result was readable (stable 0.6 to 1.2), one after 3.3 s with hook 3; first failure 41.6 s in the used worktree, 37.2 in the other, 18.7 after the second upgrade (stable 86.6 and 91.8, after the way back); fixes 7.4 (the first after the switch; stable 17.0), 11.6, 7.0 s (stable 12.1); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.08), 0 of 46 cut; first failure 47.6 and 24.7 s, 16.0 after the second upgrade (stable 51.7, 85.3); fixes 3.9, 6.3, 3.7 s (stable 13.5, 10.5); told 0.0 to 0.7 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 11 of 12, stable 0 of 8. CI: all Linux jobs green; macOS failed in the Rust tests.
- beta.115, 2026-12-25 22:52Z, `4604581812ae0a20119b287552781cc6cab47cf3` (rows 735 and 697: a full run right after a start waits for the listing; row 737: tests without a result are named with the reason). Used store: tool hooks 0.04 s idle (stable 0.13), 0.28 while tests run (stable 0.17), 0 of 47 cut (stable 0 of 37); every failure and fix told once, 0.1 to 0.4 s after the result was readable (stable 0.6 to 1.4), one after 3.4 s with hook 3; first failure 41.1 s in the used worktree, 29.4 in the other, 17.2 after the second upgrade (stable 101.2 and 126.4, after the way back); fixes 7.7 (the first after the switch; stable 22.0), 11.8, 6.6 s (stable 10.9); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.03 s (stable 0.11), 1 of 47 cut; first failure 46.7 and 30.6 s, 23.1 after the second upgrade (stable nan, 94.2); fixes 3.9, 7.9, 4.9 s (stable nan, 10.0); told 0.0 to 0.1 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 12 of 12, stable 0 of 6. CI: one new test failed in the Linux Rust jobs, a fault of the test (the stand-in for pytest ran one of two files), repaired in the line of 117; the other Linux jobs green; macOS failed in the Rust tests.
- beta.116, 2026-12-25 23:24Z, `ae066004a4b7a69f41e88f13efb82103a230c1a5` (row 700: a new or removed file with a longer extension runs the Vitest test again). Used store: tool hooks 0.04 s idle (stable 0.09), 0.28 while tests run (stable 0.12), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.1 to 0.4 s after the result was readable (stable 0.5 to 1.1); first failure 53.7 s in the used worktree, 33.5 in the other, 19.8 after the second upgrade (stable 90.8 and 99.7, after the way back); fixes 6.7 (the first after the switch; stable 18.2), 12.0, 6.4 s (stable 10.8); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.03 s (stable 0.11), 0 of 46 cut; first failure 45.6 and 23.3 s, 21.0 after the second upgrade (stable 60.0, 87.0); fixes 3.7, 7.9, 4.7 s (stable 14.7, 10.1); told 0.0 to 0.8 s after readable (stable 0.2 to 0.3). "Not confirmed" (row 669): 11 of 12, stable 0 of 8. CI: one test red in the full suite (the key-format alarm asks for a validity case; the cases are in the line of 117), one test red in the Linux Rust jobs (known from 115, repaired in 117); the other Linux jobs green; macOS not read.
- beta.117, 2026-12-26 00:21Z, `08a2b5cdf1ac456aa06b8262aca3d60173ec2d67` (row 711: Squeal starts again after a crash, a failed start is told; row 700: a stored wrong pass of an older beta no longer counts). Used store: tool hooks 0.04 s idle (stable 0.12), 0.35 while tests run (stable 0.14), 0 of 47 cut (stable 0 of 37); every failure and fix told once, 0.1 to 0.4 s after the result was readable (stable 0.8 to 1.6), one after 3.6 s with hook 3; first failure 45.4 s in the used worktree, 32.6 in the other, 19.1 after the second upgrade (stable 105.0 and 98.1, after the way back); fixes 8.3 (the first after the switch; stable 15.6), 12.7, 6.8 s (stable 11.8); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.09), 0 of 46 cut; first failure 40.5 and 25.4 s, 16.4 after the second upgrade (stable 66.4, 92.5); fixes 3.5, 6.9, 3.7 s (stable 14.3, 10.5); told 0.0 to 0.3 s after readable (stable 0.1 to 0.3). "Not confirmed" (row 669): 12 of 12, stable 0 of 8. CI: Linux green (full suite, Rust, parity, packages); the private-material check red for a made-up test line, repaired in the line of 118; macOS still running or not read.
- beta.118, 2026-12-26 00:51Z, `07468acbddb2236348177f4d27600b3d4fd95da4` (rows 699, 702: a tool call that runs out of time tells what it knows, a wait for a busy Squeal is no slow comparison; rows 691, 692: one comparison per call). Used store: tool hooks 0.04 s idle (stable 0.09), 0.35 while tests run (stable 0.12), 1 of 47 cut (stable 0 of 37); every failure and fix told once, 0.1 to 0.4 s after the result was readable (stable 0.6 to 1.0), one after 3.4 s with hook 3; first failure 40.3 s in the used worktree, 25.6 in the other, 16.3 after the second upgrade (stable 79.5 and 88.2, after the way back); fixes 7.0 (the first after the switch; stable 17.2), 11.5, 6.2 s (stable 10.3); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.09), 0 of 46 cut; first failure 45.1 and 22.3 s, 15.8 after the second upgrade (stable 63.1, 81.7); fixes 3.5, 7.0, 3.9 s (stable 14.1, 11.3); told 0.0 to 0.6 s after readable (stable 0.1 to 0.5). "Not confirmed" (row 669): 11 of 12, stable 0 of 8. CI: Linux green (full suite, Rust, parity, packages, private material); macOS red with three tests (deferred)
- beta.119, 2026-12-26 01:31Z, `62c9d5c83d739a504992b937d81ee4c3f83d17dd` (row 718: a new file that settings lead an import to runs its Vitest tests again). Used store: tool hooks 0.04 s idle (stable 0.09), 0.06 while tests run (stable 0.11), 1 of 47 cut (stable 0 of 37); every failure and fix told once, 0.1 to 0.4 s after the result was readable (stable 0.5 to 0.9), one after 3.4 s with hook 3; first failure 48.7 s in the used worktree, 24.0 in the other, 16.8 after the second upgrade (stable 73.3 and 80.4, after the way back); fixes 7.3 (the first after the switch; stable 13.8), 11.1, 5.9 s (stable 10.4); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.08), 0 of 46 cut; first failure 42.2 and 22.5 s, 15.8 after the second upgrade (stable 49.6, 75.3); fixes 3.3, 6.6, 3.7 s (stable 12.4, 8.9); told 0.0 to 0.6 s after readable (stable 0.1). "Not confirmed" (row 669): 11 of 13, stable 0 of 9. CI: Linux green but for one start test on x64, which fails as often on beta.118 and only on an overloaded machine; macOS red (deferred)
- beta.120, 2026-12-26 02:03Z, `0e86edd3fed2495f62ff6535ed79e9346032a9b4` (row 768: the age of the last look at the files is measured without the clock, so sleep and clock changes silence no session). Used store: tool hooks 0.04 s idle (stable 0.11), 0.20 while tests run (stable 0.14), 0 of 47 cut (stable 0 of 37); every failure and fix told once, 0.1 to 0.5 s after the result was readable (stable 0.6 to 1.2), one after 3.5 s with hook 3; first failure 50.2 s in the used worktree, 24.8 in the other, 15.4 after the second upgrade (stable 91.1 and 97.7, after the way back); fixes 6.7 (the first after the switch; stable 15.2), 12.4, 5.9 s (stable 12.6); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.10), 0 of 46 cut; first failure 43.9 and 22.5 s, 16.2 after the second upgrade (stable 54.4, 73.8); fixes 3.5, 6.6, 3.9 s (stable 13.1, 9.6); told 0.0 to 0.3 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 12 of 12, stable 0 of 8. CI: Linux green (full suite, Rust, parity, packages, private material); macOS still runs (deferred)
- beta.122, 2026-12-26 02:52Z, `70fec1a49e8f9e6f415ab99f3e8581aed43aecb1` (row 775: a listing after a restart watches the exact inputs of every part, so no repository lists again without an end; contains 725 and 714 of the unpublished beta.121). Used store: tool hooks 0.04 s idle (stable 0.12), 0.08 while tests run (stable 0.12), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.1 to 0.4 s after the result was readable (stable 0.5 to 1.0); first failure 38.4 s in the used worktree, 24.1 in the other, 17.3 after the second upgrade (stable 76.5 and 89.2, after the way back); fixes 6.0 (the first after the switch; stable 16.3), 11.4, 6.1 s (stable 9.9); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.09), 0 of 46 cut; first failure 37.0 and 24.1 s, 16.4 after the second upgrade (stable 57.1, 73.6); fixes 3.7, 7.2, 3.9 s (stable 14.2, 9.4); told 0.0 to 0.4 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 12 of 12, stable 0 of 8. CI: Linux green (full suite, Rust, parity, packages, private material); macOS still runs (deferred)
- beta.123, 2026-12-26 03:22Z, `5600f92715ac7fb96e2f8582d9b3ad1d35ab533b` (rows 715 and 716: news of a first part is told as confirmed, and a tool call does not wait again for the report of a commit). Used store: tool hooks 0.04 s idle (stable 0.13), 0.06 while tests run (stable 0.14), 1 of 46 cut (stable 1 of 37); every failure and fix told once, 0.4 to 1.1 s after the result was readable (stable 0.6 to 2.0); first failure 42.3 s in the used worktree, 24.6 in the other, 18.1 after the second upgrade (stable 98.3 and 120.2, after the way back); fixes 6.9 (the first after the switch; stable 20.0), 12.1, 6.2 s (stable 11.9); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.10), 0 of 46 cut; first failure 47.9 and 22.6 s, 16.0 after the second upgrade (stable 58.6, 78.8); fixes 3.6, 7.0, 4.1 s (stable 14.8, 9.4); told 0.1 to 0.3 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 2 of 12, stable 0 of 8. CI: Linux green (full suite, Rust, packages, private material; parity with one known flaky test, `late_ready::released_before_the_handoff_joins_on_the_strict_path`); macOS still runs (deferred)
- beta.124, 2026-12-26 03:56Z, `45e2bec31e37b51d3b36bf2bd7f6f16272d6f7c8` (row 770: the first session registers after a stable that was stopped by hand, whatever the umask). Used store: tool hooks 0.04 s idle (stable 0.10), 0.06 while tests run (stable 0.12), 1 of 46 cut (stable 0 of 37); every failure and fix told once, 0.3 to 0.7 s after the result was readable (stable 0.5 to 1.0); first failure 52.5 s in the used worktree, 29.2 in the other, 17.6 after the second upgrade (stable 78.6 and 91.4, after the way back); fixes 6.0 (the first after the switch; stable 17.8), 18.8, 6.1 s (stable 10.6); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.10), 0 of 46 cut; first failure 40.2 and 23.5 s, 17.4 after the second upgrade (stable 51.5, 73.6); fixes 3.9, 6.4, 3.9 s (stable 13.9, 9.2); told 0.1 to 0.7 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 1 of 12, stable 0 of 8. CI: Linux green (full suite, Rust, packages, private material); parity: the known flaky test `history::arrival::lost_live_vote` failed once and passed when repeated; the job "CLI parity and engine" reached its 25 minute limit after 457 of 457 assembly tests in both Node pairings, its last 18 tests and clippy ran on this host on the same commit; macOS failed as on all recent betas (deferred)
- beta.125, 2026-12-26 04:27Z, `e1b243206185c3d6ad332b08c654ce8ce7602b02` (row 788: with `isolate: false` the setup files run again for every test file, and old results of such projects are not believed). Used store: tool hooks 0.04 s idle (stable 0.13), 0.08 while tests run (stable 0.14), 0 of 46 cut (stable 1 of 37); every failure and fix told once, 0.3 to 0.6 s after the result was readable (stable 0.6 to 2.5); first failure 41.0 s in the used worktree, 34.5 in the other, 15.9 after the second upgrade (stable 83.3 and 92.2, after the way back); fixes 5.8 (the first after the switch; stable 22.2), 12.2, 6.1 s (stable 10.4); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.08), 0 of 46 cut; first failure 38.2 and 24.1 s, 16.0 after the second upgrade (stable 53.3, 74.1); fixes 3.3, 6.8, 3.7 s (stable 14.3, 9.7); told 0.1 to 0.7 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 1 of 12, stable 0 of 8. CI: Linux green at the first try (full suite, Rust, parity, packages, private material); macOS failed as on all recent betas (deferred)
- beta.126, 2026-12-26 05:10Z, `5a291639f7e785958ae8087551c8398545de7d02` (row 769: the first session after the switch asks a stable daemon that still runs to leave, and takes over). Used store: tool hooks 0.04 s idle (stable 0.10), 0.06 while tests run (stable 0.14), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.3 to 0.6 s after the result was readable (stable 0.6 to 1.1); first failure 39.5 s in the used worktree, 27.6 in the other, 14.7 after the second upgrade (stable 88.9 and 98.5, after the way back); fixes 6.0 (the first after the switch; stable 17.4), 12.0, 6.1 s (stable 10.7); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.08), 0 of 46 cut; first failure 51.1 and 24.4 s, 15.8 after the second upgrade (stable 62.2, 85.7); fixes 3.3, 7.0, 3.7 s (stable 14.5, 11.7); told 0.1 to 0.6 s after readable (stable 0.1). "Not confirmed" (row 669): 1 of 12, stable 0 of 8. CI: full suite, arm64 Rust and packages green; one x64 Rust test red (silent session start on a slow runner, equally often with beta.125: 484 and 490 of 630 on one core, 0 of 200 each on four); one parity job cut at its 25 minutes, the missing tests ran separately and passed; macOS failed as on all recent betas (deferred)
- beta.127, 2026-12-26 05:24Z, `4d953221acc080682d4da6b2c2636d1e7b38b869` (rows 760 and 762: a change that is not an edit no longer cancels background runs, and a moving folder holds back only the tests that list it). Used store: tool hooks 0.04 s idle (stable 0.10), 0.07 while tests run (stable 0.12), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.3 to 0.5 s after the result was readable (stable 0.5 to 1.5); first failure 49.7 s in the used worktree, 23.6 in the other, 16.6 after the second upgrade (stable 83.2 and 93.5, after the way back); fixes 6.2 (the first after the switch; stable 15.5), 11.3, 5.9 s (stable 11.2); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.08), 0 of 46 cut; first failure 38.4 and 22.2 s, 16.8 after the second upgrade (stable 53.1, 73.7); fixes 3.3, 6.3, 3.9 s (stable 13.2, 9.1); told 0.1 to 0.3 s after readable (stable 0.1). "Not confirmed" (row 669): 2 of 12, stable 0 of 8. CI: Linux green (full suite, Rust, parity, packages, private material); one parity job at the second try (a race inside the test moved_keys, repaired for beta.129); macOS failed as on all recent betas (deferred)
- beta.129, 2026-12-26 06:46Z, `a39ca1e5dbc3f673c8b6efb6a971dd153c5772fe` (rows 638 and 642: waiting commands cost less processor time and return sooner; row 786: the way back to stable waits for stable's processes; row 714, first half: an index for the lookup at the first session start). Used store: tool hooks 0.04 s idle (stable 0.09), 0.20 while tests run (stable 0.11), 1 of 46 cut (stable 0 of 37); every failure and fix told once, 0.3 to 0.5 s after the result was readable (stable 0.5 to 1.5); first failure 40.0 s in the used worktree, 29.4 in the other, 21.1 after the second upgrade (stable 91.7 and 94.9, after the way back); fixes 6.2 (the first after the switch; stable 15.3), 10.9, 6.1 s (stable 11.1); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.08), 0 of 46 cut; first failure 46.1 and 25.6 s, 18.0 after the second upgrade (stable 61.4, 85.7); fixes 3.5, 6.8, 3.9 s (stable 18.1, 12.2); told 0.1 to 0.6 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 1 of 12, stable 0 of 8. CI: Linux green (full suite, Rust, parity, packages, private material); macOS deferred
- beta.131, 2026-12-26 07:25Z, `bc79130abd1ecb504570c252d77274b62b56f45f` (rows 742 (part a) and 743: a tool call after a branch switch no longer waits for the comparison). Used store: tool hooks 0.04 s idle (stable 0.10), 0.07 while tests run (stable 0.13), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.4 to 0.6 s after the result was readable (stable 0.6 to 1.2); first failure 44.7 s in the used worktree, 32.8 in the other, 22.4 after the second upgrade (stable 107.5 and 120.2, after the way back); fixes 6.5 (the first after the switch; stable 22.6), 12.6, 7.2 s (stable 14.6); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.03 s (stable 0.09), 0 of 46 cut; first failure 39.0 and 26.0 s, 19.1 after the second upgrade (stable 64.3, 81.0); fixes 3.9, 6.8, 4.7 s (stable 16.3, 10.3); told 0.1 to 0.3 s after readable (stable 0.2). "Not confirmed" (row 669): 2 of 12, stable 0 of 8. CI: Linux green (full suite, Rust, parity, packages, private material); macOS deferred
- beta.132, 2026-12-26 08:01Z, `0d44eac075a3ed62cf2d4014c9756fc31ac336a4` (rows 694, 739, 789 and 666 (a, b): old results go after 7 days, `squeal stop` keeps finished results, pytest runs again after a remote machine is back). Used store: tool hooks 0.04 s idle (stable 0.10), 0.06 while tests run (stable 0.13), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.4 to 1.0 s after the result was readable (stable 0.6 to 1.1); first failure 59.2 s in the used worktree, 45.1 in the other, 20.6 after the second upgrade (stable 103.4 and 117.7, after the way back); fixes 6.8 (the first after the switch; stable 19.8), 12.1, 6.3 s (stable 15.0); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.09), 0 of 46 cut; first failure 37.8 and 26.2 s, 18.8 after the second upgrade (stable 64.4, 96.3); fixes 3.5, 7.2, 4.1 s (stable 16.6, 12.8); told 0.1 to 0.6 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 1 of 12, stable 0 of 8. CI: Linux green (full suite, Rust, parity, packages, private material); macOS deferred
- beta.133, 2026-12-26 08:35Z, `c7e4a2a8728ffc3a413f9d6e24ce56289c96ab82` (rows 771, 772 and 879: tests behind a virtual module of a Vitest plugin run again when an import or a declared file changes). Used store: tool hooks 0.05 s idle (stable 0.10), 1.12 while tests run (stable 0.15), 1 of 46 cut (stable 0 of 37); every failure and fix told once, 0.3 to 0.7 s after the result was readable (stable 0.6 to 1.2); first failure 50.2 s in the used worktree, 38.6 in the other, 24.4 after the second upgrade (stable 91.8 and 107.5, after the way back); fixes 6.2 (the first after the switch; stable 16.2), 13.2, 7.5 s (stable 11.3); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.03 s (stable 0.11), 0 of 46 cut; first failure 52.3 and 27.3 s, 19.1 after the second upgrade (stable 62.5, 90.5); fixes 3.9, 7.2, 4.6 s (stable 17.0, 10.9); told 0.1 to 0.7 s after readable (stable 0.1 to 0.3). "Not confirmed" (row 669): 1 of 12, stable 0 of 8. CI: Linux green (full suite, Rust, parity, packages, private material); macOS deferred
- beta.134, 2026-12-26 09:24Z, `f217db6b115ecef3bb89d8f7d5c99a18d5a98642` (row 882: a folder that a test reads with `require` no longer keeps an old pass). Used store: tool hooks 0.04 s idle (stable 0.11), 0.26 while tests run (stable 0.14), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.3 to 0.6 s after the result was readable (stable 0.8 to 1.6); first failure 43.3 s in the used worktree, 43.5 in the other, 22.8 after the second upgrade (stable 113.7 and 111.7, after the way back); fixes 6.2 (the first after the switch; stable 18.0), 12.9, 7.1 s (stable 11.8); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.03 s (stable 0.09), 0 of 46 cut; first failure 47.7 and 32.3 s, 19.9 after the second upgrade (stable 71.0, 104.2); fixes 4.4, 6.6, 4.3 s (stable 16.5, 12.7); told 0.1 to 0.7 s after readable (stable 0.1 to 0.3). "Not confirmed" (row 669): 1 of 12, stable 0 of 8. CI: Linux green (full suite, parity, packages, private material); Rust: one known test fault on x64 (after_crash::refused, refused.rs:71), arm64 green; macOS deferred
- beta.135, 2026-12-26 12:05Z, `afe3a62b767598ccf911e3f4b3ecf97f319e386d` (rows 878, 894, 895, 906 and 920: sessions and subagents in one worktree no longer lose an answer at the end of a turn; the way back no longer waits for the clearing of old results). Used store: tool hooks 0.04 s idle (stable 0.10), 0.10 while tests run (stable 0.13), 1 of 46 cut (stable 0 of 37); every failure and fix told once, 0.4 to 0.6 s after the result was readable (stable 0.6 to 1.2); first failure 44.2 s in the used worktree, 42.2 in the other, 18.2 after the second upgrade (stable 85.4 and 89.0, after the way back); fixes 6.5 (the first after the switch; stable 15.8), 14.5, 5.9 s (stable 10.8); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.09), 0 of 46 cut; first failure 38.4 and 22.8 s, 18.7 after the second upgrade (stable 53.4, 75.3); fixes 3.7, 6.8, 3.9 s (stable 12.4, 9.6); told 0.1 to 0.8 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 1 of 12, stable 0 of 8. CI: Linux green (full suite, packages, private material, Rust so far); parity: one known test fault on Node 22 (native::commit::the_report_after_a_switch, repaired in part 149); macOS deferred
- beta.136, 2026-12-26 12:42Z, `9fc09e27569adae5c513ccd05ca14ce896db960a` (row 761: the first edit after a start gets its own tests first, and a change of the runner settings runs in the background). Used store: tool hooks 0.05 s idle (stable 0.12), 0.44 while tests run (stable 0.14), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.5 to 0.7 s after the result was readable (stable 0.7 to 1.4); first failure 42.4 s in the used worktree, 43.8 in the other, 21.7 after the second upgrade (stable 113.0 and 96.9, after the way back); fixes 6.7 (the first after the switch; stable 19.9), 12.9, 6.6 s (stable 12.8); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.03 s (stable 0.10), 0 of 47 cut; first failure 46.4 and 24.2 s, 19.9 after the second upgrade (stable 59.0, 78.7); fixes 3.7, 7.4, 4.3 s (stable 20.6, 10.0); told 0.2 to 0.3 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 2 of 12, stable 0 of 8. CI: all Linux jobs green, 61 of 61 installer tests; macOS deferred
- beta.137, 2026-12-26 13:49Z, `17897e4c3c7a4cd5877249b567beab2f019621f8` (row 746 of @3118: pytest is never run on the own machine when its tests belong elsewhere). Used store: tool hooks 0.07 s idle (stable 0.14), 0.45 while tests run (stable 0.23), 1 of 46 cut (stable 1 of 37); every failure and fix told once, 0.5 to 1.1 s after the result was readable (stable 0.8 to 2.6), one after 5.5 s with hook 3; first failure 54.6 s in the used worktree, 41.2 in the other, 21.3 after the second upgrade (stable 140.1 and 113.6, after the way back); fixes 7.5 (the first after the switch; stable 27.9), 14.6, 6.7 s (stable 11.6); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.07), 0 of 46 cut; first failure 4.0 and 2.7 s, 3.3 after the second upgrade (stable 36.3, 48.9); fixes 2.4, 2.6, 1.8 s (stable 11.6, 7.0); told 0.0 to 0.4 s after readable (stable 0.1). "Not confirmed" (row 669): 2 of 12, stable 0 of 8. CI: all Linux jobs green but two known test faults in the Rust job; 60 of 61 installer tests (set-up of one test); macOS deferred. The fresh-clone part ran on a boat.dev sandbox for the first time, so its times are not comparable with those of beta.136
- beta.138, 2026-12-26 14:27Z, `7e6902a7142e0debef030960a109bcccef4fdce6` (rows 917, 918 and 904's lost wake: a turn that ends right after an edit gets its answer; a slow stop names the store). Used store: tool hooks 0.04 s idle (stable 0.15), 0.07 while tests run (stable 0.21), 1 of 46 cut (stable 1 of 37); every failure and fix told once, 0.2 to 1.9 s after the result was readable (stable 0.9 to 2.1); first failure 133.4 s in the used worktree, 12.0 in the other, 4.6 after the second upgrade (stable 101.8 and 108.0, after the way back); fixes 30.7 (the first after the switch; stable 18.4), 5.7, 3.3 s (stable 17.6); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.03 s (stable 0.17), 0 of 46 cut; first failure 5.1 and 4.1 s, 6.0 after the second upgrade (stable 90.3, 109.0); fixes 2.7, 3.9, 3.8 s (stable 28.3, 17.1); told 0.1 to 0.5 s after readable (stable 0.3 to 0.5). "Not confirmed" (row 669): 5 of 12, stable 0 of 8. CI: CI red only in `store/transfer-import-sliced` (code shared with stable, 5 s limit on a slow computer); all Linux jobs of Rust and parity green; 60 of 61 installer tests (set-up of one test); macOS deferred. Both parts of the check ran on boat.dev; a `squeal stop` at the end of the fresh part exited 1 after 5 s, nothing left (row 945)
- beta.139, 2026-12-26 14:28Z, `a8005d4356491ec8c3eca8d1a728b321a7a59d63` (row 713: the background process starts again after its temporary files or the login folder went away). Used store: tool hooks 0.05 s idle (stable 0.17), 0.06 while tests run (stable 0.20), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.6 to 1.5 s after the result was readable (stable 0.9 to 1.6), one after 4.6 s with hook 3; first failure 133.0 s in the used worktree, 12.2 in the other, 5.2 after the second upgrade (stable 87.6 and 120.9, after the way back); fixes 35.2 (the first after the switch; stable 20.8), 5.2, 3.7 s (stable 14.2); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.07), 0 of 46 cut; first failure 4.2 and 2.3 s, 2.6 after the second upgrade (stable 33.1, 36.4); fixes 1.9, 2.0, 1.8 s (stable 9.4, 6.2); told 0.0 to 0.3 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 5 of 12, stable 0 of 8. CI: all Linux jobs green; 57 of 61 installer tests (set-up of four tests: the stable they test against did not start); macOS deferred. Both parts of the check on boat.dev, no failed step
- beta.140, 2026-12-26 14:29Z, `7c3abc65d692dde5b47ec946dc7a0e7f5724354c` (the takeover chain (row 764 and those below it): results of an earlier state and of other worktrees count at once). Used store: tool hooks 0.05 s idle (stable 0.16), 0.07 while tests run (stable 0.21), 1 of 47 cut (stable 1 of 37); every failure and fix told once, 0.6 to 1.6 s after the result was readable (stable 0.7 to 2.0), one after 5.5 s with hook 3; first failure 127.5 s in the used worktree, 12.7 in the other, 5.9 after the second upgrade (stable 99.7 and 111.5, after the way back); fixes 26.8 (the first after the switch; stable 18.6), 5.7, 4.2 s (stable 11.5); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.08), 0 of 46 cut; first failure 5.1 and 2.8 s, 3.1 after the second upgrade (stable 31.2, 56.8); fixes 2.3, 2.5, 1.8 s (stable 8.6, 6.4); told 0.0 to 0.3 s after readable (stable 0.1). "Not confirmed" (row 669): 6 of 12, stable 0 of 9. CI: two known test faults (`native_hooks_share_detached_clone`, `native::commit::the_report_after_a_switch_comes_with_the_next_hook`); 61 of 61 installer tests; macOS deferred. Both parts of the check on boat.dev; one failed step: two tests of Cezar's own that fail by chance, 18 of 24 without Squeal too
- beta.141, 2026-12-26 14:54Z, `fdd29b714190817dd8cab9a157a8564b13f41abf` (a first full pass and cancelled runs (rows 763, 776, 777 parts 1 and 2)). Used store: tool hooks 0.04 s idle (stable 0.11), 0.05 while tests run (stable 0.15), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.4 to 0.6 s after the result was readable (stable 0.6 to 1.2); first failure 61.0 s in the used worktree, 33.0 in the other, 18.0 after the second upgrade (stable 104.3 and 114.0, after the way back); fixes 7.3 (the first after the switch; stable 17.7), 11.8, 7.0 s (stable 12.7); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.03 s (stable 0.11), 0 of 46 cut; first failure 46.5 and 25.1 s, 20.3 after the second upgrade (stable 73.5, 85.7); fixes 3.7, 7.4, 4.7 s (stable 16.7, 11.4); told 0.2 to 0.7 s after readable (stable 0.1 to 0.3). "Not confirmed" (row 669): 1 of 12, stable 0 of 8. CI: two installer tests could not start their stable (known set-up fault, 59 of 61); macOS deferred. Both parts of the check on this host with the remote machine, clean; two starts after the second upgrade told at the first tool call, 3.6 s
- beta.142, 2026-12-26 14:55Z, `e63af9922cb50dfa9cf9249651a2b6527b31148a` (pytest and container results are taken over from other worktrees (rows 736, 741)). Used store: tool hooks 0.04 s idle (stable 0.16), 0.06 while tests run (stable 0.21), 0 of 46 cut (stable 1 of 37); every failure and fix told once, 0.6 to 1.6 s after the result was readable (stable 0.7 to 1.9); first failure 119.4 s in the used worktree, 9.8 in the other, 4.8 after the second upgrade (stable 86.0 and 99.2, after the way back); fixes 27.1 (the first after the switch; stable 18.1), 5.3, 3.9 s (stable 11.5); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.04 s (stable 0.21), 0 of 46 cut; first failure 5.5 and 4.4 s, 9.6 after the second upgrade (stable 122.3, 79.4); fixes 2.7, 4.8, 6.3 s (stable 31.5, 12.3); told 0.1 to 0.5 s after readable (stable 0.2 to 0.5). "Not confirmed" (row 669): 5 of 12, stable 0 of 8. CI: two installer tests could not start their stable (known set-up fault, 59 of 61); macOS deferred. Both parts of the check on boat.dev; one `squeal stop` at the very end exited 1 with nothing left (row 945)
- beta.144, 2026-12-26 14:56Z, `4fd397e9d12b7f052574777d9928de215bf88f98` (import lists read once more in the background, a hung test no longer slows the others (rows 696, 777 parts 3 and 4)). Used store: tool hooks 0.04 s idle (stable 0.15), 0.06 while tests run (stable 0.18), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.1 to 1.7 s after the result was readable (stable 0.7 to 1.8), one after 4.7 s with hook 3; first failure 119.5 s in the used worktree, 12.3 in the other, 4.6 after the second upgrade (stable 83.9 and 92.3, after the way back); fixes 23.6 (the first after the switch; stable 16.5), 4.9, 3.7 s (stable 14.0); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.09), 0 of 46 cut; first failure 4.3 and 3.1 s, 3.9 after the second upgrade (stable 40.0, 54.0); fixes 2.9, 2.7, 2.3 s (stable 9.8, 7.9); told 0.0 to 0.3 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 6 of 13, stable 0 of 9. CI: one known fault of a test (`pruned::an_earlier_set_without_its_record_or_run_runs_again`, row 940); 61 of 61 installer tests; macOS deferred. Both parts of the check on boat.dev; one failed step: a test of Cezar's own that fails by chance, 18 of 24 without Squeal too
- beta.145, 2026-12-26 15:05Z, `559c03e79cce16f8258f54b2e5cb6a6b67d983a3` (what a session start and a tool call read of the store is read in parts at the same time (rows 714, 871 E)). Used store: tool hooks 0.05 s idle (stable 0.13), 0.05 while tests run (stable 0.23), 2 of 46 cut (stable 1 of 37); every failure and fix told once, 0.6 to 1.7 s after the result was readable (stable 0.7 to 2.0); first failure 117.2 s in the used worktree, 14.0 in the other, 4.1 after the second upgrade (stable 106.7 and 91.9, after the way back); fixes 29.5 (the first after the switch; stable 25.6), 5.9, 3.5 s (stable 9.5); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.10), 0 of 46 cut; first failure 4.7 and 3.3 s, 3.5 after the second upgrade (stable 41.8, 53.6); fixes 2.3, 2.9, 2.5 s (stable 11.5, 7.9); told 0.0 to 0.4 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 5 of 12, stable 0 of 8. CI: one known test fault (`history::unproved::a_newer_stable_pass_over_a_failure_proof`); 61 of 61 installer tests; macOS deferred. Both parts of the check on boat.dev; the first used-store check failed because the check did not accept a pass taken over from the other worktree, repaired in `8402ca7e5c` and repeated, clean
- beta.147, 2026-12-26 15:50Z, `08542d660d06e0cb4e00533646f7fc9dab83033b` (the switch beside tests in containers, `squeal stop` beside remote runs (rows 664, 876)). Used store: tool hooks 0.04 s idle (stable 0.15), 0.06 while tests run (stable 0.19), 0 of 47 cut (stable 0 of 37); every failure and fix told once, 0.2 to 1.0 s after the result was readable (stable 0.7 to 1.6), one after 5.1 s with hook 3; first failure 118.8 s in the used worktree, 5.7 in the other, 4.5 after the second upgrade (stable 83.5 and 94.1, after the way back); fixes 20.1 (the first after the switch; stable 16.7), 5.3, 3.7 s (stable 11.2); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.08), 0 of 46 cut; first failure 5.7 and 2.5 s, 3.5 after the second upgrade (stable 35.5, 53.7); fixes 2.7, 2.5, 1.8 s (stable 10.4, 7.4); told 0.0 to 0.3 s after readable (stable 0.1). "Not confirmed" (row 669): 5 of 12, stable 0 of 8. CI: known test faults (`history::arrival::lost_live_vote`, `after_crash::refused::*`) and one engine test over its own time limit (`cancel::deadline::local_receipt_deadline_respects_shorter_close`); 67 of 67 installer tests; macOS deferred. Both parts of the check on boat.dev clean, and both on this host
- beta.148, 2026-12-26 15:50Z, `a9ab3436e63725d00d0108a1874673ee02e0a3ae` (computed names through an alias, edited tsconfig aliases, files of Vite's public folder (rows 621 part 1, 614, 883)). Used store: tool hooks 0.04 s idle (stable 0.14), 0.06 while tests run (stable 0.18), 1 of 46 cut (stable 0 of 37); every failure and fix told once, 0.6 to 1.5 s after the result was readable (stable 0.7 to 1.6); first failure 139.4 s in the used worktree, 8.9 in the other, 5.0 after the second upgrade (stable 83.1 and 98.2, after the way back); fixes 22.4 (the first after the switch; stable 19.4), 4.9, 3.8 s (stable 12.1); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.10), 0 of 46 cut; first failure 3.4 and 2.4 s, 4.7 after the second upgrade (stable 75.8, 50.6); fixes 1.8, 2.4, 2.9 s (stable 17.8, 10.3); told 0.0 to 0.3 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 7 of 14, stable 0 of 9. CI: `daemon::peer_start::a_real_start_beside_a_publishing_peer_prints_one_message` (a start silent on a slow runner) and `native::commit::the_report_after_a_switch_comes_with_the_next_hook`; 67 of 67 installer tests; macOS deferred. Both parts of the check on boat.dev; the first used-store check counted a pass taken over from the other worktree as missing (repaired check, repeated); in the repeat one failed step, a test of Cezar's own that also fails 1 of 8 without Squeal
- beta.149, 2026-12-26 15:50Z, `e64dab7a2aa3d8420a0f98a950156660817ffa43` (a Vitest config with its own root (row 898)). Used store: tool hooks 0.03 s idle (stable 0.09), 0.05 while tests run (stable 0.20), 1 of 47 cut (stable 1 of 37); every failure and fix told once, 0.1 to 0.7 s after the result was readable (stable 0.6 to 1.9), one after 5.2 s with hook 3, one after 5.3 s with hook 3; first failure 95.9 s in the used worktree, 10.9 in the other, 5.2 after the second upgrade (stable 72.9 and 85.8, after the way back); fixes 18.8 (the first after the switch; stable 18.2), 3.1, 4.5 s (stable 9.9); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.08), 0 of 46 cut; first failure 2.6 and 1.9 s, 3.3 after the second upgrade (stable 43.9, 38.7); fixes 1.2, 2.0, 1.8 s (stable 11.6, 10.1); told 0.0 to 0.2 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 5 of 12, stable 0 of 8. CI: 60 of 67 installer tests, the others could not start their stable; 71 of 71 on the parts above; macOS deferred. Both parts of the check on boat.dev, clean
- beta.152, 2026-12-26 15:51Z, `c954cf8e3d5aa6ff8e14138624231e404ce5e778` (questions about the status in a loop, a start with wrong settings, the first start of a new clone (rows 887, 905, 703)). Used store: tool hooks 0.03 s idle (stable 0.10), 0.07 while tests run (stable 0.24), 1 of 47 cut (stable 0 of 37); every failure and fix told once, 0.1 to 0.7 s after the result was readable (stable 0.5 to 0.9), one after 5.9 s with hook 3; first failure 135.3 s in the used worktree, 9.4 in the other, 3.8 after the second upgrade (stable 56.7 and 79.1, after the way back); fixes 32.1 (the first after the switch; stable 13.2), 3.3, 2.4 s (stable 7.2); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.09), 0 of 46 cut; first failure 3.7 and 2.6 s, 2.9 after the second upgrade (stable 36.1, 53.1); fixes 1.8, 3.1, 2.2 s (stable 8.8, 10.9); told 0.0 to 0.4 s after readable (stable 0.1). "Not confirmed" (row 669): 4 of 12, stable 0 of 8. CI: one full-suite test over its 5 s limit (shared store code) and `history::waiting::private_lost_output`; 71 of 71 installer tests; macOS deferred. Both parts of the check on boat.dev, clean
- beta.156, 2026-12-26 16:07Z, `7cc5cb3f98323b3a0f7fd74cec35138de73c6c82` (test groups for a pause or the end of a turn, a hanging background process (rows 903, 902)). Used store: tool hooks 0.04 s idle (stable 0.14), 0.06 while tests run (stable 0.19), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.6 to 1.2 s after the result was readable (stable 0.7 to 1.8), one after 5.6 s with hook 3; first failure 137.5 s in the used worktree, 12.9 in the other, 5.2 after the second upgrade (stable 91.5 and 96.6, after the way back); fixes 24.0 (the first after the switch; stable 19.2), 4.7, 25.6 s (stable 11.5); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.08), 0 of 46 cut; first failure 5.4 and 2.4 s, 3.5 after the second upgrade (stable 41.3, 38.3); fixes 2.5, 2.0, 2.3 s (stable 12.7, 5.6); told 0.0 to 0.3 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 5 of 12, stable 0 of 8. CI: 70 of 71 installer tests: `update::stopped::an_ordinary_stop_holds_until_a_hook_sees_an_edit` once, not in 10 repeats and not in 12 runs of later parts; the repeats had two known set-up or repaired faults (927, 687); `registration::other_runners::asked::questions_that_keep_coming…` (test only, repaired in part 193) and one service leg over its 20 minutes with all tests passed; macOS deferred. Both parts of the check on boat.dev, clean
- beta.160, 2026-12-26 16:07Z, `7f43e3de224a1af82cf5927213f65809a6310487` (cheaper tool calls, remote pytest groundwork, a rollback beside an ending process, a quicker pytest start (rows 871 A and B, 744 part one, 687, 745)). Used store: tool hooks 0.03 s idle (stable 0.11), 0.05 while tests run (stable 0.14), 0 of 46 cut (stable 1 of 37); every failure and fix told once, 0.3 to 1.7 s after the result was readable (stable 0.6 to 1.9), one after 4.8 s with hook 3; first failure 117.2 s in the used worktree, 9.1 in the other, 3.1 after the second upgrade (stable 65.1 and 86.6, after the way back); fixes 24.3 (the first after the switch; stable 13.0), 6.0, 2.4 s (stable 13.8); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.10), 0 of 46 cut; first failure 3.9 and 2.9 s, 3.5 after the second upgrade (stable 43.3, 50.5); fixes 1.8, 2.0, 2.3 s (stable 11.3, 8.1); told 0.1 to 0.3 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 5 of 13, stable 0 of 9. CI: `registration::other_runners::asked::questions_that_keep_coming…` (test only, repaired in part 193), `run::rests::a_file_of_a_commit_group_gets_one_run_at_each_new_commit` (its fixture empties package.json for a moment); 71 of 71 installer tests; macOS deferred. Both parts of the check on boat.dev; Only a failed step of Cezar's own flaky test `card-decision.test.tsx`
- beta.161, 2026-12-26 16:07Z, `84a1ad4882c3191c5bc8ee1980e5e826aa1a5e2c` (node_modules as a link to an outside install (row 919)). Used store: tool hooks 0.02 s idle (stable 0.10), 0.05 while tests run (stable 0.16), 1 of 46 cut (stable 1 of 37); every failure and fix told once, 0.3 to 1.5 s after the result was readable (stable 0.6 to 2.1), one after 4.6 s with hook 3; first failure 166.5 s in the used worktree, 10.2 in the other, 3.1 after the second upgrade (stable 76.3 and 78.0, after the way back); fixes 26.4 (the first after the switch; stable 10.9), 3.8, 2.4 s (stable 11.5); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.04 s (stable 0.15), 0 of 46 cut; first failure 6.2 and 4.6 s, 5.4 after the second upgrade (stable 67.2, 96.0); fixes 2.9, 4.4, 3.7 s (stable 17.8, 18.2); told 0.1 to 0.7 s after readable (stable 0.2 to 0.3). "Not confirmed" (row 669): 3 of 12, stable 0 of 8. CI: `registration::other_runners::asked::questions_that_keep_coming…` (test only, repaired in part 193); 71 of 71 installer tests; macOS deferred. Both parts of the check on boat.dev, clean
- beta.162, 2026-12-26 16:08Z, `e32308c961f94c6d8bb2c0b9d59eb9faef1109f9` (run --all with a test file without tests (row 915)). Used store: tool hooks 0.05 s idle (stable 0.15), 0.07 while tests run (stable 0.18), 1 of 46 cut (stable 1 of 37); every failure and fix told once, 0.2 to 1.5 s after the result was readable (stable 0.8 to 2.5), one after 6.4 s with hook 3; first failure 137.3 s in the used worktree, 21.2 in the other, 5.6 after the second upgrade (stable 90.1 and 107.9, after the way back); fixes 26.4 (the first after the switch; stable 18.7), 5.4, 29.0 s (stable 13.8); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.11), 0 of 46 cut; first failure 3.7 and 3.0 s, 3.1 after the second upgrade (stable 34.8, 78.6); fixes 1.6, 3.3, 1.6 s (stable 10.9, 12.4); told 0.0 to 0.5 s after readable (stable 0.1 to 0.4). "Not confirmed" (row 669): 6 of 13, stable 0 of 9. CI: `registration::other_runners::asked::questions_that_keep_coming…` (test only, repaired in part 193) and one service leg over its 20 minutes with all tests passed; 71 of 71 installer tests; macOS deferred. Both parts of the check on boat.dev; Only a failed step of Cezar's own flaky test `card-decision.test.tsx`
- beta.163, 2026-12-26 16:08Z, `cd4079de6090f61462ece98587ba9acca40fce87` (denyWhenCurrent and Vitest filters (row 899)). Used store: tool hooks 0.02 s idle (stable 0.16), 0.04 while tests run (stable 0.23), 0 of 46 cut (stable 1 of 37); every failure and fix told once, 0.5 to 1.4 s after the result was readable (stable 1.1 to 2.7); first failure 157.8 s in the used worktree, 15.3 in the other, 4.5 after the second upgrade (stable 136.6 and 116.0, after the way back); fixes 16.2 (the first after the switch; stable 21.7), 2.8, 2.9 s (stable 20.6); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.07), 0 of 46 cut; first failure 3.8 and 2.4 s, 2.7 after the second upgrade (stable 35.4, 44.3); fixes 1.8, 2.0, 1.8 s (stable 8.6, 10.2); told 0.0 to 0.3 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 1 of 12, stable 0 of 8. CI: `registration::other_runners::asked::questions_that_keep_coming…` (test only, repaired in part 193); 71 of 71 installer tests; macOS deferred. Both parts of the check on boat.dev; one test that looks for `.git` without a saved result (row 955, known since beta.147)
- beta.165, 2026-12-26 16:09Z, `54ee40bef0ab19bf9e9023eecf893d56a94f0dc2` (the message of `squeal setup` with Jest and no install, Stop hooks that end at once (rows 727, 913; tests for 780 and 927)). Used store: tool hooks 0.03 s idle (stable 0.12), 0.04 while tests run (stable 0.21), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.1 to 1.0 s after the result was readable (stable 0.5 to 1.5), one after 5.3 s with hook 3; first failure 110.7 s in the used worktree, 16.2 in the other, 4.9 after the second upgrade (stable 70.0 and 104.6, after the way back); fixes 15.4 (the first after the switch; stable 36.0), 2.3, 2.7 s (stable 7.4); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.07), 0 of 46 cut; first failure 4.3 and 3.4 s, 2.0 after the second upgrade (stable 118.5, 73.3); fixes 1.8, 1.7, 1.6 s (stable 8.2, 50.7); told 0.1 to 0.2 s after readable (stable 0.2 to 0.6). "Not confirmed" (row 669): 2 of 13, stable 0 of 9. CI: `registration::other_runners::asked::questions_that_keep_coming…` in both legs (test only, repaired in part 193); 71 of 71 installer tests; macOS deferred. Both parts of the check on boat.dev; Cezar's own flaky test and one test that looks for `.git` without a saved result (row 955)
- beta.167, 2026-12-26 16:26Z, `1f115a8dac5dcbcf4782c1e263401a11164ad6e0` (no file watcher left (row 916)). Used store: tool hooks 0.02 s idle (stable 0.10), 0.04 while tests run (stable 0.18), 1 of 47 cut (stable 0 of 37); every failure and fix told once, 0.4 to 0.5 s after the result was readable (stable 0.5 to 1.3), one after 5.1 s with hook 3; first failure 77.3 s in the used worktree, 9.9 in the other, 3.3 after the second upgrade (stable 66.7 and 130.8, after the way back); fixes 16.0 (the first after the switch; stable 38.4), 2.5, 2.9 s (stable 7.4); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.03 s (stable 0.12), 0 of 46 cut; first failure 6.0 and 6.3 s, 4.3 after the second upgrade (stable 67.4, 107.6); fixes 2.9, 3.7, 2.3 s (stable 14.7, 12.8); told 0.1 to 0.4 s after readable (stable 0.2 to 0.3). "Not confirmed" (row 669): 3 of 13, stable 0 of 9. CI: `cli/status-notes-failures` (reads the load twice) and `native::commit::the_report_after_a_switch_comes_with_a_later_hook`; 71 of 71 installer tests; macOS deferred. Both parts of the check on boat.dev; only a failed step of Cezar's own flaky test `card-decision.test.tsx`
- beta.168, 2026-12-26 16:26Z, `dda4f55906ba70f015858ed247136551be6ec8a9` (an edit that many tests import (row 907)). Used store: tool hooks 0.02 s idle (stable 0.09), 0.04 while tests run (stable 0.13), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.3 to 1.4 s after the result was readable (stable 0.4 to 1.2); first failure 87.4 s in the used worktree, 11.9 in the other, 2.8 after the second upgrade (stable 54.4 and 78.0, after the way back); fixes 20.8 (the first after the switch; stable 8.6), 4.2, 19.3 s (stable 9.8); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.07), 0 of 46 cut; first failure 3.5 and 2.3 s, 2.7 after the second upgrade (stable 32.1, 42.6); fixes 1.6, 2.2, 1.8 s (stable 8.4, 6.7); told 0.1 to 0.3 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 2 of 12, stable 0 of 8. CI: `install-sh-containers` on Node 24 (stable's store process, 927) and one service leg over its 20 minutes with all tests passed; 71 of 71 installer tests; macOS deferred. Both parts of the check on boat.dev, clean
- beta.169, 2026-12-26 16:39Z, `655fd36867fb900c308ec7eb800d2051d64faf43` (no old passes after a restart when a runner cannot list (row 747)). Used store: tool hooks 0.03 s idle (stable 0.14), 0.05 while tests run (stable 0.22), 0 of 46 cut (stable 1 of 37); every failure and fix told once, 0.1 to 1.0 s after the result was readable (stable 0.7 to 2.9), one after 6.0 s with hook 3; first failure 135.3 s in the used worktree, 6.6 in the other, 3.6 after the second upgrade (stable 98.5 and 112.8, after the way back); fixes 28.2 (the first after the switch; stable 15.4), 3.8, 2.9 s (stable 17.2); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.10), 0 of 46 cut; first failure 3.0 and 3.1 s, 3.5 after the second upgrade (stable 39.6, 62.2); fixes 1.4, 3.3, 2.3 s (stable 11.1, 13.5); told 0.0 to 0.4 s after readable (stable 0.1 to 0.3). "Not confirmed" (row 669): 4 of 12, stable 0 of 8. CI: `registration::other_runners::asked::questions_that_keep_coming…` (test only, repaired in part 193) and `history::arrival::lost_live_vote`; 70 of 71 installer tests, `update::stopped::held_stop_new_sessions…` once, not in 22 repeats (row 983); macOS deferred. Both parts of the check on boat.dev, clean
- beta.170, 2026-12-26 16:40Z, `e7fde6f87cf2e49db974018b553ce016c512a571` (open sessions after a switch back from stable (row 933)). Used store: tool hooks 0.03 s idle (stable 0.11), 0.04 while tests run (stable 0.17), 1 of 47 cut (stable 1 of 37); every failure and fix told once, 0.1 to 1.1 s after the result was readable (stable 0.8 to 3.0), one after 5.5 s with hook 3; first failure 105.6 s in the used worktree, 11.5 in the other, 2.6 after the second upgrade (stable 105.5 and 70.8, after the way back); fixes 18.1 (the first after the switch; stable 11.7), 4.0, 2.1 s (stable 15.2); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.09), 0 of 46 cut; first failure 3.7 and 2.5 s, 3.1 after the second upgrade (stable 38.3, 50.9); fixes 1.5, 2.5, 1.8 s (stable 10.5, 10.2); told 0.0 to 0.3 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 3 of 13, stable 0 of 9. CI: `registration::other_runners::asked::questions_that_keep_coming…` (test only, repaired in part 193) and `update::launchers::…` (`update --check` met an ended process); 71 of 71 installer tests; macOS deferred. Both parts of the check on boat.dev; only a failed step of Cezar's own flaky test `card-decision.test.tsx`
- beta.171, 2026-12-26 16:40Z, `6d522da13ab5d0c7271efcbc916a2d8717802c54` (pytest runs that die, containers without a test (rows 731, 732, 915 in a container)). Used store: tool hooks 0.02 s idle (stable 0.09), 0.04 while tests run (stable 0.15), 0 of 46 cut (stable 1 of 37); every failure and fix told once, 0.1 to 1.4 s after the result was readable (stable 0.5 to 2.1); first failure 116.4 s in the used worktree, 5.6 in the other, 2.7 after the second upgrade (stable 63.0 and 61.5, after the way back); fixes 17.9 (the first after the switch; stable 9.2), 2.1, 2.1 s (stable 7.4); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.06), 0 of 46 cut; first failure 3.3 and 2.4 s, 2.7 after the second upgrade (stable 28.4, 31.9); fixes 1.6, 2.3, 1.9 s (stable 8.0, 7.4); told 0.0 to 0.3 s after readable (stable 0.1). "Not confirmed" (row 669): 2 of 12, stable 0 of 8. CI: `registration::other_runners::asked::questions_that_keep_coming…` (test only, repaired in part 193), `status_wait::pace::…`, `opencode-wake.test.ts` and `compare.test.ts` on slow runners, all green on beta.172; 71 of 71 installer tests; macOS deferred. Both parts of the check on boat.dev, clean
- beta.172, 2026-12-26 16:48Z, `0d61055ca249d00cc6c32a00ffb6d0ad5f57269a` (updates and rollbacks while sessions work (row 924)). Used store: tool hooks 0.04 s idle (stable 0.16), 0.06 while tests run (stable 0.20), 0 of 46 cut (stable 1 of 37); every failure and fix told once, 0.2 to 1.6 s after the result was readable (stable 0.9 to 1.9); first failure 147.2 s in the used worktree, 17.3 in the other, 5.3 after the second upgrade (stable 87.9 and 132.2, after the way back); fixes 26.6 (the first after the switch; stable 53.3), 5.1, 4.1 s (stable 16.0); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.03 s (stable 0.09), 0 of 46 cut; first failure 3.7 and 3.3 s, 3.3 after the second upgrade (stable 42.8, 53.8); fixes 2.1, 2.5, 2.3 s (stable 10.5, 10.6); told 0.0 to 0.3 s after readable (stable 0.1 to 0.3). "Not confirmed" (row 669): 5 of 12, stable 0 of 8. CI: `registration::other_runners::asked::questions_that_keep_coming…` (test only, repaired in part 193) and `daemon::after_crash::refused::a_runtime_folder_that_cannot_be_written_is_told`; 73 of 73 installer tests; macOS deferred. Both parts of the check on boat.dev and, with the remote machine, on this computer: 97 of 97 steps each here, clean
- beta.173, 2026-12-26 17:01Z, `872d628fd8405d03fd6214bd72b059d239998c1f` (a new failure runs once more by itself (row 904)). Used store: tool hooks 0.02 s idle (stable 0.09), 0.04 while tests run (stable 0.14), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.1 to 0.9 s after the result was readable (stable 0.5 to 0.9); first failure 68.5 s in the used worktree, 5.0 in the other, 2.5 after the second upgrade (stable 43.5 and 49.2, after the way back); fixes 16.7 (the first after the switch; stable 7.3), 1.9, 1.8 s (stable 7.1); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.07), 0 of 46 cut; first failure 3.9 and 2.8 s, 3.1 after the second upgrade (stable 32.7, 54.4); fixes 1.8, 2.5, 2.1 s (stable 8.4, 6.9); told 0.1 to 0.3 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 2 of 12, stable 0 of 8. CI: `waiter::rejected_stderr_never_rearms_a_same_turn_loser` (test only, repaired in part 177), `a_waiter_whose_refusal_gets_no_reply…`; 73 of 73 installer tests; macOS deferred. Both parts of the check on boat.dev: the used store only without a result for the test that looks for `.git` (row 955); fresh clean. Known limit: row 958
- beta.174, 2026-12-26 17:02Z, `2a1341b9283983642c14714e40623101d8633d0c` (pytest with a linked `.venv` (row 925)). Used store: tool hooks 0.04 s idle (stable 0.16), 0.06 while tests run (stable 0.23), 0 of 46 cut (stable 1 of 37); every failure and fix told once, 0.4 to 1.3 s after the result was readable (stable 0.8 to 2.4); first failure 188.3 s in the used worktree, 18.7 in the other, 4.8 after the second upgrade (stable 108.4 and 103.3, after the way back); fixes 31.6 (the first after the switch; stable 20.2), 6.0, 3.4 s (stable 11.8); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.04 s (stable 0.17), 0 of 46 cut; first failure 6.0 and 7.3 s, 6.4 after the second upgrade (stable 77.5, 95.0); fixes 3.1, 5.0, 4.1 s (stable 20.4, 12.7); told 0.2 to 0.7 s after readable (stable 0.2 to 0.3). "Not confirmed" (row 669): 4 of 12, stable 0 of 9. CI: `waiter::rejected_stderr_never_rearms_a_same_turn_loser` (test only, repaired in part 177), `registration::other_runners::asked::questions_that_keep_coming…` (test only, repaired in part 193), `status_wait::pace::a_rekey_between_cuts…` on ARM (row 984), `the_report_after_a_switch…_with_a_later_hook`, `compare.test.ts` 300 s (green on 175); 73 of 73 installer tests; macOS deferred. Both parts of the check on boat.dev: the used store only Cezar's flaky test, its second run not seen (row 985); fresh with the known `squeal stop` failure (row 945), nothing left
- beta.175, 2026-12-26 17:02Z, `58db8e95af5805f8fe95edf69b67fe3beea104d4` (sessions that stay open over a switch to stable and back (row 936)). Used store: tool hooks 0.04 s idle (stable 0.15), 0.09 while tests run (stable 0.20), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.2 to 1.1 s after the result was readable (stable 0.7 to 1.4), one after 5.4 s with hook 3; first failure 165.7 s in the used worktree, 14.7 in the other, 4.7 after the second upgrade (stable 86.9 and 106.6, after the way back); fixes 28.1 (the first after the switch; stable 21.3), 5.3, 3.4 s (stable 12.5); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.03 s (stable 0.10), 0 of 46 cut; first failure 7.2 and 3.8 s, 3.9 after the second upgrade (stable 38.5, 52.4); fixes 3.3, 2.5, 2.5 s (stable 15.3, 7.6); told 0.0 to 0.3 s after readable (stable 0.1 to 0.3). "Not confirmed" (row 669): 6 of 13, stable 0 of 9. CI: `waiter::rejected_stderr_never_rearms_a_same_turn_loser` (test only, repaired in part 177), `registration::other_runners::asked::questions_that_keep_coming…` (test only, repaired in part 193), `status_wait::pace::a_rekey_between_cuts…` on ARM (row 984), `a_waiter_whose_refusal_gets_no_reply…`; 73 of 73 installer tests; macOS deferred. Both parts of the check on boat.dev: the used store only Cezar's flaky test, its second run not seen (row 985); fresh clean
- beta.177, 2026-12-26 17:16Z, `4c3573dcac12103f3b17b1673729d870609d76d0` (read-only subagents stay quiet (row 900), and a test repair of 904). Used store: tool hooks 0.05 s idle (stable 0.16), 0.08 while tests run (stable 0.23), 0 of 47 cut (stable 1 of 37); every failure and fix told once, 0.1 to 1.4 s after the result was readable (stable 1.1 to 1.9), one after 5.0 s with hook 3; first failure 200.9 s in the used worktree, 20.5 in the other, 5.9 after the second upgrade (stable 109.8 and 131.4, after the way back); fixes 41.3 (the first after the switch; stable 25.9), 6.0, 165.5 s (stable 15.4); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.08), 0 of 46 cut; first failure 3.5 and 3.3 s, 3.5 after the second upgrade (stable 33.4, 59.5); fixes 2.1, 2.5, 2.1 s (stable 9.0, 8.0); told 0.0 to 0.4 s after readable (stable 0.1). "Not confirmed" (row 669): 6 of 12, stable 0 of 9. CI: clean on Linux (one job repeated after a GitHub 503); 73 of 73 installer tests; macOS deferred. Both parts of the check on boat.dev: the used store only Cezar's flaky test (it failed in 8 of 8 runs without Squeal there); fresh clean
- beta.179, 2026-12-26 17:16Z, `8450e0d68868bca4cd949ce3139ca46cd3b2e7bb` (settings that do not load are told (row 908), and a test repair (row 940)). Used store: tool hooks 0.02 s idle (stable 0.08), 0.04 while tests run (stable 0.15), 1 of 47 cut (stable 1 of 37); every failure and fix told once, 0.2 to 1.3 s after the result was readable (stable 0.4 to 2.5), one after 5.1 s with hook 3; first failure 68.5 s in the used worktree, 21.5 in the other, 2.7 after the second upgrade (stable 66.1 and 57.2, after the way back); fixes 22.6 (the first after the switch; stable 7.2), 2.9, 14.4 s (stable 8.7); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.07), 0 of 46 cut; first failure 4.3 and 2.4 s, 9.1 after the second upgrade (stable 40.0, 37.0); fixes 1.6, 2.9, 4.7 s (stable 22.5, 7.7); told 0.1 to 0.4 s after readable (stable 0.1 to 0.3). "Not confirmed" (row 669): 3 of 12, stable 0 of 8. CI: `readers::a_file_tool_brings_what_the_subagent_missed_once`, one service leg over 20 minutes with no failure; 73 of 73 installer tests; macOS deferred. Both parts of the check on boat.dev: the used store only without a result for the test that looks for `.git` (row 955); fresh with the known `squeal stop` failure (row 945), nothing left
- beta.182, 2026-12-26 17:16Z, `9859cf739d28ad88455c8e070cc801c5f0c344b9` (fewer Docker calls after an edit in a container (row 888, first part), CI in shorter legs (row 750), a test repair (row 736)). Used store: tool hooks 0.02 s idle (stable 0.11), 0.04 while tests run (stable 0.15), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.3 to 1.2 s after the result was readable (stable 0.7 to 1.3), one after 4.8 s with hook 3; first failure 102.9 s in the used worktree, 8.5 in the other, 3.3 after the second upgrade (stable 67.5 and 67.3, after the way back); fixes 11.9 (the first after the switch; stable 10.6), 3.1, 2.4 s (stable 10.2); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.10), 0 of 46 cut; first failure 3.5 and 2.5 s, 3.9 after the second upgrade (stable 45.5, 44.6); fixes 1.8, 2.7, 2.3 s (stable 13.0, 7.5); told 0.1 to 0.3 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 1 of 13, stable 0 of 9. CI: `a_waiter_whose_refusal_gets_no_reply…`; 73 of 73 installer tests; macOS deferred. Both parts of the check on boat.dev: the used store only Cezar's flaky test (2 of 8 without Squeal), its second run not seen (row 985); fresh clean
- beta.189, 2026-12-26 17:20Z, `3eb096d2c01e3768d61dfcd4711e7c3818b9d900` (one end-of-turn answer to two sessions or two hooks at the same moment (row 934)). Used store: tool hooks 0.02 s idle (stable 0.08), 0.03 while tests run (stable 0.14), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.3 to 0.8 s after the result was readable (stable 0.3 to 0.9); first failure 98.5 s in the used worktree, 12.6 in the other, 3.0 after the second upgrade (stable 43.1 and 51.6, after the way back); fixes 11.0 (the first after the switch; stable 9.9), 2.1, 2.4 s (stable 5.9); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.10), 0 of 46 cut; first failure 4.9 and 3.1 s, 5.4 after the second upgrade (stable 45.7, 39.4); fixes 2.1, 2.2, 4.4 s (stable 10.5, 10.1); told 0.1 to 0.3 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 1 of 12, stable 0 of 8. CI: `a_waiter_whose_refusal_gets_no_reply…` and `sessions_that_start_behind_a_held_route_lock…`, both known to fail by chance; Node 22, parity and packages green; 73 of 73 installer tests; macOS deferred. Both parts of the check on boat.dev: no failed step, clean
- beta.190, 2026-12-26 17:20Z, `9786b05701e71119f7ab9ccd69c24827e32793d4` (an unedited turn no longer wakes a remote pytest machine (row 759)). Used store: tool hooks 0.02 s idle (stable 0.09), 0.04 while tests run (stable 0.16), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.2 to 1.1 s after the result was readable (stable 0.5 to 1.3); first failure 83.0 s in the used worktree, 9.0 in the other, 2.3 after the second upgrade (stable 52.4 and 63.9, after the way back); fixes 14.8 (the first after the switch; stable 8.4), 1.9, 2.0 s (stable 7.4); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.03 s (stable 0.14), 0 of 46 cut; first failure 5.9 and 2.7 s, 5.6 after the second upgrade (stable 44.3, 45.6); fixes 3.1, 2.7, 4.2 s (stable 17.8, 7.9); told 0.1 to 0.3 s after readable (stable 0.1 to 0.3). "Not confirmed" (row 669): 2 of 12, stable 0 of 8. CI: `sessions_that_start_behind_a_held_route_lock…` (known), `questions_that_keep_coming…` (test only, repaired in 193), `and_so_does_one_in_codex` (test only: it expects an empty log, the slow disk gave "slow stop: closing store.sqlite 327 ms"); Node 22 and packages green; 73 of 73 installer tests; macOS deferred. Both parts of the check on boat.dev: no failed step but the last `squeal stop` of the fresh clone (row 945), nothing left
- beta.193, 2026-12-26 17:44Z, `6f64e3418759b6db22dcf6d7b7814491002c732b` (`squeal stop` waits for Vitest's own clean-up and proves that nothing is left (row 945), a test repair). Used store: tool hooks 0.04 s idle (stable 0.11), 0.09 while tests run (stable 0.16), 1 of 48 cut (stable 0 of 37); every failure and fix told once, 0.2 to 0.9 s after the result was readable (stable 0.6 to 1.2), one after 9.1 s with hook 4, one after 5.5 s with hook 3; first failure 132.9 s in the used worktree, 11.3 in the other, 3.7 after the second upgrade (stable 70.0 and 68.8, after the way back); fixes 21.7 (the first after the switch; stable 10.4), 4.2, 2.8 s (stable 10.0); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.08), 0 of 46 cut; first failure 4.3 and 2.4 s, 3.7 after the second upgrade (stable 36.4, 38.6); fixes 2.1, 2.3, 2.1 s (stable 8.2, 6.0); told 0.1 to 0.3 s after readable (stable 0.1). "Not confirmed" (row 669): 3 of 12, stable 0 of 8. CI: `a_rekey_between_cuts…` (row 984), `a_file_tool_brings…` (row 958: 182 6 %, 190 8 %, 193 11 % of rounds on Node 26, not shown to differ); Node 22 and packages green; 73 of 73 installer tests; macOS deferred. Both parts of the check on boat.dev and both on this computer (97 of 97 each): no failed step, clean
- beta.194, 2026-12-26 17:44Z, `af0fd0595544a5721c24a02efa5cbd0b07b13ec0` (tests that waited when the engine ended run after the next start (rows 783 and 885)). Used store: tool hooks 0.02 s idle (stable 0.10), 0.03 while tests run (stable 0.27), 0 of 46 cut (stable 1 of 37); every failure and fix told once, 0.2 to 1.2 s after the result was readable (stable 0.7 to 2.5); first failure 88.4 s in the used worktree, 11.1 in the other, 2.6 after the second upgrade (stable 58.9 and 131.8, after the way back); fixes 17.9 (the first after the switch; stable 19.9), 2.5, 2.0 s (stable 9.1); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.03 s (stable 0.08), 0 of 46 cut; first failure 5.3 and 3.4 s, 2.9 after the second upgrade (stable 25.4, 54.8); fixes 3.1, 2.7, 1.6 s (stable 7.6, 7.9); told 0.0 to 0.3 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 1 of 13, stable 0 of 9. CI: `a_file_tool_brings…` (row 958); `group-lanes-moments.test.ts` once in Node 22 1/6 (TypeScript only, no TypeScript file differs from 193, green in 193 and 195); 73 of 73 installer tests; macOS deferred. Both parts of the check on boat.dev: the used store only Cezar's flaky test (0 of 8 without Squeal this time); fresh clean
- beta.195, 2026-12-26 17:45Z, `876a8b595547391f84f417dbb449927fe9b2d47b` (a remote machine sleeps and stays asleep, edits during a failed listing run later (rows 751, 752, 757, 758, 961; @3118)). Used store: tool hooks 0.02 s idle (stable 0.10), 0.03 while tests run (stable 0.17), 0 of 47 cut (stable 0 of 37); every failure and fix told once, 0.3 to 0.4 s after the result was readable (stable 0.5 to 0.8), one after 3.8 s with hook 3, one after 4.6 s with hook 3; first failure 69.8 s in the used worktree, 11.2 in the other, 2.8 after the second upgrade (stable 42.6 and 72.4, after the way back); fixes 12.2 (the first after the switch; stable 10.7), 1.7, 2.1 s (stable 7.9); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.10), 0 of 46 cut; first failure 4.7 and 3.6 s, 4.1 after the second upgrade (stable 52.9, 61.7); fixes 2.3, 3.3, 2.5 s (stable 13.2, 7.3); told 0.0 to 0.4 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 2 of 13, stable 0 of 9. CI: `a_rekey_between_cuts…` on ARM (row 984), `and_so_does_one_in_codex` (test only), `install-sh-containers.test.ts` (TypeScript store process, row 927); Node 22 green; 73 of 73 installer tests; macOS deferred. Both parts of the check on boat.dev: the used store Cezar's flaky test (2 of 8 without Squeal) and the `.git` test; fresh clean
- beta.196, 2026-12-26 18:18Z, `12d0aae09c0af4bc8f5c8f739fec497f327324a4` (a switch beside a container with the same installation at another path refuses, a missing native folder is explained (row 949)). Used store: tool hooks 0.04 s idle (stable 0.12), 0.11 while tests run (stable 0.17), 3 of 47 cut (stable 0 of 37); every failure and fix told once, 0.4 to 1.0 s after the result was readable (stable 0.6 to 1.3), one after 6.7 s with hook 3; first failure 170.3 s in the used worktree, 15.1 in the other, 4.3 after the second upgrade (stable 83.4 and 84.9, after the way back); fixes 37.7 (the first after the switch; stable 17.6), 4.9, 24.7 s (stable 9.2); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.09), 0 of 46 cut; first failure 3.5 and 2.4 s, 3.1 after the second upgrade (stable 40.4, 49.3); fixes 1.4, 2.5, 1.6 s (stable 10.5, 6.7); told 0.0 to 0.4 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 5 of 13, stable 0 of 9. CI: `a_word_about_all_edited_tests_waits…` (a race of two wordings; 196 changes no daemon code); Node 22, packages and Linux Cargo green; 75 of 75 installer tests; macOS deferred. The first try of both checks stopped at once: the check program did not know the new hook command (repaired, `89caf401e8`). Both parts of the check on boat.dev: the used store only Cezar's flaky test (1 of 8 without Squeal), on the slow machine type of row 992, fresh clean; both on this computer (97 of 97 each)
- beta.197, 2026-12-26 18:19Z, `799f44c29fe14b7143ab306eca6feee68f162bf7` (a restart of the runners before the first part has ended gives the edit a new first part (row 952)). Used store: tool hooks 0.02 s idle (stable 0.08), 0.03 while tests run (stable 0.14), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.2 to 0.4 s after the result was readable (stable 0.4 to 1.3); first failure 4.5 s in the used worktree, 9.4 in the other, 2.0 after the second upgrade (stable 39.8 and 44.0, after the way back); fixes 1.6 (the first after the switch; stable 10.0), 1.9, 1.6 s (stable 8.1); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.04 s (stable 0.16), 0 of 46 cut; first failure 5.8 and 7.0 s, 4.3 after the second upgrade (stable 64.1, 102.5); fixes 2.9, 4.9, 2.9 s (stable 15.9, 12.9); told 0.1 to 0.7 s after readable (stable 0.2 to 0.3). "Not confirmed" (row 669): 1 of 12, stable 0 of 8. CI: `a_rekey_between_cuts…` on ARM (row 984) and one 5 s timeout of stable's chokidar watcher test (`change-feed.test.ts:242`), neither touched by 197; 75 of 75 installer tests; macOS deferred. Used store: clean, first failure in the used worktree 4.5 s (170 in 196). Fresh clone: every step passed, one `squeal stop` in the clean-up exited 1 after 5.2 s with nothing left (row 993)
- beta.198, 2026-12-26 18:53Z, `a4190721ea1458d4cf8d3eabf50df8b2b44d79fc` (the installer and `squeal update` accept a Codex plugin folder that Codex has put back to stable's files, byte for byte (row 987, step one)). Used store: tool hooks 0.04 s idle (stable 0.15), 1.00 while tests run (stable 0.18), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.5 to 1.4 s after the result was readable (stable 0.8 to 1.4); first failure 10.8 s in the used worktree, 14.4 in the other, 4.9 after the second upgrade (stable 85.5 and 102.7, after the way back); fixes 3.8 (the first after the switch; stable 18.6), 6.0, 23.0 s (stable 11.3); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.10), 0 of 46 cut; first failure 3.3 and 2.7 s, 3.1 after the second upgrade (stable 53.4, 49.9); fixes 1.6, 2.5, 1.9 s (stable 12.9, 10.0); told 0.0 to 0.4 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 3 of 12, stable 0 of 8. CI: `a_word_about_all_edited_tests_waits…` (race of two wordings) and `busy::again::a_fix_that_lands_after_the_hook…` ("not confirmed" beside a right pass under load, family of 926); 198 changes no daemon code; 75 of 75 installer tests; macOS deferred. Both checks on boat.dev clean, both on this computer clean (97 of 97 each)
- beta.207, 2026-12-26 19:53Z, `e22cb4410957884ccf6e25996719f614f503f7b9` (a failure is told once when the engine rests (row 942), and the edit after a new failure is stopped again (rows 954 and 958)). Used store: tool hooks 0.02 s idle (stable 0.10), 0.05 while tests run (stable 0.15), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.4 to 0.7 s after the result was readable (stable 0.5 to 1.3); first failure 7.8 s in the used worktree, 8.2 in the other, 2.8 after the second upgrade (stable 46.7 and 67.6, after the way back); fixes 3.2 (the first after the switch; stable 11.0), 1.9, 2.7 s (stable 10.7); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.07), 0 of 46 cut; first failure 3.7 and 2.7 s, 3.3 after the second upgrade (stable 30.9, 38.0); fixes 2.1, 2.3, 1.8 s (stable 7.2, 6.0); told 0.0 to 0.3 s after readable (stable 0.1). "Not confirmed" (row 669): 2 of 12, stable 0 of 8. CI: stderr line "slow stop" on slow runners (one poisoned a lock and ten tests with it), `a_rekey_between_cuts…` (984), `the_report_after_a_switch…`. Both checks on boat.dev clean, 75 of 75 installer tests; macOS deferred
- beta.208, 2026-12-26 19:55Z, `50271633acf7317462510291221021daf0da34a2` (tests that write scratch files keep their results, and folders loaded by a computed name keep no old pass (rows 566, 784, 787, 910, 886, 889, 909)). Used store: tool hooks 0.04 s idle (stable 0.17), 0.05 while tests run (stable 0.19), 0 of 46 cut (stable 2 of 37); every failure and fix told once, 0.5 to 1.1 s after the result was readable (stable 1.0 to 4.4); first failure 14.1 s in the used worktree, 17.1 in the other, 4.6 after the second upgrade (stable 164.4 and 127.2, after the way back); fixes 3.8 (the first after the switch; stable 23.5), 6.2, 3.8 s (stable 15.4); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.08), 0 of 46 cut; first failure 6.2 and 2.6 s, 3.1 after the second upgrade (stable 35.2, 50.5); fixes 2.9, 2.3, 1.6 s (stable 14.8, 9.1); told 0.0 to 0.3 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 3 of 12, stable 0 of 8. CI: `change-feed.test.ts:242` (5 s limit), `a_rekey_between_cuts…` (984), `barrier::keeper` (repaired in 209). Both checks on boat.dev clean, 75 of 75 installer tests; macOS deferred
- beta.209, 2026-12-26 20:03Z, `3b58e6028086257734e48abdbbbbba6bf263e325` (the background process shares the import lists of the test files in memory (row 890), and a full memory ends a test run before it (row 891)). Used store: tool hooks 0.03 s idle (stable 0.12), 0.19 while tests run (stable 0.19), 0 of 47 cut (stable 1 of 37); every failure and fix told once, 0.2 to 0.8 s after the result was readable (stable 0.8 to 2.0), one after 4.2 s with hook 3; first failure 5.2 s in the used worktree, 8.4 in the other, 3.9 after the second upgrade (stable 96.0 and 81.6, after the way back); fixes 2.1 (the first after the switch; stable 16.5), 1.9, 2.7 s (stable 13.2); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.09), 0 of 46 cut; first failure 4.1 and 2.6 s, 3.1 after the second upgrade (stable 39.0, 45.5); fixes 2.1, 2.1, 1.7 s (stable 10.5, 8.0); told 0.1 to 0.4 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 1 of 12, stable 0 of 8. CI: parity Engine host tests floor-first cut at its 25 minutes with 635 passed and 0 failed (dev-first green), and Clone daemon floor-first state cut at its 20 minutes with 0 failed; macOS. Both checks on boat.dev clean, 75 of 75 installer tests; macOS deferred
- beta.210, 2026-12-26 20:39Z, `2747d36eb39875cbff63309d516feb7e3d563c6c` (every new session hears that the worktree is stopped, and an edit in any of them is followed (row 986)). Used store: tool hooks 0.04 s idle (stable 0.09), 0.67 while tests run (stable 0.14), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.3 to 0.7 s after the result was readable (stable 0.5 to 1.8); first failure 5.3 s in the used worktree, 9.2 in the other, 3.8 after the second upgrade (stable 57.1 and 64.3, after the way back); fixes 2.1 (the first after the switch; stable 10.9), 3.1, 2.9 s (stable 9.6); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.03 s (stable 0.11), 0 of 46 cut; first failure 4.5 and 3.7 s, 4.1 after the second upgrade (stable 50.1, 80.4); fixes 2.3, 2.7, 2.7 s (stable 13.0, 12.3); told 0.1 to 0.4 s after readable (stable 0.2 to 0.4). "Not confirmed" (row 669): 0 of 12, stable 0 of 8. CI: `compare.test.ts` ran past 300 s on a slow runner; one Engine host leg cut at 25 minutes with 637 passed and 0 failed, the other leg green. Both checks on boat.dev and both on the shared host clean, 75 of 75 installer tests; macOS deferred
- beta.211, 2026-12-26 20:43Z, `840d8be916dc812d18b48afe8beb7ccc014140e6` (an early edit in a large repository is answered from Squeal's own import lists (row 959)). Used store: tool hooks 0.02 s idle (stable 0.09), 0.07 while tests run (stable 0.10), 0 of 47 cut (stable 0 of 37); every failure and fix told once, 0.2 to 0.6 s after the result was readable (stable 0.5 to 1.3), one after 4.0 s with hook 3; first failure 6.2 s in the used worktree, 10.2 in the other, 2.4 after the second upgrade (stable 77.1 and 53.7, after the way back); fixes 2.1 (the first after the switch; stable 8.1), 1.9, 1.8 s (stable 8.5); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.10), 0 of 46 cut; first failure 3.7 and 3.0 s, 3.3 after the second upgrade (stable 67.0, 59.8); fixes 1.6, 2.7, 2.5 s (stable 10.1, 56.4); told 0.1 to 0.3 s after readable (stable 0.1 to 0.8). "Not confirmed" (row 669): 1 of 12, stable 0 of 8. CI: `host-nice.test.ts:475` (known); both Engine host legs cut at 25 minutes with 643 and 641 passed and 0 failed (complete and green in beta.212, which contains it). 74 of 75 installer tests: one start message in Pi did not come on a slow machine, then 20 of 20 on this build and 20 of 20 on beta.210. Both checks on boat.dev clean; macOS deferred
- beta.212, 2026-12-26 20:43Z, `5fdcd7708edf952a12a8d2f2a22f9fb9e9296d58` (the second run of a new failure goes before old tests after an upgrade (row 985)). Used store: tool hooks 0.02 s idle (stable 0.07), 0.04 while tests run (stable 0.14), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.2 to 0.5 s after the result was readable (stable 0.4 to 0.8); first failure 8.5 s in the used worktree, 7.1 in the other, 2.5 after the second upgrade (stable 33.2 and 56.4, after the way back); fixes 2.2 (the first after the switch; stable 10.6), 1.5, 2.0 s (stable 5.7); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.08), 0 of 46 cut; first failure 3.5 and 2.2 s, 3.3 after the second upgrade (stable 33.2, 54.1); fixes 1.4, 2.3, 1.8 s (stable 8.6, 8.1); told 0.0 to 0.3 s after readable (stable 0.1). "Not confirmed" (row 669): 1 of 12, stable 0 of 8. CI: `and_so_does_one_in_codex` (known, slow runner); one Engine host leg cut at 25 minutes with 637 passed and 0 failed, the other complete and green. Both checks on boat.dev clean, 75 of 75 installer tests; macOS deferred
- beta.217, 2026-12-26 21:19Z, `cfbb659833480f75830ffd6a139457aeda8325dc` (Codex keeps running Squeal's hooks when it installs our plugin again, and a killed installation is put right by the next one (row 987, second half)). Used store: tool hooks 0.04 s idle (stable 0.11), 0.81 while tests run (stable 0.16), 1 of 46 cut (stable 0 of 37); every failure and fix told once, 0.1 to 0.8 s after the result was readable (stable 0.7 to 1.5); first failure 10.8 s in the used worktree, 12.6 in the other, 3.5 after the second upgrade (stable 86.9 and 78.3, after the way back); fixes 3.6 (the first after the switch; stable 13.7), 2.5, 2.3 s (stable 9.6); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.03 s (stable 0.09), 0 of 46 cut; first failure 4.9 and 3.5 s, 2.5 after the second upgrade (stable 50.9, 67.9); fixes 2.1, 3.8, 1.6 s (stable 8.0, 63.1); told 0.1 to 0.5 s after readable (stable 0.1 to 0.7). "Not confirmed" (row 669): 2 of 12, stable 0 of 8. CI: `the_report_after_a_switch…` and `a_rekey_between_cuts…` on ARM (both known, repaired in 221); macOS. Both checks on boat.dev and both on the shared host clean, 75 of 75 installer tests
- beta.218, 2026-12-26 21:19Z, `a7bc269810b905e37f9e55e909fcccbdfd41a99e` (the first look through a large Vitest repository beside edits is as fast again as before 211 (row 994)). Used store: tool hooks 0.03 s idle (stable 0.13), 0.06 while tests run (stable 0.19), 0 of 46 cut (stable 1 of 37); every failure and fix told once, 0.3 to 0.8 s after the result was readable (stable 0.7 to 2.9); first failure 6.8 s in the used worktree, 10.3 in the other, 3.3 after the second upgrade (stable 98.5 and 92.1, after the way back); fixes 2.2 (the first after the switch; stable 20.7), 2.1, 2.1 s (stable 9.5); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.09), 0 of 46 cut; first failure 4.3 and 3.0 s, 3.3 after the second upgrade (stable 41.0, 55.4); fixes 1.8, 2.3, 2.1 s (stable 10.7, 8.8); told 0.0 to 0.3 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 1 of 12, stable 0 of 8. CI: `test/cli/main.test.ts:251` (5 s limit for a start from the sources, slow runner); macOS. Both checks on boat.dev clean, 75 of 75 installer tests
- beta.219, 2026-12-26 21:48Z, `9408df26f315307674560ac3180ff6aee3904908` (`squeal stop` waits for a large test process that is already ending (row 993)). Used store: tool hooks 0.04 s idle (stable 0.15), 1.17 while tests run (stable 0.18), 0 of 46 cut (stable 1 of 37); every failure and fix told once, 0.5 to 1.3 s after the result was readable (stable 0.8 to 1.9); first failure 13.4 s in the used worktree, 12.0 in the other, 4.7 after the second upgrade (stable 100.1 and 98.6, after the way back); fixes 3.6 (the first after the switch; stable 16.4), 3.4, 3.4 s (stable 12.1); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.07), 0 of 46 cut; first failure 3.2 and 2.1 s, 3.3 after the second upgrade (stable 37.1, 36.9); fixes 1.6, 1.8, 1.8 s (stable 9.2, 5.6); told 0.0 to 0.2 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 2 of 12, stable 0 of 8. CI: `a_publication_crossing…` (known) and `history::unproved` with the "slow stop" line on stderr (repaired in 221); macOS. Both checks on boat.dev clean, both checks of 220 on the shared host cover it, 75 of 75 installer tests
- beta.220, 2026-12-26 22:20Z, `40d8cb71b570ab0787a00b80c0591d3a34c0398d` (what a test left running is ended before its run counts as done (row 990 parts 1 and 2, with three repairs)). Used store: tool hooks 0.02 s idle (stable 0.09), 0.04 while tests run (stable 0.13), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.2 to 0.6 s after the result was readable (stable 0.4 to 1.2); first failure 4.7 s in the used worktree, 6.7 in the other, 2.7 after the second upgrade (stable 36.4 and 61.9, after the way back); fixes 1.6 (the first after the switch; stable 9.4), 1.7, 1.6 s (stable 6.8); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.10), 0 of 46 cut; first failure 3.7 and 2.7 s, 4.3 after the second upgrade (stable 41.8, 51.5); fixes 1.6, 2.5, 3.1 s (stable 14.0, 9.6); told 0.1 to 0.4 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 1 of 12, stable 0 of 8. CI: `and_so_does_one_in_codex` with the "slow stop" line on stderr (repaired in 221) and `transfer-import-sliced.test.ts:138` (known); macOS. Both checks on boat.dev and both on the shared host clean, 74 of 75 installer tests (row 983)
- beta.222, 2026-12-26 22:20Z, `bfa59de27ae9eb8c7eeafcd1da4cdc648098188f` (a Vitest test with a computed import keeps its result (row 957 b; with the test repairs of 221)). Used store: tool hooks 0.02 s idle (stable 0.09), 0.09 while tests run (stable 0.11), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.2 to 0.5 s after the result was readable (stable 0.5 to 1.4); first failure 5.2 s in the used worktree, 10.5 in the other, 2.7 after the second upgrade (stable 48.4 and 51.0, after the way back); fixes 1.6 (the first after the switch; stable 7.3), 1.7, 1.8 s (stable 7.2); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.08), 0 of 46 cut; first failure 4.1 and 3.4 s, 5.4 after the second upgrade (stable 38.2, 66.5); fixes 1.9, 2.9, 2.5 s (stable 11.8, 9.8); told 0.0 to 0.5 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 2 of 14, stable 0 of 8. CI: `key-format.test.ts` (case follows in 224); macOS. Fresh check clean; used-store check: one other test of Cezar failed once and passed again, 2 of 8 plain runs fail without Squeal; 75 of 75 installer tests
- beta.223, 2026-12-26 22:20Z, `5988d1e040b655a64ed2455cae66481cc199c8f0` (four special pytest cases no longer cost other tests their results (rows 749, 755, 756, 960)). Used store: tool hooks 0.03 s idle (stable 0.12), 0.07 while tests run (stable 0.34), 1 of 46 cut (stable 0 of 37); every failure and fix told once, 0.3 to 0.9 s after the result was readable (stable 0.8 to 1.8); first failure 7.5 s in the used worktree, 13.1 in the other, 6.5 after the second upgrade (stable 88.3 and 94.9, after the way back); fixes 2.3 (the first after the switch; stable 21.2), 2.3, 4.7 s (stable 11.2); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.09), 0 of 46 cut; first failure 4.1 and 2.4 s, 3.9 after the second upgrade (stable 45.2, 53.1); fixes 1.6, 2.3, 1.9 s (stable 13.8, 6.3); told 0.0 to 0.3 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 2 of 12, stable 0 of 8. CI: `key-format.test.ts` as in 222; macOS. Both checks on boat.dev clean, 75 of 75 installer tests
- beta.225, 2026-12-26 22:21Z, `bf7d044c146d6975728d800d1db883a622c69f4f` (pytest runs on a remote machine again (row 953; with the test repairs of 224)). Used store: tool hooks 0.02 s idle (stable 0.09), 0.04 while tests run (stable 0.17), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.1 to 0.6 s after the result was readable (stable 0.8 to 1.3); first failure 4.8 s in the used worktree, 7.4 in the other, 4.4 after the second upgrade (stable 46.8 and 95.6, after the way back); fixes 1.6 (the first after the switch; stable 14.0), 1.7, 2.8 s (stable 8.6); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.09), 0 of 46 cut; first failure 3.9 and 2.6 s, 3.3 after the second upgrade (stable 40.2, 42.7); fixes 1.6, 2.0, 2.1 s (stable 11.9, 7.2); told 0.0 to 0.4 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 2 of 12, stable 0 of 8. CI: `live_pytest_peer_withdraws…` (the test's stand-in for pytest never reports the setup; test only, repaired by `168c3ee490`) and `live_only_queue_prevents_confirmation…` (compares two texts that differ only in the load figure, 0.24 and 0.22; test only); macOS. Both checks on boat.dev clean, 75 of 75 installer tests
- beta.232, 2026-12-26 22:45Z, `b9ec804dc0f8d3bb90012a4117ad4f1851360843` (the direct test of an edited file first after a start (1000), and four repairs for several sessions in one worktree (995 with 997, 996, 1015), a daemon that a test starts (1010); replaces 227 to 231). Used store: tool hooks 0.03 s idle (stable 0.11), 0.05 while tests run (stable 0.18), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.1 to 0.8 s after the result was readable (stable 0.6 to 1.4); first failure 7.4 s in the used worktree, 7.5 in the other, 3.8 after the second upgrade (stable 67.8 and 61.3, after the way back); fixes 1.9 (the first after the switch; stable 13.0), 1.9, 2.9 s (stable 9.2); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.08), 0 of 46 cut; first failure 3.5 and 2.7 s, 3.3 after the second upgrade (stable 37.3, 41.1); fixes 1.6, 1.8, 1.9 s (stable 9.4, 6.2); told 0.0 to 0.3 s after readable (stable 0.1). "Not confirmed" (row 669): 2 of 12, stable 0 of 8. CI: CLI parity `status-notes-failures-in-src` (load average 2.75 against 2.90 in the text, test only), `lifecycle.test.ts:380` (container list empty once); macOS. Both checks on boat.dev clean, 75 of 75 installer tests
- beta.233, 2026-12-27 00:44Z, `50211844ed13eb747d4875be7d0fb1cf0c171521` (large beta: #392 (1021), #277 (1022), containers (888, 980, 990), linked packages and links (613, 717, 1005), 926 + 998 part 1, 962, 963, 966, 744 part two, 752; first with macOS packages). Used store: tool hooks 0.02 s idle (stable 0.08), 0.05 while tests run (stable 0.17), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.0 to 0.3 s after the result was readable (stable 0.6 to 1.2); first failure 5.8 s in the used worktree, 5.2 in the other, 2.3 after the second upgrade (stable 43.9 and 57.2, after the way back); fixes 1.9 (the first after the switch; stable 7.0), 1.9, 1.8 s (stable 8.1); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.07), 0 of 46 cut; first failure 2.6 and 2.2 s, 3.9 after the second upgrade (stable 34.6, 35.3); fixes 1.4, 1.8, 2.5 s (stable 10.0, 5.4); told 0.1 to 0.2 s after readable (stable 0.1). "Not confirmed" (row 669): 1 of 12, stable 1 of 10. CI: `install-sh-rust.test.ts:1511` (its own helper not up, green in the second attempt), `daemon::hung::a_daemon_that_works_without_a_greeting…` on ARM (test helper reads a note between create and write); macOS. Host check 97 + 97 PASS, both checks on boat.dev clean (one optional step: stable ran tests that need sdlc-tools), 75 of 75 installer tests
- beta.234, 2026-12-27 04:31Z, `c4161f0fb0c0861a125ae818d25f79ed924b2f90` (large beta: session start (1025), faster edits and messages of all runners and containers side by side (981, 982 parts one and two), run --all takes over (1024), fewer double runs (1013), coverage of node:test and Jest (726), retry in its worktree (1033), macOS rests (1021, 1029)). Used store: tool hooks 0.02 s idle (stable 0.07), 0.03 while tests run (stable 0.14), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.3 to 0.4 s after the result was readable (stable 0.4 to 0.8); first failure 6.1 s in the used worktree, 6.0 in the other, 2.5 after the second upgrade (stable 35.1 and 54.9, after the way back); fixes 2.1 (the first after the switch; stable 9.7), 1.9, 1.8 s (stable 5.9); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.09), 0 of 46 cut; first failure 3.9 and 2.9 s, 3.7 after the second upgrade (stable 38.9, 56.3); fixes 1.4, 2.5, 1.8 s (stable 9.8, 8.1); told 0.1 to 0.2 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 1 of 12, stable 1 of 10. CI: Linux x64 red once from outer_run (timing, row 1027), ARM, all nine macOS test jobs (5,785 tests), CI, parity and packages green
- beta.236, 2026-12-27 07:52Z, `7d76d14be27e45a252ea017d039179f2b89bb057` (reviewed repairs: engine panic beside a second runner (1038), Jest setup file that throws (1035), containers parts three and four (982); without 1031). Used store: tool hooks 0.03 s idle (stable 0.10), 0.07 while tests run (stable 0.11), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.1 to 0.6 s after the result was readable (stable 0.5 to 1.0); first failure 5.1 s in the used worktree, 4.8 in the other, 3.1 after the second upgrade (stable 55.2 and 64.2, after the way back); fixes 1.7 (the first after the switch; stable 13.7), 1.9, 4.1 s (stable 9.9); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.05 s (stable 0.14), 0 of 46 cut; first failure 5.8 and 4.2 s, 5.7 after the second upgrade (stable 75.4, 72.6); fixes 2.5, 3.5, 3.4 s (stable 14.1, 73.0); told 0.1 to 0.4 s after readable (stable 0.2 to 0.9). "Not confirmed" (row 669): 1 of 18, stable 1 of 4. CI: Linux x64, CI, parity and packages green; ARM red once from the route-lock test (known, unstable); macOS engine-rest stopped at moving_folder and engine-remote red once from a test (both repaired for the next beta)
- beta.237, 2026-12-27 14:20Z, `866ede782f5aba0f5cd4c882a5a1dd56d204c380` (first full pass (1034), one edit in a very large store (1031, 1049), SSH fixes (1032), hooks above 2,048 changed files (1042), hook under load (1044), waiting Stop (1045), retry during a second run (1046), run --all beside a change (1039), queued file after a stop (1041), line at the first start (1037)). Used store: tool hooks 0.02 s idle (stable 0.09), 0.09 while tests run (stable 0.14), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.2 to 0.3 s after the result was readable (stable 0.4 to 0.8); first failure 3.9 s in the used worktree, 6.0 in the other, 2.3 after the second upgrade (stable 34.5 and 46.2, after the way back); fixes 1.4 (the first after the switch; stable 7.2), 1.7, 1.6 s (stable 9.6); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.04 s (stable 0.14), 0 of 46 cut; first failure 6.0 and 4.4 s, 5.0 after the second upgrade (stable 53.0, 74.1); fixes 2.7, 4.0, 2.7 s (stable 13.3, 10.9); told 0.2 to 0.4 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 0 of 13, stable 1 of 11. CI: CI 52110283335 green; Rust 52110283268 green on Linux and macOS (two Mac tests and `historical_cache_launchers…` passed when repeated); parity 52110283292 red in both attempts from `live_only_queue_prevents_confirmation_of_the_first_seed` (load text of the test; one silent first Stop after 2.008 s; 0 of 600 in repeats of beta.236 and beta.237 each, run 52116932729); packages, bundles and private green
- beta.238, 2026-12-27 17:11Z, `209613fb2abefd646364bfcb8333453f6c35d7a3` (failures at the end of a turn right after an edit (1059), during a retry (1057), first Stop on a slow machine (1055), first look after a start and linked packages (1051), start with a very large store (1054), connection drop with several remote runs (1060), coverage of a finished file in a cut run (1061)). Used store: tool hooks 0.03 s idle (stable 0.10), 0.05 while tests run (stable 0.14), 1 of 46 cut (stable 0 of 37); every failure and fix told once, 0.2 to 0.4 s after the result was readable (stable 0.7 to 1.3); first failure 5.1 s in the used worktree, 10.8 in the other, 3.1 after the second upgrade (stable 58.6 and 74.0, after the way back); fixes 2.1 (the first after the switch; stable 15.3), 2.1, 2.1 s (stable 9.8); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.09), 0 of 46 cut; first failure 3.5 and 2.4 s, 3.5 after the second upgrade (stable 45.8, 57.0); fixes 1.4, 2.3, 1.9 s (stable 12.4, 11.2); told 0.1 to 0.2 s after readable (stable 0.1 to 0.4). "Not confirmed" (row 669): 1 of 12, stable 1 of 10. CI: CI 52138280937, parity 52138280941 and Linux Rust 52138280801 green on the exact commit; macOS red once in engine-remote (`a_first_part_after_a_listing_without_the_lane`, no wrong result)
- beta.239, 2026-12-27 21:46Z, `934b8358993f8c30a25be7e6d2ec06f7d7947223` (the end of a turn with linked and pnpm packages and beside many running tests, a failure lost there when an edit comes at the same moment (1066), and three readings of the installed packages per edit instead of seven (1070)). Used store: tool hooks 0.02 s idle (stable 0.07), 0.04 while tests run (stable 0.14), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.1 to 0.4 s after the result was readable (stable 0.5 to 1.0); first failure 4.2 s in the used worktree, 10.6 in the other, 2.5 after the second upgrade (stable 43.5 and 62.3, after the way back); fixes 2.1 (the first after the switch; stable 11.0), 1.9, 2.1 s (stable 6.7); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.06), 0 of 46 cut; first failure 3.3 and 2.2 s, 3.7 after the second upgrade (stable 35.6, 41.2); fixes 1.4, 2.1, 1.9 s (stable 8.6, 5.2); told 0.1 s after readable (stable 0.1). "Not confirmed" (row 669): 1 of 12, stable 1 of 11. CI: full CI, parity, packages and Rust on Linux green on the stamped commit (52171626052, 52171626096, 52171626015, 52171626050); macOS red once in daemon-boundary, a test that did not know the early end, repaired in the landing
- beta.240, 2026-12-28 03:12Z, `03a4c6a40d4494c0ad4ccd1b3e6f62242c2f8fe5` (a test that imports a freshly made temporary file has a result on a remote machine again (1073, #393), and a result that comes in while `squeal stop --at` runs is kept (1058); five macOS tests made steady). Used store: tool hooks 0.03 s idle (stable 0.10), 0.08 while tests run (stable 0.12), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.1 to 0.4 s after the result was readable (stable 0.6 to 1.3); first failure 6.5 s in the used worktree, 6.6 in the other, 2.8 after the second upgrade (stable 74.2 and 69.9, after the way back); fixes 2.2 (the first after the switch; stable 16.2), 2.7, 2.1 s (stable 9.0); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.10), 0 of 46 cut; first failure 3.1 and 2.9 s, 3.7 after the second upgrade (stable 54.7, 54.2); fixes 1.4, 2.3, 1.6 s (stable 11.3, 7.5); told 0.1 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 1 of 12, stable 1 of 10. CI: full CI, parity, packages and Rust incl. macOS green on the stamped commit (52210095738, 52210095681, 52210095697, 52210095761)
- beta.242, 2026-12-28 09:33Z, `055be0f6a90b06e3a0d542583138cfb766023304` (an edit in a large repository runs its own tests before the whole listing, a background run gives way at once, and quick files get their turn in the background (1076)). Used store: tool hooks 0.03 s idle (stable 0.15), 0.07 while tests run (stable 0.17), 0 of 46 cut (stable 1 of 37); every failure and fix told once, 0.2 to 0.4 s after the result was readable (stable 0.7 to 2.0); first failure 9.5 s in the used worktree, 8.4 in the other, 3.3 after the second upgrade (stable 107.3 and 96.2, after the way back); fixes 2.4 (the first after the switch; stable 15.9), 2.5, 2.8 s (stable 11.3); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.10), 0 of 46 cut; first failure 3.9 and 2.9 s, 4.3 after the second upgrade (stable 46.8, 63.0); fixes 1.6, 2.3, 2.1 s (stable 12.3, 7.7); told 0.1 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 1 of 12, stable 1 of 10. CI: full CI, parity, packages and Rust incl. macOS green on the stamped commit at the first try (52255529699, 52255529717, 52255529678, 52255529712)
- beta.243, 2026-12-28 12:24Z, `a3515a60ec3c1af05756919fb6d31bf089717ac4` (a further worktree takes over later results and counts them in its first message (1085, 1087), a fresh Agent37 machine is asked again until it takes connections (1091), the first start waits for a long copy (1072), squeal ps names the worktrees (1095)). Used store: tool hooks 0.03 s idle (stable 0.11), 0.12 while tests run (stable 0.19), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.3 to 0.5 s after the result was readable (stable 0.7 to 1.2); first failure 6.0 s in the used worktree, 6.6 in the other, 2.8 after the second upgrade (stable 55.7 and 109.0, after the way back); fixes 1.7 (the first after the switch; stable 22.8), 3.3, 1.9 s (stable 8.9); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.01 s (stable 0.06), 0 of 46 cut; first failure 2.9 and 1.8 s, 2.4 after the second upgrade (stable 25.4, 32.0); fixes 1.2, 1.6, 1.2 s (stable 9.0, 5.6); told 0.1 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 0 of 12, stable 1 of 10. CI: CI (52287657368, second attempt: the known flaky host-nice.test.ts:650), parity (52287657496), packages (52287657485) and all macOS groups of Rust (52287657468) green on the stamped commit; Linux arm red once in squeal-wire's each_answer_and_the_end_ring_once_they_can_be_taken, a race of the test alone (the greeting's reply can ring just after the listener is set), code unchanged since beta.242
- beta.244, 2026-12-28 15:19Z, `473a314295b63cb232566a82fa236d9b07f637e5` (a test below a project's root that imports temporary files is accepted (1099), a further worktree takes over what the first one learned (1082), resting worktrees stay asleep for another one's news (1092), more than 32 worktrees take turns, idle Claude Code sessions included (1098, 1104), a run asked for is kept while the machine is away (1097), a test whose key returns is not lost (1105), squeal ps leaves out no worktree (1095), a panic is logged (1093)). Used store: tool hooks 0.05 s idle (stable 0.15), 0.09 while tests run (stable 0.16), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.2 to 0.6 s after the result was readable (stable 0.7 to 1.3); first failure 7.6 s in the used worktree, 8.4 in the other, 7.3 after the second upgrade (stable 89.3 and 96.8, after the way back); fixes 2.8 (the first after the switch; stable 15.8), 3.3, 3.4 s (stable 11.2); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.03 s (stable 0.09), 0 of 46 cut; first failure 3.7 and 2.5 s, 5.0 after the second upgrade (stable 46.8, 39.8); fixes 1.6, 2.1, 1.9 s (stable 13.2, 5.9); told 0.1 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 1 of 12, stable 1 of 10. CI: CI (52316627578), parity (52316627475), packages (52316627623) and Rust (52316627612) with all macOS groups green on the stamped commit at the first attempt
- beta.245, 2026-12-28 17:12Z, `54f9dcf05977b6c0fac27c90de3ad11c6645d6ab` (env file edits run their Vitest tests again (1096), a run that an edit interrupts keeps its finished files and the edit goes first (1076 part 2, 1079, 1090), one run per file on a new store with a remote test machine (1106)). Used store: tool hooks 0.03 s idle (stable 0.07), nan while tests run (stable 0.15), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.2 to 1.6 s after the result was readable (stable 0.4 to 1.1); first failure 7.1 s in the used worktree, 8.8 in the other, 2.0 after the second upgrade (stable 44.5 and 70.2, after the way back); fixes 2.2 (the first after the switch; stable 13.1), 1.3, 3.6 s (stable 6.3); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.08), 0 of 46 cut; first failure 2.8 and 1.5 s, 3.3 after the second upgrade (stable 31.1, 40.7); fixes 1.4, 1.0, 1.4 s (stable 8.2, 7.1); told 0.1 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 1 of 12, stable 1 of 10. CI: CI (52333236654), parity (52333236531), packages (52333236621) and Rust (52333236631) with all macOS groups green on the stamped commit; two groups at the second attempt (exec-requests:260; native::pair::fast::child during a disk stall)
- beta.246, 2026-12-28 20:05Z, `102f5e6e8b6c174bb23b8d0960caf293e1b2c15c` (a remote runner prepared from an old copy of the worktree is not used, and test results of repositories with a remote test machine are dropped once (1108)). Used store: tool hooks 0.04 s idle (stable 0.15), 0.06 while tests run (stable 0.19), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.4 to 1.3 s after the result was readable (stable 0.9 to 1.6); first failure 8.9 s in the used worktree, 10.1 in the other, 7.6 after the second upgrade (stable 90.7 and 95.0, after the way back); fixes 3.3 (the first after the switch; stable 18.0), 2.0, 3.8 s (stable 12.2); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.07), 0 of 46 cut; first failure 3.5 and 1.3 s, 3.1 after the second upgrade (stable 34.6, 43.7); fixes 1.6, 1.2, 3.9 s (stable 9.2, 6.3); told 0.1 to 1.2 s after readable (stable 0.1). "Not confirmed" (row 669): 2 of 12, stable 1 of 10. CI: CI (52364832142), parity (52364832134), packages (52364832206) and Rust (52364832140) with all macOS groups green on the stamped commit; one parity group at the second attempt (two missed_there tests ran out of time during a 12 s stall of the machine)
- beta.247, 2026-12-29 00:55Z, `7fa5ea5a9c6c5907f5f594b7c2d23819ccc11d3f` (a known import hint stops background tests before the look over the tree, only when the file's bytes changed (1110 part 1), and background tests that an edit stopped go behind the waiting ones (1109), and an unchanged folder is not read again in each look over the tree (1110 part 2)). Used store: tool hooks 0.05 s idle (stable 0.14), 0.04 while tests run (stable 0.16), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.4 to 0.8 s after the result was readable (stable 0.7 to 1.4); first failure 7.4 s in the used worktree, 7.3 in the other, 7.1 after the second upgrade (stable 97.9 and 96.4, after the way back); fixes 3.3 (the first after the switch; stable 16.9), 1.5, 2.8 s (stable 13.2); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.09), 0 of 46 cut; first failure 3.7 and 2.0 s, 3.5 after the second upgrade (stable 45.1, 61.5); fixes 1.8, 1.7, 4.3 s (stable 12.3, 9.0); told 0.1 to 0.2 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 0 of 12, stable 1 of 10. CI: CI (52414727981; one test of the Pi plugin at the second attempt), parity (52414727956), packages (52414727936) and Rust (52414727975) with all macOS groups at the first attempt, green on the stamped commit
- beta.248, 2026-12-29 03:48Z, `6334efc81585402717466bd8cf8146056dcc3748` (the first save after an edit checks only the files that still have a key (1110 part 4)). Used store: tool hooks 0.03 s idle (stable 0.12), 0.09 while tests run (stable 0.18), 0 of 46 cut (stable 1 of 37); every failure and fix told once, 0.2 to 1.2 s after the result was readable (stable 0.9 to 2.1); first failure 4.8 s in the used worktree, 3.0 in the other, 9.8 after the second upgrade (stable 72.2 and 83.1, after the way back); fixes 1.5 (the first after the switch; stable 21.1), 0.9, 3.9 s (stable 10.6); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.03 s (stable 0.10), 0 of 46 cut; first failure 4.1 and 1.9 s, 3.5 after the second upgrade (stable 36.1, 60.1); fixes 1.6, 1.5, 1.2 s (stable 12.3, 8.8); told 0.1 to 0.2 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 1 of 12, stable 1 of 10. CI: CI (52437019705), parity (52437019621) and packages (52437019563) at the first attempt, Rust (52437019524) with all macOS groups at the first attempt; one Linux test (another_ran, first session message from saved results on a busy machine) red, 14 of 240 on beta.246 and 7 of 240 on this source in run 52442788768, so not new, on the stamped commit
- beta.249, 2026-12-29 05:56Z, `7d905cfe298deee942edbaad7e9ffe1c092964e2` (an edit keeps its place when the stop of a background run takes over 2 s (1110 part 3, third form), and a cut container repeat is cleaned up before the edit is listed (1065 part 1)). Used store: tool hooks 0.03 s idle (stable 0.08), 0.05 while tests run (stable 0.13), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.2 to 1.2 s after the result was readable (stable 0.5 to 0.9); first failure 5.0 s in the used worktree, 6.4 in the other, 2.1 after the second upgrade (stable 54.1 and 67.9, after the way back); fixes 1.9 (the first after the switch; stable 16.3), 0.9, 4.4 s (stable 7.2); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.10), 0 of 46 cut; first failure 3.3 and 1.1 s, 4.1 after the second upgrade (stable 38.3, 50.2); fixes 1.6, 1.0, 2.3 s (stable 14.4, 8.1); told 0.1 to 0.2 s after readable (stable 0.1 to 0.3). "Not confirmed" (row 669): 1 of 12, stable 1 of 10. CI: CI (52455287843), parity (52455287815) and packages (52455288026) at the first attempt, Rust (52455287805) with all macOS groups at the first attempt; one Linux arm64 test (daemon::routes::a_lock_that_is_never_free_costs_a_first_hook_its_own_deadline: on a slow machine the hook ended at its limit without its last line) red, code of that path equal to beta.248, on the stamped commit
- beta.250, 2026-12-29 13:14Z, `3ab06e7d31395b13d673e9908b27e013a5d097a5` (peers replay only committed additions of the shared input list instead of reloading it (1113), tests owed at a daemon end wake a sleeping remote machine (1114), squeal ps shows on-request files apart (1115), the recorder keeps its own built-ins (1116)). Used store: tool hooks 0.04 s idle (stable 0.12), 0.03 while tests run (stable 0.23), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.3 to 1.3 s after the result was readable (stable 0.8 to 1.4); first failure 5.3 s in the used worktree, 4.6 in the other, 3.2 after the second upgrade (stable 78.3 and 91.5, after the way back); fixes 1.7 (the first after the switch; stable 26.8), 0.9, 5.2 s (stable 11.2); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.03 s (stable 0.10), 0 of 46 cut; first failure 4.9 and 1.9 s, 3.5 after the second upgrade (stable 46.4, 67.5); fixes 2.3, 1.2, 1.4 s (stable 12.5, 11.0); told 0.1 to 0.3 s after readable (stable 0.2 to 0.3). "Not confirmed" (row 669): 1 of 12, stable 1 of 11. CI: packages (52521577742) green; CI (52521577847): install-sh-containers :64 set-up red at the first attempt and repeated, Node 22 (1/6) red only because json-spies.test.ts was missing from the list of tests that run unrecorded (5ce1fd7458, for the landing); parity (52521577871) and macOS engine-rest in Rust (52521577799) red only in owed::tentative::tentative_starts_keep_debt_..., an expectation from before 1114, repaired in 18a6ba795a; on the stamped commit
- beta.252, 2026-12-29 18:02Z, `4fd85f4dbea04f41a24b3ac0edde304b27b03bc5` (engines reuse unchanged work of peers, compress only new packs (1117); cheaper ageing of old results (1119); after an edit only the replaced rows are checked for removal (1150)). Used store: tool hooks 0.09 s idle (stable 0.12), 0.14 while tests run (stable 0.19), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.3 to 1.7 s after the result was readable (stable 0.9 to 1.6); first failure 15.6 s in the used worktree, 10.5 in the other, 3.1 after the second upgrade (stable 66.9 and 104.4, after the way back); fixes 2.7 (the first after the switch; stable 18.2), 1.3, 5.2 s (stable 15.4); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.03 s (stable 0.10), 0 of 46 cut; first failure 4.5 and 1.8 s, 3.5 after the second upgrade (stable 45.2, 55.0); fixes 1.9, 1.3, 1.2 s (stable 12.8, 7.1); told 0.1 to 0.2 s after readable (stable 0.1 to 0.3). "Not confirmed" (row 669): 1 of 12, stable 1 of 10. CI: two outdated Rust tests red on every machine, green with test-only 10974f7145; one x64 test and one Node 22 test red by chance
- beta.253, 2026-12-29 19:39Z, `c395aa537def94621e38984bd12ed007815aa861` (16 gaps against stable closed (1118, 1123, 1125 to 1129, 1131 to 1141): group limit across worktrees, wrong settings, prepare, scratch files, waits, merge conflict, stop, remove, warmup, hints, store size). Used store: tool hooks 0.04 s idle (stable 0.14), 0.12 while tests run (stable 0.19), 1 of 46 cut (stable 1 of 37); every failure and fix told once, 0.5 to 1.3 s after the result was readable (stable 0.9 to 1.9); first failure 7.9 s in the used worktree, 4.6 in the other, 4.3 after the second upgrade (stable 101.5 and 98.5, after the way back); fixes 2.3 (the first after the switch; stable 25.4), 1.1, 7.6 s (stable 14.0); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.06 s (stable 0.22), 0 of 46 cut; first failure 7.5 and 4.4 s, 6.5 after the second upgrade (stable 100.2, 154.6); fixes 4.0, 2.6, 2.3 s (stable 54.9, 20.0); told 0.2 to 0.3 s after readable (stable 0.3 to 0.5). "Not confirmed" (row 669): 1 of 12, stable 1 of 11. CI: 
- beta.254, 2026-12-29 22:52Z, `5afa62868097b2ba60f5457ecf6d85dfffbaf186` (last four gaps against stable closed (1120, 1124, 1130, 1152): CI results load by themselves, damaged store repairs itself, shared catch-up, update no longer refuses). Used store: tool hooks 0.02 s idle (stable 0.08), 0.04 while tests run (stable 0.10), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.1 to 0.4 s after the result was readable (stable 0.5 to 1.0); first failure 3.9 s in the used worktree, 4.7 in the other, 1.8 after the second upgrade (stable 43.9 and 49.3, after the way back); fixes 1.6 (the first after the switch; stable 10.2), 1.0, 3.4 s (stable 6.9); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.03 s (stable 0.11), 0 of 46 cut; first failure 3.7 and 2.5 s, 4.3 after the second upgrade (stable 43.7, 73.7); fixes 1.6, 1.5, 6.0 s (stable 12.5, 10.1); told 0.1 to 0.3 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 2 of 13, stable 1 of 11. CI: 
- beta.255, 2026-12-30 03:41Z, `cd67d09146002c60db4092edb2645aa9b73f8d60` (test list no longer lost after quick saves (1165), an edit no longer withdraws all saved results of its worktree (1151, 1159), writer settings of stable, plain status under load (1163), start race of the store version (1164)). Used store: tool hooks 0.02 s idle (stable 0.08), 0.04 while tests run (stable 0.12), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.2 to 0.9 s after the result was readable (stable 0.4 to 0.9); first failure 4.3 s in the used worktree, 3.3 in the other, 1.8 after the second upgrade (stable 42.3 and 49.4, after the way back); fixes 1.7 (the first after the switch; stable 9.8), 0.7, 3.4 s (stable 6.9); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.03 s (stable 0.16), 0 of 46 cut; first failure 5.3 and 3.0 s, 5.6 after the second upgrade (stable 65.3, 110.9); fixes 2.9, 1.5, 1.9 s (stable 20.8, 15.8); told 0.1 to 0.2 s after readable (stable 0.2 to 0.4). "Not confirmed" (row 669): 1 of 13, stable 1 of 11. CI: 
- beta.256, 2026-12-30 08:26Z, `6872ed569a35401136ea70aa7b2df8f0a7df68f5` (browser tests on remote keep results (1160), update while sessions work (1161, 1168), OpenCode plugin (1181), no tests without install (1172), Ctrl-C (1171), Vitest setup failure (1177), subagent worktree (1179), status answers (1174, 1175, 1184), ci select glob (1185), computed pytest_plugins (1178), one finished run no longer rebuilds all worktrees (1186), only real changes written (1183), faster first start on a large store (1188 A, B), handover of a late CLI (1189)). Used store: tool hooks 0.05 s idle (stable 0.13), 0.12 while tests run (stable 0.20), 1 of 46 cut (stable 0 of 37); every failure and fix told once, 0.4 to 1.3 s after the result was readable (stable 0.6 to 1.4); first failure 6.8 s in the used worktree, 6.0 in the other, 3.6 after the second upgrade (stable 91.3 and 102.0, after the way back); fixes 2.0 (the first after the switch; stable 26.0), 1.3, 7.2 s (stable 10.5); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.10), 0 of 46 cut; first failure 3.9 and 1.3 s, 4.8 after the second upgrade (stable 74.8, 48.0); fixes 1.9, 1.2, 7.2 s (stable 20.6, 9.2); told 0.1 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 2 of 22, stable 1 of 11. CI: 
- beta.257, 2026-12-30 13:16Z, `a7b6f6c4a71d4ce9e685c44cec2847d64aaf9c03` (less rewriting when a worktree joins, a commit is made or a remote machine reports, and at in-place rebuilds (1199 part 1), CI imports without a new look (1199 part 2), one lookup below a missing folder (1202), the first pass writes a third to disk (1156), a quiet tool call keeps the news epoch (1203), an answer before the store is recovered (1188 C), stop holds while a session works (1191), runtimeFiles of Vitest (1173), no write for an unchanged first pass (1197), plugins hand over to an installed Rust version (1170 guard)). Used store: tool hooks 0.05 s idle (stable 0.14), 0.09 while tests run (stable 0.20), 0 of 47 cut (stable 1 of 37); every failure and fix told once, 0.4 to 1.5 s after the result was readable (stable 0.7 to 2.7), one after 3.6 s with hook 3; first failure 7.1 s in the used worktree, 7.2 in the other, 3.3 after the second upgrade (stable 114.6 and 106.0, after the way back); fixes 4.8 (the first after the switch; stable 20.6), 1.1, 6.3 s (stable 12.8); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.06 s (stable 0.09), 0 of 46 cut; first failure 7.7 and 3.2 s, 3.7 after the second upgrade (stable 44.1, 103.1); fixes 3.6, 2.5, 2.1 s (stable 11.7, 10.9); told 0.1 to 0.3 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 1 of 22, stable 1 of 10. CI: 
- beta.258, 2026-12-30 16:07Z, `73af11115a1b99360b21102962241357a57fc5d6` (an edit withdraws only its readers when a machine runs the tests (1211), whole status answers while the store is locked (1207), a restart writes only the complexity rows that differ (1218), new worktrees share one packed history for their first copy (1216), the load check beside stable and the random hunt (1162, 1212)). Used store: tool hooks 0.06 s idle (stable 0.16), 0.29 while tests run (stable 0.20), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.2 to 0.9 s after the result was readable (stable 1.0 to 1.4); first failure 6.8 s in the used worktree, 6.4 in the other, 4.9 after the second upgrade (stable 108.6 and 158.2, after the way back); fixes 2.5 (the first after the switch; stable 27.5), 1.3, 12.6 s (stable 12.6); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.08), 0 of 46 cut; first failure 4.3 and 1.7 s, 2.5 after the second upgrade (stable 53.6, 63.5); fixes 1.7, 1.3, 3.7 s (stable 12.2, 8.6); told 0.1 s after readable (stable 0.1 to 0.2). "Not confirmed" (row 669): 2 of 22, stable 1 of 11. CI: 
- beta.259, 2026-12-30 18:20Z, `0b8c812517922968ee70477a5fe72f5b87d32631` (made-up folder names of tests on a test machine are no inputs (1220), a commit or a new file withdraws only its readers (1214), writes elsewhere no longer end the proof of a worktree (1219), a lint backlog's parts grow by time (1209), a named wait in a second worktree gets a verdict and states without a proof give way (1223), a wait on a source keeps the project whose list a peer wrote (1221, reader part)). Used store: tool hooks 0.08 s idle (stable 0.17), 0.06 while tests run (stable 0.29), 3 of 47 cut (stable 1 of 37); every failure and fix told once, 0.3 to 0.6 s after the result was readable (stable 1.0 to 3.5), one after 3.5 s with hook 3; first failure 8.0 s in the used worktree, 11.3 in the other, 4.9 after the second upgrade (stable 138.6 and 125.4, after the way back); fixes 4.9 (the first after the switch; stable 37.5), 1.4, 9.8 s (stable 14.9); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.03 s (stable 0.11), 0 of 46 cut; first failure 3.1 and 1.6 s, 3.7 after the second upgrade (stable 48.0, 44.4); fixes 1.4, 1.3, 5.6 s (stable 14.1, 11.1); told 0.1 s after readable (stable 0.1 to 0.3). "Not confirmed" (row 669): 2 of 23, stable 1 of 11. CI: 
- beta.268, 2027-01-02 09:16Z, `4dda60178d5971c2a4a24f14cf3bdd29312b2582` (waits answer as soon as the result is stored, with a name, a source or none (1395, 1396, 1405, 1406), no pass beside a broken runner or a test that came back (1407, 1421), a test that lost an import rests (1417), named groups and looks cost less (1401, 1412, 706)); known limits found on its last day: an early pass right after a start (1425, older betas too), very slow single edits with many worktrees (1430, as 267), idle sessions (1429, as 267)
- beta.267, 2027-01-01 18:57Z, `42c5c4bf2f27b14638229819ff1e3c0a6238b37d` (long lists are no longer written anew for each result (1347, 1355), Git is asked less often after an edit (1357, 1376), an edit's own test goes before an ended background run (1384), a look at the tree that a test's own write disturbs goes on (1385), slow or failed Git calls drop no run (1321), waits and messages say sooner and more exactly what they wait for (1333, 1344, 1362, 1388)); known limits found on its last day: a wait for a source file can end early (1405, beta.266 too), a program that writes all the time (1394)
- beta.266, 2027-01-01 04:05Z, `5b3da3f6b427d0b28f6779820acf7e30aec53bc6` (fewer needless looks at the tree and cheaper guard before Git (1325, 1326), saved CI results unpacked less often (1331), idle worktrees plan less (1332), import lists of worktrees at other commits kept (1268), first looks of several worktrees share their counts (1314), one watch less when a run reads one more path (1312), a failing test that writes ignored files is told (1318), folders made with a promise are the test's own (1329), a broken module in a temporary folder no longer costs the result (1337, #393), the next need asks a test machine again (1336), tests only (1323, 1328)). Used store: first failure 6.4 and 2.2 s (stable 52 and 76); fixes 1.0, 1.3, 1.8 s (stable 11.0 and 9.5); told 0.2 to 0.4 s after readable (stable 0.6 to 1.7); per edit, undisturbed pair, process 2.9 s (stable 3.4), with helpers 10.1 (stable 19.0), 57 MB against 62; three worktrees 81 s and 268 s of processor time (stable 127 and 363). Fresh clone: first failure 4.7 and 1.5 s (stable 63 and 77), fixes 2.2, 1.2, 1.4 s (stable 9.0 and 13.9). Full review `reviews/beta-266.md`. Bundles and macOS green; CI: `shared-store.test.ts:138` on Node 22 (known); parity: growth.rs:126 (test fault, repaired on a branch); arm64: first_look.rs:220 (row 1345): counted on four machines, beta.265 failed 35 of 1,000 and beta.266 0 of 1,232, both nearly always with four times too much load)
- beta.265, 2026-12-31 23:05Z, `086b7e19895e4450ca7ebb4d4553e66f570934d2` (coverage and complexity judged only for what changed (1305), one plan of the keys after a run (1220 part B), a cheaper plan (1313 part A), fewer digests and rows (1307, 1204), fewer visits in a look (1306), an edit's run names no number of processes (1310), a folder a remote test makes is its own (1308), recursive listings after an import (1309), a late loss is no timeout (1297), the Git bundle stays open instead of a copy in memory (1295)). Used store, steal up to 29 percent, so processor time per edit and three worktrees at once are not valid: tool hooks 0.03 to 0.07 s (stable 0.07 to 0.14), none of 46 cut (stable none of 37); every failure and fix told once, 0.2 to 0.3 s after the result was readable (stable 0.4 to 1.3); first failure 5.7 s in the used worktree, 2.5 in the other, 2.3 after the second upgrade (stable 68.8 and 93.4); fixes 1.4, 0.7 (taken over), 4.6 s (stable 9.4 and 6.3). Fresh clone: all required steps, cleanup proven; first failure 4.7 and 1.5 s, 7.6 after the second upgrade (stable 77.4 and 121.3); fixes 1.9, 2.4, 2.8 s (stable 27.5 and 12.7); told 0.1 to 0.3 s after readable (stable 0.2 to 0.4). Full review `reviews/beta-265.md`. Bundles green; CI: `observe-runtime.test.ts:228` red on Node 22 only under `squeal ci record` (its evidence hook reads the option once more, reproduced, test repaired on the next line); parity: `status_wait::queue::a_hook_names_queued_files_or_leaves_it_open` (queue.rs:280, known, row 1323's author looks at it); all Rust tests on Linux and macOS green)
- beta.264, 2026-12-31 18:22Z, `640a38bf74d5e4e0b063f48d0ff737083d01e5cd` (a machine connects while something is staged (1294), fewer looks after own runs (1284), folders opened once and a signal instead of short sleeps (1285), one list from Git for a whole remote run (1288), what made a result old (1266), no old result as current while the comparison hangs (1273), a moved Node beside a machine (1275, 1280's pin), a stopped runner told once (1276), no false hint for a runner's configuration (1283)). Used store, steal 13 to 32 percent, so processor time per edit and three worktrees at once are not valid: tool hooks 0.06 to 0.16 s (stable 0.25 to 0.28), none of 47 cut (stable 2 of 37); every failure and fix told once, 0.3 to 1.3 s after the result was readable, the first after 3.5 (stable 1.5 to 3.5); first failure 10.4 s in the used worktree, 5.4 in the other, 5.8 after the second upgrade (stable 179.8 and 176.3); fixes 2.3, 2.7, 13.9 s (stable 48.1 and 21.9); of the first two edits after the second upgrade one waits about eleven seconds, in beta.263 the first. Fresh clone: all required steps, cleanup proven; first failure 4.7 and 2.0 s, 3.3 after the second upgrade (stable 54.5 and 80.8); fixes 2.1, 1.3, 1.2 s (stable 10.4 and 12.3); told 0.1 to 0.2 s after readable (stable 0.2 to 0.3). Full review `reviews/beta-264.md`. Parity and bundles green; CI: `test/daemon/shared-store.test.ts:138` red on Node 22 (time limit, no TypeScript changed); Rust: two red on macOS, `moved_node.rs:230` (padded `wc`, corrected on the line of beta.265) and `update::deleted::stable_daemons_of_deleted_worktrees_and_clones…` (a clone deleted by the test itself, code as in beta.263, row 1080)
- beta.263, 2026-12-31 15:47Z, `58c5fde6b1f253d7059cd965a5023d65a0ab948e` (no look each second while a machine refuses (1282), a status at rest answers from the disk (1264, second part), a wait asks a lost machine (1278), a session hears that a runner stopped (1276), a moved Node ends what its hosts said (1274), a changed name in an ignored folder right after a start (1272), CI passes that read Git's files (1270), stored analysis counts (1271), installer and killed update (1229, 1263), mounts (1220)). Used store, a computer more than twice as slow as for beta.262: tool hooks 0.05 to 0.20 s (stable 0.28 to 0.38), 2 of 47 cut (stable 2 of 37); every failure and fix told once, 0.4 to 1.3 s after the result was readable, the first after 3.8 (stable 1.2 to 4.1); first failure 22.0 s in the used worktree, 11.7 in the other, 14.1 after the second upgrade (stable 160.6 and 137.6, after the way back); fixes 3.5, 1.3 (taken over), 2.8 s (stable 38.9 and 25.9). Cost per edit, one pair, steal 0.4 to 0.5 percent: 12.0 s, with helpers 23.5, 460 MB, 675 rows (stable 6.2, 26.5, 159 MB, 8 rows). Three worktrees at once: last answer 158 s for 471 s of processor time (stable 233 and 596, steal 4.5 percent). Fresh clone: all required steps, cleanup proven; first failure 4.3 and 1.8 s, 3.9 after the second upgrade (stable 46.6 and 57.5); fixes 2.5, 1.3, 4.9 s (stable 12.8 and 10.1); told 0.1 to 0.2 s after readable (stable the same). Full review `reviews/beta-263.md`. CI and parity green at the first attempt; Rust: five tests red, none from a new fault: `told::*_hears_once_that_its_edit_broke_the_vitest_config` (no Vitest in that job), macOS `refused::an_edit_or_a_request…` (fast clock), `moved_node::a_hook_at_rest…` (wrong expectation), corrected on the line of beta.264; macOS `pending_writes::only_a_pass_of_plain_writes…` (pending_writes.rs:135, events of a moved folder in two parts, code as in beta.262)
- beta.262, 2026-12-31 12:22Z, `9f6a0f24238b2f3843f502283be3cb8c8e180a5a` (idle worktrees looked at less often (1220), a new file no longer rewrites every state (1256), CI results taken once (1261), Git settings of the side where a test runs (1263), no result called current while Git fails (1267), a named status beside many changed files and an ended run (1264, first part), waits paced (1255), lint beside constant writes on macOS (1225), every installer test in CI (1260)). Used store, a rented computer that lost 4 to 19 percent of its time: tool hooks 0.02 to 0.05 s (stable 0.09 to 0.15), 1 of 47 cut (stable none of 37); every failure and fix told once, 0.1 to 0.4 s after the result was readable, the first after 3.5 (stable 0.5 to 0.9); first failure 8.9 s in the used worktree, 4.9 in the other, 5.5 after the second upgrade (stable 67.4 and 64.2, after the way back); fixes 3.3, 0.7 (taken over), 2.1 s (stable 9.6 and 8.2). Cost per edit not measured (steal 7 to 19 percent), raw 11.1 and 7.6 s, with helpers 22.3 and 18.1, 361 and 302 MB, 688 and 719 rows (stable 4.4 and 5.3 s, 23.0 and 23.5, 170 and 76 MB, 9 and 10 rows). Many worktrees, same reservation: last answer 96 and 121 s for 307 and 391 s of processor time (stable 172 and 164 s, 441 and 482). Fresh clone: 71 of 71 required steps, cleanup proven; first failure 3.5 and 1.2 s, 3.3 after the second upgrade (stable 38.1 and 50.1); fixes 1.7, 1.0, 4.5 s (stable 10.3 and 6.9); told 0.1 to 0.2 s after readable (stable the same). Full review `reviews/beta-262.md`. CI: Rust, parity, the Node suite, packages and private material all green at the first attempt
- beta.261, 2026-12-31 08:20Z, `4d97584036f4e00d6e7612f576d963989289e6f2` (direct readers of `.git` run again and Git settings keep a machine's pass out (872, 1252), the wait of `status` survives a second listing (1255), alias imports are not taken over wrongly (1244), the installer in any order (1238), a failed listing says why (1254), folder trees with links (1220), a refused session start is tried again (1232), the guard for outside preloads (1248)). Used store, a slow and disturbed computer: tool hooks 0.05 s idle (stable 0.19), 0.06 to 0.11 while tests run (stable 0.19), 1 of 47 cut (stable 1 of 37); every failure and fix told once, 0.4 to 0.7 s after the result was readable, the first after 3.6 (stable 1.1 to 2.2); first failure 9.7 s in the used worktree, 5.1 in the other, 4.5 after the second upgrade (stable 156.3 and 141.0, after the way back); fixes 3.3 (stable 30.5), 2.4, 8.5 s (stable 18.6). Cost per edit not measured (steal 4 to 11 percent), raw 17.1 and 16.7 s, 279 and 411 MB (stable 6.2 and 5.8 s, 104 and 88 MB); beta.260's check had 9.5 and 3.0 s, 435 and 33 MB, and its notes had named only the second round (corrected; row 1261). Fresh clone: every required step passed, cleanup proven; first failure 3.7 and 1.1 s, 3.9 after the second upgrade (stable 48.1 and 43.6); fixes 1.8, 1.0, 1.7 s (stable 7.1, 11.9); told 0.1 s after readable (stable 0.1 to 0.2). CI: green; parity and one macOS Rust group on the second attempt, known tests (a late look, two 12 s limits of `missed_there`)
- beta.260, 2026-12-30 23:18Z, `91d03d17b594a58028c4d8b05e7c2563efad7d98` (a listing leaves shared lists to their writer (1221), worktrees share what an edit leaves to catch-up (1230), a lint call survives writes that do not reach it (1225), made-up names cost no listing (1220), a listing writes only rows that wait (1233), decoded results bounded (1235), one table of key hashes and one list of inputs (1247), tests of `.git` are saved (1021), outside preloads (1248, 1253), the installer beside deleted clones (1224, 1236), Antigravity after a way back (1237)). Used store: tool hooks 0.03 s idle (stable 0.08), 0.05 while tests run (stable 0.16), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.2 to 1.3 s after the result was readable (stable 0.4 to 1.2); first failure 5.9 s in the used worktree, 8.2 in the other, 2.4 after the second upgrade (stable 62.8 and 62.6, after the way back); fixes 1.7 (the first after the switch; stable 15.5), 1.3, 4.9 s (stable 6.7); no saved result: `test-task-env.test.ts`. Fresh clone: every required step passed, cleanup proven; tool hooks 0.07 s (stable 0.16), 0 of 46 cut; first failure 7.5 and 2.9 s, 7.6 after the second upgrade (stable 66.3, 117.5); fixes 3.6, 2.1, 2.6 s (stable 15.7, 20.9); told 0.2 to 0.3 s after readable (stable 0.2 to 0.6). "Not confirmed" (row 669): 2 of 23, stable 1 of 11. CI: 
- beta.128, **withdrawn** 06:06Z: one import from a nested repository or a submodule can cost every test behind it its result, in every worktree and for good (row 880). Published 2026-12-26 05:52Z, `d53ac82f4b5e67ff9cd55bd55b397373a4eb81ed` (rows 767, 785 and 874: a test that imports from a nested repository costs only its own result; a remote result whose created file is not here keeps the news; a warm-up ends beside such tests). Used store: tool hooks 0.04 s idle (stable 0.10), 0.06 while tests run (stable 0.11), 0 of 46 cut (stable 0 of 37); every failure and fix told once, 0.3 to 0.5 s after the result was readable (stable 0.5 to 1.1); first failure 41.4 s in the used worktree, 31.3 in the other, 19.3 after the second upgrade (stable 79.3 and 84.3, after the way back); fixes 5.6 (the first after the switch; stable 13.1), 11.2, 5.9 s (stable 10.9); every file has a saved result. Fresh clone: every required step passed, cleanup proven; tool hooks 0.02 s (stable 0.08), 0 of 46 cut; first failure 36.9 and 24.3 s, 18.3 after the second upgrade (stable 54.2, 77.2); fixes 3.5, 6.5, 3.9 s (stable 13.6, 9.9); told 0.1 to 0.3 s after readable (stable 0.1). "Not confirmed" (row 669): 2 of 12, stable 0 of 8. CI: Linux green at the first try (full suite, Rust, parity, packages, private material); macOS failed as on all recent betas (deferred)
- Beta.59 is not published, 2026-12-24 19:40 Warsaw. Its used-store check (`c1cbddd7f7`): first failure in the used worktree after 119.2 s (beta.56: 264.0), in the other after 29.9 (89.9), a fix there after 3.7 s; but the fix in the used worktree, saved after 40.4 s, was not told in 145 s by any of 30 tool hooks, 22 of them cut at 1.8 s. 36 runs ended in that time (beta.56: 10), the engine is busy throughout, a hook's question gets no answer within 1.5 s, and the rule of row 545 holds a recorded pass back (row 584). Beta.40 failed the same way, so this is the second failure of the same change: it leaves the line and comes back on top of rows 577 and 600, which take work off the engine, if a check with all of them together shows the fix told. Betas 60 to 66 stood on it; their checks were stopped. Betas 60 to 65 are built again on beta.56 without it (all commits apply unchanged), and are checked and published one by one. Row 599 goes with the tool-hook changes that need it (577 step 1, 584 third part).
- beta.55's CI, 2026-12-24 (`b64b942d66`): Node 22 failed `promises.test.ts:198` (its plain Node side runs under CI's own recorder) and `key-format.test.ts:32` (changed recorder lines without a case under `test/keys/validity/cases/`), both from row 590, back with its author; and the timing test `exec-permit.test.ts:256`. Rust on arm64 failed `blocked_and_healthy_two_second_hooks...` (`budget.rs:176`, an Antigravity hook silent after 0.39 s). The last two are for row 558. Betas 55 and 56 wait for the answer on the first two.
- Order, 2026-12-24 15:15 Warsaw: row 590 waits for the human, so what follows is stacked on beta.54 without it: beta.56 = row 589, beta.57 = the speed commits of 559, 560 and 574 (`speed-a.md`), beta.58 = row 577 step 1 and the silent hook of 584 (`speed-b.md`), then the first half of 584. The first candidate of beta.56 (`bd3902c057`, on beta.55) is replaced.
- Group, 2026-12-24 15:25 Warsaw: betas 57 (559, 560, 574), 58 (577 step 1, silent hook of 584) and 59 (first half of 584) share one Cezar check on beta.59, and only 59 is published. 57 must not go out without 59: while a first part is listed, a fix was told late or never (beta.40's failed check, row 584).
- Benchmark of beta.46 against the stable code of the same commit, first part, 2026-12-24 (`load-50`, three pairs, 4 cores at 50% load; `stress`, one Rust leg). `load-50`: no wrong or missed message on either side; broad edit 122 s against 172, `run --all` 73 against 91 s, `status` p95 92 against 292 ms, `start` 159 against 655 ms, idle PSS 202 against 431 MiB, peak 397 against 590; tool-call hook p50 314 against 152 ms. `stress` (six worktrees, 100% load) failed on one thing: the last edit reaches all 500 files in each worktree, 3,000 test files on four busy cores, and no worktree had them all in 300 s (204 of 500 each; the rest was reported as pending, exit 3). All 48 failures and fixes before it were told, none wrong. Stable in the same cell on 21 December had 4 of 500 in five worktrees and 81 in one, and lost its daemons after. Beta.7 on another machine finished two to four worktrees; the machines differ too much to call it slower. Before a stable release: decide what this cell must show, since neither side can pass it as written.
- Benchmark of beta.46, last part, 2026-12-24 (`ref` and `size-l`, three pairs each, correctness PASS, no wrong or missed message). `ref` (500 files): edit to verdict p50 1.6 s against stable's 2.1, hook before a tool 105 ms on both sides, after a tool 285 against 154 ms, `status` p95 72 against 361 ms, `start` 164 against 619 ms, idle PSS 198 against 381 MiB, idle CPU 1.4 against 0.8%. `size-l` (2,000 files): edit to verdict p50 3.8 s against 2.5 (beta.7: 4.0 against 2.3), broad edit 223 against 237 s, hook before a tool 209 against 97 ms, after a tool 609 against 168 ms, idle PSS 335 against 632 MiB, idle CPU 1.2 against 0.6%. So a typical edit and every tool call are still slower in a large repository. Results of all cells: `bench/results/2026-12-24-ts-96a927d469c1-vs-rust-96a927d469c1-default-*`.
- The same benchmark, second part, 2026-12-24 (`wt-3`: three worktrees, 500 test files; two complete rounds each). The third Rust round did not start: the clone never fell below 2% of a core in 60 s (4.5% at the end), row 591. So the cell counts as failed and has no matched table. Medians of the two complete rounds, Rust against stable: idle memory 390 against 1,038 MiB, highest 781 against 1,260 MiB; result of a breaking edit 2.0 against 4.5 s, slowest 8.8 against 16.5 s; a change that touches every file 153 to 172 s against 177 to 194 s; hook before a tool 146 to 180 ms against 105 to 109 ms, after a tool 359 to 392 ms against 156 to 167 ms; idle CPU 3.5% against 2.3%. No error in either.

**Install command corrected, 2026-12-23 08:56Z (found by @7127).** The notes of beta.7 to beta.20 said that
Codex and Antigravity stay on stable, but their command had no tool flag, and then `install.sh` switches every
tool on PATH (`integrations()`): Claude Code, Codex, Antigravity, Pi and OpenCode. Checked with the public
beta.20 in throwaway homes: the old command rewrote the ten Codex adapter files and Antigravity's `hooks.json`;
with `--claude-code` neither changed. After the old command, `squeal update --rollback` put all four tools back
on stable. All 14 notes now give `--claude-code` and carry a dated correction with the way back. The publish
script refuses notes without the flag. The real-repository check always installed with `--claude-code`, so it
never saw this. Not tested: stable tools and the beta in one repository (one store); the notes advise against it.

## Landing beta.5 to beta.8 on main

**Landed 2026-12-23 07:49Z**: `6bd5330f98` (`cand/land-beta-8-r3`), after the human approved it with
row 510 open. [Review](../reviews/land-beta-8.md) round 3 PASS. CI 51275446501, parity 51275446549,
packages 51275446667 passed; Rust 51275446604 passed on Linux and failed on macOS in the three known
timing tests of `status_wait`. The benchmark raw data of the beta.7 candidates
(575 MB) is not on main; it stays in the clone, on the branch `cez/60735288-records`.

**Beta.9 to beta.18 landed 2026-12-23 08:27Z**: `bcc1459b04` (`cand/land-beta-18-r1`). [Review](../reviews/land-beta-18.md)
PASS. CI 51280400127 and packages 51280400162 passed. Parity 51280400104 failed once in row 541 and passed
on attempt 2. Rust 51280400148 passed on Linux and failed on macOS in the same three tests. Next: beta.19 and
beta.20 together.

**Beta.19 and beta.20 landed 2026-12-23 09:01Z**: `9db9c1ef01` (`cand/land-beta-20-r1`).
[Review](../reviews/land-beta-20.md) PASS. CI 51286848980, parity 51286848965, packages 51286848935 and
private material 51286848970 passed. Rust 51286848979 passed on Linux and failed on macOS in two of the
three known tests. Main before it: parity 51286295022 failed once in row 543 and passed on attempt 2; Rust
51286294938 failed on macOS in the known tests and on Linux x64 in row 544.

**Beta.25 to beta.28 landed 2026-12-24 00:15Z**: `3f5d1d751b` (`cand/land-beta.28`).
[Review](../reviews/land-beta-28.md) PASS. CI 51467422672, parity 51467422688 and packages 51467422814 passed, Rust
51467422802 passed on Linux; macOS was still running. The release check's own repairs (`bench/beta-check`) land with
the next betas.

**Beta.21 to beta.24 landed 2026-12-23 20:41Z**: `1a36516da7` (`cand/land-beta.24`).
[Review](../reviews/land-beta-24.md) PASS. CI 51428787415, parity 51428787573, packages 51428787317 and private
material 51428787291 passed; Rust 51428787516 passed on Linux and failed on macOS in the three known
`status_wait` tests.

Promised to @1773 (2026-12-23): `87eefd7607` (032-526) and `46418d50a3` (011-500) land with the
beta line; then archive rows 011-500 and 032-526 together. Reviews: 011-core `wave-161-r3.md`, PASS.

Promised to @9720 (2026-12-23): land 003-51 (`f0e4870203`) and 003-52 (`ccbf16c51c`) with the
beta line, move both rows to archived, then delete the remote branches `fix/381-rust` and
`fix/381-failed-runner`. #381 stays open until the stable release that carries both; close it then.

CI of `dcc085ec50` failed on Linux in four tests, all wrong test assumptions; repaired
in `8b4f4b921b` (`cand/land-beta-8-r2`). There, Node 22 shard 2/6 failed once in
`install-sh-native-stop.test.ts:251` ("Stats timeout": the fake daemon in the
test process answered after the installer's 2 s limit); only the failed jobs were rerun.

`dcc085ec50` (`cand/land-beta-8`) merges the tag into main at `05bd2e938a`,
version 0.1.812, plugins identical to main. [Review](../reviews/land-beta-8.md):
FAIL on one finding, the idle alert that review 9 saw missing once (B2, rows
510 and 514). Decision 73344 accepted it for the beta and excluded main. The
human decides. [Round 2](../reviews/land-beta-8.md#round-2): PASS for the test repair alone.

## 547. A long `squeal run` ends after 30 seconds

`squeal run` and `squeal run --all` ended with "the deadline passed before the daemon answered the request" after 30 s, whatever `--wait` said. Not in beta.21 to beta.24; their notes name it.

Done when: `squeal run --wait` waits as long as it was told, also in a repository with thousands of test files.

## 548. Listing a large repository again takes minutes

An edit during a listing started the runners again, and a remote lane listed one test file per round trip.

Done when: a second edit continues the listing, and a remote lane is asked for 16 test files at once.

## 549. A tool hook reads the whole worktree each time

With 46,000 checks a tool hook used most of its 1.8 s to compare the worktree with the recorded results.

Done when: a hook reuses what the last one read. After a prompt an idle waiter takes over again.

## 550. Every run lists all test files again

The engine dropped all import walks after most runs. It now keeps them until something they depend on changes, and packs them while the worktree is quiet. The first candidate, `5cee533c6b`, failed the used-store check on row 555 and could time out on the first edit after a pause; both are repaired in the published one.

Done when: a run, a pause, a status request or a file saved without a change costs no new listing.

## 551. Remote test batches run one at a time

One remote batch costs 11 to 17 s, and the Rust engine ran one at a time where the stable runs four or five. Scripted peer, 24 files: all results after 3.7 s instead of 15.7 s (12 Vitest and 12 node:test files), 7.4 s instead of 26.7 s (24 node:test files), no change for 24 Vitest files.

First candidate of beta.28 (`d273f67993`): the review found that several remote batches fall back to this machine at once
when the remote machine is lost. Repair in work.

Done when: on a remote machine several batches of one worktree run at once, up to `runner.tierSize`, and an edit starts beside them. Local worktrees keep one batch per lane until row 556.

## 552. Judging coverage reads every record again

With 2,500 test files and 570 modules, one judgement after a batch of 4 tests takes 26 to 44 s of CPU, mostly to decode the same records again. A first try let the judgement rest between batches (460 instead of 995 CPU seconds over 44 batches, one run each). [Review](../reviews/beta-26.md) round 1 failed it: during the rest `squeal code` showed an old pass as current. Dropped.

Second try (`c9ab06aa4e`, beta.27 candidate `707d116b10`): facts per record stay in memory, checked by key and time
on every pass, dropped when the worktree is quiet. Same harness: 0.41 s after an edit, 0.29 s without one. 12,000 random
judgements left the same rows as a full one.

Done when: one judgement costs what changed since the last one. No reader ever sees an older verdict than today without a reason.

## 553. A remote edit is not cut to its own tests

The lane answered which tests an edit reached, and the engine dropped the answer. All 92 files of one edit were urgent, in some 23 batches, and the next save waited behind them.

Done when: with remote runners the edited test, its namesake and the closest tests run first; the rest is catch-up, as on the local host.

## 554. Publishing an inventory costs the size of the repository

With 2,500 files and 570 modules a publication cost the engine about 190 ms and the store writer about 170 ms, also when nothing had changed. Now 16 to 20 ms and 5 ms; after an edit of one test 11 to 13 ms and 16 to 18 ms. Left: two worktrees that publish in turn take over each other's lists (about 80 ms), and results that add reads classify everything again. Note of the review: the journal's kept connection trusts `data_version`, so a file overwritten in place under a live daemon is seen only at the next full read; write this assumption into the journal NOTES.

Done when: after an edit of one test the daemon writes only what moved.

## 555. A rollback stops when a session reads the store

`install.sh` flushed the stores with no wait after it had stopped the daemons. One hook or `squeal status` that was reading at that moment made it stop with "busy store". Nothing was switched, and a second try worked. All betas since 2026-12-19 have it; the used-store check of beta.24 found it.

Done when: the install script waits up to 5 s for a reader before it flushes the stores.

## 556. The production daemon has no host-wide limit

`service/mod.rs` gives each clone its own slots (CPUs minus one). The pool that clones share exists (`host_pool`), but only tests use it. So two active clones can take twice the CPUs.

Done when: background tests of all clones on one computer share one pool, with `hostSlots` and the ceiling of 75 % of the CPUs, as in the stable. Then local worktrees may run batches side by side too.

## 557. The full status report takes over a minute

On the copy of a used store it took 62 to 90 s, the stable 10 to 14 s (used-store check of beta.24). The cause is not known; profile it first.

Done when: `squeal status --full` takes no longer than the stable on the same store.

## 558. Tests that fail on a busy computer

`host-nice.test.ts` lines 475 and 647 read a file that is still being written; `pi-silence.test.ts:91`; `status_at::live::live_parity_and_stop`; `code_gate::measures_uncached_node_test_and_reports_missing_loader`; `daemon::restart::a_first_scan_is_a_baseline_not_an_edit`. All failed on 2026-12-23 in CI or beside other work, on code they do not test, and passed alone.

Added on 2026-12-24, each failed once: `serve-before-lookup.test.ts:243`; `daemon::budget::blocked_and_healthy_two_second_hooks...` (cause not proven, may be a product gap); `stop_facts::sides::first::guards::the_new_crossing_lookup...`; `results::cutover::real_typescript_store...`; and `run::live::cap::a_read_is_asked_again_until_the_listing_ends` on macOS, which counts exactly three requests where a slow computer makes four.

Also: `test_news::parity::witnesses::only_dirty_witnesses_are_rechecked_until_lineage_breaks` (once on arm64, two checks where it expects one); `a_change_before_the_one_comparison_withholds_the_fix`; `the_old_failure_of_the_finished_run_itself_is_not_told`; `private_to_peer_to_engine` ("hook already gone"); and `install-sh-native-stop.test.ts:285` on Node 22: its fake server closes while the installer connects, so the refusal says `read ECONNRESET` in place of "no socket". The installer refuses in both cases.

`daemon::restart::waiter::contender_cannot_follow_a_prompt_or_reopened_generation` failed once on Linux x64 in beta.33's CI (`waiter.rs:297`, turn 0 where 1 was expected): the hook ran out of its 1.8 seconds. Beta.32 and beta.33 at the same moment beside other work: 39 and 40 passes of 40. In alternating runs beta.33 failed 2 of 25, both in one jump of the load, beta.32 none. `daemon::restart::advice::a_held_stop_status_names_no_hook_remedy_beside_a_live_sibling` failed the same way on arm64 in beta.35's CI. Both go through the test helper `register` (`tests/daemon/restart.rs:270`), which expects a session start to answer within its 1.8 seconds at the first try. Repairing that helper repairs a whole group.

The helper behind that second test (`register` in `tests/daemon/restart.rs`, 21 callers) also failed `a_first_scan_runs_misses_when_the_policy_asks` on arm64 in beta.36's CI. It now asks again when the hook ran out of time and said nothing (`956b00d239`, for the next candidate). With a first answer that is always dropped 53 of 56 tests pass; the three in `restart/notice.rs` need the first start itself and can still fail on a slow runner.

`test/cli/install-sh-removed-worktree.test.ts` (TypeScript) is flaky: the daemon's `logs` folder sometimes appears between its two reads of the store's file list (first seen 2026-12-23).

`hold_exec::admission::daemon_starts_held_and_prunes_a_dead_wrapper_only_once_its_child_exits` failed once on x64 in beta.36's second CI run (`fixture.rs:20`, a wait of 12 s); 12 of 12 passes on this host.

TypeScript, once each in beta.33's two CI runs, on code that differs from beta.32 only in version numbers: `pi-silence.test.ts:91` and `spec-026-slice2-wait.test.ts:77` ("waiting for a lease" was not in the answer yet). The same in beta.35's two CI runs, again on version-only changes: `spec-026-slice2-wait.test.ts` (the same answer) and `serve-before-lookup.test.ts:243` ("the apply turn not met in 60000 ms"; the start had given up on its listing after 10 s). Beta.36 and beta.37 passed both.

In beta.46's and beta.47's CI, Node 22, first shard, once each, with TypeScript that differs from beta.45 only in version numbers: `dormant-listing-host.test.ts:75` (a listing not done in 10 s) and the cleanup of `handover.test.ts:66` (10 s). Each passed on the other two builds. The race of `install-sh-native-stop.test.ts` is repaired in `141380184d` (beta.48): the fake server now closes before it answers.

`endings::claude::private_waiter_trims_a_rekey_then_reselects_for_timeout_seen` failed once in the parity run of `99220e8d91`: the test's own read of the store (`poll_snapshot`) asks again on "busy" (5) but not on "busy while another process recovers the log" (261). `state_poll_only_retries_plain_busy_and_reports_exhaustion` wants it so; the repair has to keep the recovery out of the read, not retry it.

In the CI of the same commit, Node 22, on TypeScript product code equal to beta.47, which passed both: `serve-before-lookup.test.ts:243` again ("dormant listing: none, the deadline of 10000 ms passed", the same limit as in `dormant-listing-host.test.ts:75`), and two cases of `hold-code-wait.test.ts:149,160` (the daemon found the store busy once or twice where none is allowed).

`cli/status-full-failures-in-src` of `cli.parity.test.ts` failed once in beta.50's parity run: both outputs name the load average of the moment (2.57), which changed between the two commands. The comparison should replace that number.

Beta.49's and beta.50's CI, Node 22, once each, on the same TypeScript product code: `status-at-now-daemon.test.ts:150` (beta.49, "not determined" in place of a pass) and `serve-before-lookup.test.ts:243` (beta.50, the 10 s of the dormant listing, the fourth time in eight candidates; this one first).

`service::lifecycle::crash_after_lost_open_preserves_the_debt_not_the_server_pin` failed once beside a full suite (@6524.27, row 569's repair): the daemon started right after the kill exited without a message. 132 more runs with the repair and 132 without it passed; cause unknown.

`process::group::idle_io_uses_only_registered_path_and_falls_back_when_refused` (`squeal-hosts`) failed once on x64 in beta.44's CI: a parallel test's fork held the just written script open, so Linux refused to run it. A fault of the test, repaired in beta.46.

Beta.43's code, 2026-12-24, two CI runs, the second with `--no-fail-fast`: x64 failed `status_wait::pace::a_result_in_the_last_second_settles_the_wait` once and then passed everything; arm64 passed everything and then failed `status_at::live::regressions::cap_wait_times_out_cleanly_during_concurrent_retirement_overlap` (`regressions.rs:339`) once.

Rust, once each on 2026-12-24: `history::waiting::private_during_record` (`waiting.rs:182`, "hook already gone", beta.35, dev-first; seen before in an older candidate; again in beta.65, dev-first, the third time: @6524.37 looks for the cause after row 604) and `registration::evidence::required_groups_request_lookup_misses_not_named_batches_or_unrelated_files` (`evidence.rs:216`, a second start, in the review of row 571; passed alone).

Beta.38 and beta.39, 2026-12-24, once each: `fixture::start::expired_after_prepare_cannot_claim_an_active_registration` (`start.rs:330`: the hook was stopped at 1.85 s, before the step the test names; beta.38, floor-first); `test/cli/install-sh-rust.test.ts:938` (the TypeScript store's socket was not there in time) and `test/cli/status-at-now-daemon.test.ts:150` (a TypeScript daemon had no result yet), both on TypeScript that beta.39 does not change. `registration::faults::publication::a_hook_does_not_wait_for_a_dormant_lane` (`publication.rs:320`, beta.39, floor-first; an answer where none was expected) is a fault of the test (@6524.28): `slow_listing` leaves `y.test.mjs` and the config uncommitted, so the lane is woken at the start, as it should be for a changed worktree, and a late caller gets the true listing. Beta.38 failed 1 of 400, beta.39 0 of 400; with a delay of 2 s both fail 3 of 3, and with the files committed both pass. To do: commit the files in the fixture.

Beta.52 and the merge of beta.46 into main, 2026-12-24, once each: `expired_after_prepare_cannot_claim_an_active_registration` again (`start.rs:330`, stopped at 1.86 s, floor-first; dev-first passed), and `status_at::live::join_pending_does_not_repeat` (`status_at/mod.rs:46`: both answers are equal but for `estimate.seconds`, 2 in Rust and 3 in TypeScript, since each side ran the file itself and measured its own duration).

Beta.54, 2026-12-24, once: `contender_cannot_follow_a_prompt_or_reopened_generation` again (`waiter.rs:297`, turn 0 for 1, Linux x64), as in beta.33. The merge of beta.46 on macOS, once each: `an_owner_that_never_serves_is_named_at_the_deadline` (`leaving_run.rs:113`), `a_busy_successor_is_asked_again_and_never_taken_for_none` (`leaving.rs:115`), `an_expensive_first_refresh_that_moves_still_leaves_a_whole_plain_pass` (`movement.rs:60`) and `a_removed_linked_worktree_is_named_and_retired_with_its_clone` (`removed.rs:173`). Beta.75 on macOS, once: `lifecycle::store::everyone_who_waits_for_a_lock_gets_it_and_a_commit_keeps_it` (SQLite 1550, the temporary folder below `/var` is a link: the test must resolve it first).

Betas 56 and 59, 2026-12-24, once each on Node 22, second shard: `serve-before-lookup.test.ts:183` ("the apply turn not met in 60000 ms"). Both logs say "dormant listing: none, the deadline of 10000 ms passed": the listing hosts start from the sources and took over 10 s beside the shard. Test-only, repaired in `79d0c0512e`, not yet in a published beta.

Beta.60, 2026-12-24, once each: `a_busy_successor_is_asked_again_and_never_taken_for_none` again (`leaving.rs:120`, Linux x64: the test's own stand-in server writes to a client that has hung up) and `absence::first_open_and_end_between_snapshots_invalidates_absence_after_reopen` (`absence/fixture.rs:43`, Linux arm64: the fixture opens the daemon lock again while a parallel test's fork still holds a copy, probably; the cause of `23fb36f786`). Both stop in the test's own helper, not in an assertion on Squeal. Repaired by @6524.35 on `cez/60735288-test-repairs-2` (`0fd5539f71`, `6851d5abf7`, `927d21c88a`, `9a26c388f7`), in beta.61. The fork is confirmed as the cause of the second one. In the product a normal start tries until its deadline, so it is only a little later; a foreground serve and `stop --until-start` without a store try once.

`update::live::both_switches_stop_renamed_node_writers_after_plugin_removal` meets a real fault of the TypeScript daemon, not of the test: the daemon looks whether the store process's lock is free by taking it (`relay-thread.ts`, `lockFree`); a store process that starts at that moment finds it taken and exits without a word (`server.ts`, `lost-lock`), and the next one starts at a later write, 30 s on or more. The daemon writes by itself meanwhile, so no result is wrong. Rust does not have this part; it stays, and the test stays unreliable under load (23 of 51).

`an_owner_that_never_serves_is_named_at_the_deadline` still fails now and then (1 of 12 on a quiet machine): the command prints the general deadline message when its last look is still running at the deadline.

Also found on 2026-12-24: `update::live::both_switches_stop_renamed_node_writers_after_plugin_removal` waits at most 10 s for the TypeScript daemon's store socket (once in 36 runs on plain beta.53). `daemon_starts_held_and_prunes_a_dead_wrapper_only_once_its_child_exits` fails about half the time on Node 22, with and without row 589 (4 of 8 and 5 of 8); whether it is only the test's 12 s limit is being looked at (@6524.25).

Beta.56's CI, 2026-12-24 (`c61abb5c20`): Node 22 (2/6) failed `serve-before-lookup.test.ts:183` ("dormant listing: none, the deadline of 10000 ms passed"), the cause repaired in `79d0c0512e`. The `hold` test is not a Node 22 matter: it fails 3 of 6 on Node 26 too, because the daemon ends at its start with "store.sqlite: database is locked" (@6524.25 looks for the holder and for what a user sees).

Repeated alone by @6524.26, 2026-12-24: `results::cutover::real_typescript_store` fails 1 of 3 on Node 22 at its 15 s deadline, on row 585 and on plain beta.47 alike.

Beta.52's first build, 2026-12-24, once each: `handover.test.ts:66` (setup hook over 10 s, second time) and `serve-before-lookup.test.ts:183` (the dormant listing's 10 s, fifth time in ten candidates).

Beta.53's first build, 2026-12-24, once: `lifecycle::leaving::a_stop_after_the_registration_wins_and_nothing_is_launched` (`leaving.rs:219`, x64: the lifetime lock answered WouldBlock right after the fake owner had ended; probably a child that another test forked at that moment still had the file open). `private_waiter_trims_a_rekey_then_reselects_for_timeout_seen` again (floor-first, SQLITE_BUSY for 250 ms).

`install-sh-removed-worktree.test.ts` (or its `unpruned` twin) leaves native daemons behind when a debug build is there: 32 on one host in 30 minutes, 3 to 4 inotify instances each, until new watchers failed with EMFILE. @6524.25 repairs the test and measures whether a daemon ends when its clone is deleted.

Done when: each named test waits for its event and passes 100 times beside other work.

## 559. A warm edit asks for import walks it already has

Before and after every run the daemon asks the runner again for the walks that carry a folder glob (`import.meta.glob`), some 260 files in Cezar: 3 to 4 s each time. `Part::keep` in `scan/cache.rs` refuses to keep them. Measured on boat.dev with one warm edit per version: run opens after 15.5 s (stable 11.0), result after 23.9 s (stable 14.7).

A second part is in the stable too: Vitest 4 walks the whole import tree once for each test file to say which tests an edit reaches, 8 to 10 s there. A prototype in `related.ts` needs 0.2 s with the same answer for four edits. The human allowed the change on 2026-12-24; it is row 580.

Second part, beta.35 candidate `7fbbeced24` (author's `7176f08251`, @6524.25): the packed import graph of a test with a glob was packed again at every save, and the remote settings were read twice for each queued file. In the daemon's own timers, five warm edits each with 2,471 test files: packing 1,927 to 19 ms and routing 826 to 10 ms per edit. End to end the median result came 0.5 s (unit) and 1.2 s (web) sooner; one of three rounds showed no gain.

Third part, beta.36 candidate `693b1cbce6` (author's `2b00794962`): after a run whose tests had to be keyed again, all keys were made a second time to see that nothing had moved. Now only what a key step reads beside the ledger is compared (`keying/index/stands.rs`). Seven warm edits per arm: completing runs took 1,126 ms per edit instead of 4,459; the edited web test had its result after 13.0 s instead of 14.8, a unit test after 10.3 instead of 10.5 (no clear gain); all work was done after 22.5 and 18.5 s instead of 25.7 and 21.1. A new disk read in the key step needs its comparison there. The first review session (@6524.23, on `b7ede971cd`) was ended by its provider before the report; its last probe showed that `.git` was read once for the comparison and again for each key. `693b1cbce6` reads it once. Round 1 of the review then failed that commit: the files that declared `inputs` select come from a fresh git listing, and a new one that appeared just before the comparison was not seen, so a pass could be saved without it. `0e7a43507c` keeps the listing of the key step and compares it with a new one (about 10 ms); any new or gone name means a full key step.

Done when: an edit and a run ask only for walks that the edit can have changed, also with globs, ignored files and new folders.

What is left of the daemon's own time in a warm edit, one profile on beta.31: 2.3 s before the run and 2.9 s after it, on one thread. Agreed: keep the packed import graph of a walk with a glob, and read the policy once per planning step (one change); do not key a second time when nothing moved (its own change). Not planned yet: key only what changed, write only changed rows, save each file's result when that file ends and not when the run ends.

## 560. The first edit waits minutes in a large repository

After an upgrade, in a new worktree or after a restart the first edit has its result after 110 to 330 s, stable 53 to 92 s. The daemon asks its runners one after another and walks all files again; the stable asks all at once and keys files from the walks any worktree of the clone stored. In one check the stable listed 2,471 files within 14 s of getting the remote machine, the beta needed about 105 s.

Main cause, found on 2026-12-24: after the first listing the engine looks for the first time at the folders its keys need. If one of them belongs to a glob, it starts the runners again and asks for every walk a second time (52 to 96 s in a sandbox). Agreed order, each its own beta: (0) do not list twice; (3) run the edited file first when a start finds many changed files; (1) ask all runners at once; (2) reuse stored walks. (1) is undecided.

Part 0 in a sandbox with 2,471 test files and a used store, three paired starts: the first run began 49, 105 and 76 s earlier, with the same saved results.

Part 2, measured before any code (@6524.25; three paired starts on the beta.35 bundle, recorded walks answered for): the result of an edit about 12 s after the start came after 26, 18 and 17 s instead of 42, 52 and 56 s. The walks of 2,471 test files take 0.84 MB per worktree, in a file beside the store, since every beta refuses a store with an unknown table. Dropped in this form: a stored walk needs a proof that nothing can resolve differently now. Rust cannot see plugins or aliases, so any added, deleted or unnamed changed file must ask everything again. In Cezar the file would have been usable after at most 6 of 95 pulls, merges and checkouts, never in the main checkout (ignored names change every few minutes) and never in a new worktree; only after an upgrade or a pause without changes. A per-file proof needs the adapter to report plugins and aliases, which is a TypeScript change. As a mere hint for what runs first they would save only the run itself (6 to 10 s), because no run may start before the whole listing is published.

Next instead: walk the edited test first, publish its key with all others marked as not listed yet, run it, then list the rest. Estimate: about 30 s sooner. It matters for every new worktree and every return after an idle exit, since with a remote pool the listing starts at the first edit and not at the session start. A throwaway build is measured first (@6524.25).

Measured, three paired starts each, 2,471 test files, remote pool dormant: the edited test's result came after 4.4 s instead of 50.9 s at the median when the edit came 12 s after the start, and after 5.7 s instead of 78.1 s when it came after 3 minutes. The rest of the files is listed 6 to 21 s later in the first case. The gate of 15 s is met.

Built by @6524.25 as `02f1e3848b` (about 390 product lines): an edit's own test files, and the tests named after an edited source, are listed and run first; then everything else as before. Five pairs of the built bundle against beta.36, edit 12 s after the start: the edited test's result after 5.5 s instead of 68.7 s at the median, the rest listed after 67.2 instead of 62.2 s. Until then status, start message, hooks and `squeal checks` say that the revision is not completely listed. Kept strict: `status --wait <edited test>` shows the result at once but gives its verdict only when everything is listed, because a test that imports the edited one can still be unknown. A runner with at most 200 test files is always listed whole.

Done when: the first edit takes no longer than with the stable on the same store.

Open before this goes out again (2026-12-24): in both used-store checks with this change on (beta.59 and the trial `0c0ec328a2`) one ordinary passing test file ran two or three times after the upgrade and never got a saved result (`project-migration/engine.test.ts`, then `external-runner-plugin.test.ts`; at the end its state was "unknown"). beta.56 has this only for the known `test-task-env.test.ts`. The reason is not known; @6524.25 looks for it in the rebuilt state.

The used-store check does not compare like with like here (2026-12-25): the beta's first edit meets the old store with its out-of-date results, the stable's comes later, after the rollback. The beta's second switch is the fairer pair (beta.70: 92 s, stable 107). To do once, outside the queue: stable 0.1.812 on an untouched copy, first edit in the used worktree, beside beta.76.

**Beta.76, first check on the used store (2026-12-25, `8972d01708`).** First failure 113.9 s after the edit in the used worktree (betas 67 to 75: 276 to 351 s; stable later in the same check 104.5 and 107.0 s), 28.6 s in the other, 15.2 s after the second switch (beta.75: 73 s). The 114 s are nearly all the first listing: the edit's tests were queued as soon as the list was there (107 s). Fixes 16.2, 4.6 and 7.3 s (stable 10.6 and 13.0). Each told once. Two lines failed beside the known `test-task-env.test.ts`:

1. `project-migration/engine.test.ts` had no saved result after the 200 s that the check waits. In every beta its first run saves nothing, because it reads files that its key does not hold yet, and the second run saves. In beta.71 to 75 both runs took about 25 s. Here the first run (32 files, started after two quiet minutes) took 151 s beside the out-of-date tests that beta.76 now runs after the edit, and the second still waited when the check stopped. Until then the status said pending, not passed.
2. "Vitest and node:test files are listed" in the second worktree looked before the list was complete; the first result now comes earlier than the list.

Both are limits of the check, and the check is changed (`d000d04054` on `cez/60735288-check-76`): it waits up to 120 s for the list, and up to 600 s for the files selected when it begins to look. That the file gets its saved result is likely, not proven, so this part of the check runs once more on the same commit, and beta.76 is not published before. This is a changed measurement and not a repeat until it passes: if the file has no result after 600 s, it counts as a fault of the beta.

**Beta.76, fresh clone (2026-12-25).** First failure 115 s after the edit (stable 108), 22 s in the second worktree (stable 72; beta.75: 71), 18 s after the second switch (beta.75: 76); fixes 12.6, 11.8 and 3.8 s (stable 10.3 and 14.9); told after 1 to 2 s; hooks 0.03 s (0.09), none of 56 cut. One line failed: `pid-file.testkit.test.ts` in the second worktree had no saved result. Its first run began 0.7 s before the fix edit and was rightly refused, and the status said unknown. Stable starts this file two quiet minutes after the edit; the check looked 37 s after it and did not wait, because the file has no older result that could be shown as stale. The corrected check makes this race each time, as it sends the fix when the list is there. The wait is an old rule (row 321, for remote lanes row 553), the same as the stable's: a test that an edit reaches only through a declared input, and that the runner does not name, waits for two quiet minutes, also when it was running already. Row 559 and 560 did not change it (@6524.25, read in the code); they only start first runs earlier, so a second edit can now hit one. In a small project both beta.75 and beta.76 ran such a test again at once, within 0.4 s, when it could be interrupted. The check now also waits for such files, at most 300 s (`88afb8e8d3` on `cez/60735288-check-76b`), and runs once more on the same commit after the used store.

**Beta.76, second checks (2026-12-25).** Both open lines are settled: `project-migration/engine.test.ts` has its saved result, and so has `pid-file.testkit.test.ts` in the fresh clone, 142 s after the edit that overtook its first run. Published. The run times in the check's list are those of the whole run, not of one file: 132 s with 31 files here, 25 s with 4 in betas 71 to 75.

## 561. The first ignored file in a folder no listing names

A test lists `src/parts/**/*.mjs`. The git-ignored folder `src/parts/out/in/` has no matching file. When the first one appears there, no listing that Squeal watches changes, and the old pass stays current. A test that uses only the names (`Object.keys(import.meta.glob(...))`) is missed also when the folder had a match. If the test itself is edited next, the live Vitest host still has the old list and the wrong pass is saved again. An edit of the module with the glob, or a restart, repairs it; in the stable a restart does not. The stable and all betas have it; found in the [review of row 559](../reviews/row-559.md) (N1).

Row 559 repaired the nearer case, a new ignored file in a folder that is already listed. Before that repair the test ran with the old list of files and the result was saved as current. The stable has that fault too and keeps it: nothing in TypeScript changes.

Two attempts failed, so the change is out of the betas (process.md, 6d). Round 1 (`7d0e14eecc`): a test that writes output below a glob never settled. Round 2 (`9b014e6af1`): both of those cases pass, but a folder that has one matching name still puts all its names into the key. With an ignored `src/parts/out/coverage/anchor.mjs` and a run that writes `coverage/run-*/coverage.json`, three glob readers stay stale for four runs and end unknown; beta.34 is current after one. A next attempt starts there: put only the names that the pattern can match into the new evidence (`matches.rs`, `observed.rs`, `plan.rs`, `views.rs`), and leave beta.31's key parts alone.

Done when: the test runs again with the current list for each of these cases, against a real Vitest, and a tree that Squeal cannot see completely gives unknown, not a pass.

## 562. An idle session can lose the alert for its last edit

At the end of a turn the hook reads the state once (`service/hooks/drive/idle.rs`). If a test run starts during that read, the hook is refused before it notes what the session waits for. When the run then fails, the idle session hears nothing until its next prompt or tool call. Reproduced with a forced overlap on beta.30 and beta.32; not seen in 48 unforced tries. Found in the [review of row 556](../reviews/row-556.md) (N5).

Done when: the end-of-turn hook reads again as the stop hook does (row 556), and a refused end of turn is tried again by its caller. A real-daemon test covers both.

Built (@6524.35, 2026-12-24, `807ca1a85e..44aca83b65`, about 110 product lines). It is not rare in Pi and OpenCode: with an edit written directly before the end of the turn, the base lost the alert in 12 of 12 runs in each; with the repair in 0 of 12. The daemon reads again, at most five times, and the Pi and OpenCode hooks send an unanswered end of turn again, up to seven times over about 32 s; a new prompt, a new run or a shutdown stops that. Claude Code's waiter records a missed end already (row 510).

## 563. A restarted pool thread wakes nobody

When the thread that talks to the shared pool dies and is started again, it forgets whom to wake (`capacity/bridge/lost.rs`). The next run then starts up to 25 ms later than it could. Nothing is lost. Found in the same review (N4).

Done when: the wake survives the restart, with a test.

## 564. A start refused with "unsafe clone layout: .git"

Two starts in a sandbox ended with this message (2026-12-24, a fresh store, clone mode 775, umask 002). Later starts with the same modes worked, and no log was kept. `scratch/mod.rs` raises it for several checks of the `.git` folder: owner, mode, real path, a `commondir` file, or a HEAD that cannot be read.

Done when: the message names the check that failed, and the cause is found or shown to be outside Squeal.

## 565. A runner that stopped answering is asked every second

A Vitest host on a remote machine gave no sign of life for 30 s and was stopped, as intended. After that the engine asked for the list of tests again about every 1.2 s for at least 30 s (`assembly/drive.rs`, `retry_discovery`: a fixed wait of 1 s with no end). Seen once in a sandbox with two open runs and two quick edits.

Done when: the wait grows, the worktree recovers when the runner is back, and `squeal status` names the lost runner.

## 566. The first run in a new worktree is made twice

In the fresh-clone checks of beta.27 and beta.28 the first run was not accepted ("observed runtime inputs grew") and was made again 27 to 40 s later. The first run shows which files a test reads; its result is dropped because the key did not name them.

Answer (2026-12-24, one run per arm on a public sample repository with 2,471 test files): the rule comes from row 032-53. It prevents one real danger: a file appears after the test looked for it, and the pass is then saved as if the file had been there. But it refuses more than that needs, and more than the stable and spec 001 D5 ("its first run neither runs twice"). In a fresh clone 29 of 31 first runs were made again with both versions; in the stable because it cannot prove that a file was absent before the run. Rust lists the folders just before a run, so it can. An edit after which a test reads a new tracked file ran twice in Rust (3 to 15 s later) and once in the stable.

The repair: accept the run and save it under the grown key only if the old inputs did not move, the content or absence of each added file is known from before the start and did not move, the final check on disk covers the added files too, and nothing else in the key changed. Still refused: a file the test rewrote, a listed folder that is ignored or too large to compare, an absence nobody can prove, any edit during the run, a remote run with other hashes. Two commits: files and absence, then folders.

Done when: such a first run gives a saved result if nothing it read has changed since it started, or the reason why that is not safe is written down here.

Where it helps (@6524.26, 2026-12-24): only in a fresh clone with an empty store and tests on this computer. There 30 of 31 first runs were made twice, and the full answer for 31 files came after 559, more than 590 and 553 s; with the change none was made twice and it came after 283, 285 and 244 s (measured before the repair). In a new worktree of a used clone no file ran twice even before, since the inputs that any worktree recorded are in its first key. On a remote machine the first run is not kept: the guest proves before the start only what the key names.

Round 2 (2026-12-24, a Claude Opus reviewer) FAIL on `4925e431c3`, dropped from the betas. The change looks at an added file itself and not at how the run came to it. Three proven ways to a wrong saved pass in a first run: the test loads `dyn/x.json` through a computed `require("./dyn/x")` and `dyn/x.js` is created during the run; `dyn/x.js` is moved away and back during the run (`git stash` does that); a link chain points elsewhere for a moment. The base refuses each of them and ends with the right failure. A repair would also ask that no name in the added file's folder and the folders above it changed since the start, and refuse an added name that is a link. The branch `cez/60735288-once-41` (`d2cfb0705c`) keeps the work.

## 567. A missing import that appears later

Two faults with `observe.runtimeInputs` turned off, both on beta.31 and beta.33, from the [review of row 560](../reviews/row-560.md) (N1, N2). The default setting is on; there the first run repairs the first one.

- A test imports an ignored file that is missing during the first listing. When it appears, Squeal does not follow what it imports. A later change in one of those files leaves an old pass current.
- The configuration goes through an ignored link. When the link gets another target after the configuration was loaded, the listing stops with "stale import graph" and the worktree has no list of files.

Done when: both give what a new daemon gives, with a real Vitest test each.

## 568. An older `squeal stop` waits 30 s for a newer daemon

`squeal stop` of beta.28 against a daemon of the beta.33 code closed the socket and then ended with exit 1 after 30 s: the daemon still held its lock. The daemon's own version stopped it in 0.5 s. Seen twice in a review sandbox; the cause is not known. The installer does not use this command for a switch.

Done when: the cause is known, and an older stop ends as fast as the daemon's own or says why not.

## 569. An alert can be told twice on a busy computer

In the used-store check of beta.29 the same failure came twice, 1.4 s apart. The first hook took 1.802 s, its whole budget. It printed the alert and had no time left for the vote that confirms the delivery (`drive/boundary/reread.rs`: `ROOM`, 300 ms). So the debt stayed and the next hook told it again. Both messages came from the recorded view ("workspace not confirmed"). Beta.29 changes nothing in this path; ten earlier checks had no repeat.

Losing an alert is worse than telling it twice, so the order (print, then confirm) stays.

Done when: the hook starts no output it cannot confirm in time, or the confirmation is finished after the hook's end without a new process. A real-daemon test with a slow vote shows one alert; a test with lost output shows that it is told again.

Built (@6524.27, `2e3ed6b8b4`): the cause was the write, not the vote's way to the daemon (median 3 ms). The write waited behind another worktree's store write, up to 1.3 s, and the daemon dropped the vote when the hook's 1.8 s ended. Now a vote that arrives in time gets 5 s for its write, and a hook with less than 200 ms left prints no news and leaves it to the next hook; Stop and tool refusals have no such reserve. Measured with 47,000 checks: 3 of 249 votes dropped before, 0 of 1,208 after.

Left: a hook killed between print and vote is told again, and so is a write that waits more than 5 s. While a vote waits, the next hook of that session gets Busy and says nothing.

Round 1 (2026-12-24, a Claude Opus reviewer after the other provider's filter stopped the first) FAIL on `5376078fc2`: while a vote waits behind a store write of about 4 s, the Stop of that session runs out of its time and says nothing, also about a failure that was never told; it comes with the next prompt. Before the change the Stop told it. One repair follows: a Stop withdraws a vote of its session that still waits.

## 570. Scratch files of a remote run

Row 526 saves a test that makes and removes its own files in the repository: nothing had the name at the start, and nothing has it at the end. For a run on a remote machine no evidence of the start is taken, so nothing is excused there. This is why `test-task-env.test.ts` never got a saved result in the used-store checks ("inputs changed during 3 runs in a row").

Not in this row: a file that the test leaves behind. The human decided that on 2026-12-24: row 581.

Today's messages cannot prove it: the guest leaves these paths out of its proof, no request lists names, and the sync before a run does not remove what an earlier run left. It needs one optional field each way, about 90 lines of TypeScript on the guest and 60 lines of Rust (estimate, @6524.26). The human allowed it on 2026-12-24.

Done when: such a remote run is saved under the same two conditions, taken on the machine where it ran; a file left behind, a name that stood there before, an edit during the run and a guest without evidence are still refused. The crashed run seen in the same experiment, with 56 s until the next one, is explained.

## 571. Tool hooks are slow while tests run

In the used-store checks (about 46,000 recorded checks) the tool hooks after an edit took 1.15 s at the median in beta.29, 1.80 s in beta.30 and beta.31, where 1.8 s is the limit after which a hook says nothing. The stable takes 0.1 s on the same store. The fix of a test was told 30, 82 and 139 s after its result was saved; stable 12 to 15 s. Nearly all slow hooks fall into the time in which another run of the worktree is active. Other agents loaded the host in beta.30's check, and tests of our own ran beside a part of beta.31's.

Cause, measured by @6524.27 on `0e7a43507c` with 46,949 checks and 87 other worktrees in the store. A hook of worktree a took 0.84 s at the median with no run, 1.10 s with a run of its own, and 1.81 s with a run of another worktree, where 14 of 15 were cut.

- A result that another worktree saves drops this worktree's cached rows. Reading them again takes 0.85 s, and commits come every 0.35 to 0.7 s, so the new image belongs to an epoch that is already gone: once cold, cold until the run ends.
- After any commit the guard makes a cold digest of all rows (480 ms), up to twice per hook, once inside the writer transaction, which holds the store for 400 ms.
- The wait for the engine is only 75 to 85 ms.

Agreed: keep one image per worktree over commits with the list of files each commit touched, and let the guard use it.

In beta.32's used-store check the message about a fixed test was never told: 29 hooks after the result was saved, over 138 s, 11 of them cut and the others silent after 0.6 to 1.7 s. In the same phase it was told at hook 5 to 9 in beta.24 to beta.29, at hook 14 in beta.30 and at hook 26 in beta.31. Reading of the code, being confirmed by @6524.27: a commit lands during the read, the read counts as moved, no time is left for another one, and the hook says nothing. Beta.32 is published with this named, since every beta from 24 on has it. The acceptance therefore also counts how many hooks and seconds pass until a saved result is told while another worktree's run publishes; a commit that touches only other worktrees must not make this worktree's read count as moved.

Done when: what a hook reads depends on what changed since the last one, and the answer is the same as that of a full read.

## 572. A file that comes and goes during a run

Found while row 566 was repaired, on the rule that every beta has. The key of a test holds a name as absent. The file is created during the run, the test reads it, and it is removed before the run ends, all between two looks of the daemon: the pass is saved. The same when a folder above an input is renamed away, another one takes its place and the first comes back. A file that is changed in place and put back is refused. Not checked in the stable.

Done when: both runs are refused, with the same launch evidence as in row 566, also for the names that the key had before; a remote run is judged by the evidence of its own machine.

## 573. A file written during a look drops all runs

A test writes a file just while the engine looks at the disk. The look fails with "size changed while hashing", and `assembly/drive.rs` answers every error of a step the same way: it drops all runs, closes the runners and lists everything again, which takes about a minute in a large repository. The runs table then says "crashed", and the reason is written nowhere. Reproduced with a probe on `0e7a43507c`; how often users meet it is not known.

Done when: such a look keeps runs and runners and is made again after a short pause, a limited number of times; and the reason of a dropped run can be read.

## 574. Background runs never finish while manual files are queued

Beta.32's used-store check: a background run ended as "crashed" after 0.3 s and was repeated every 20 s, eight times. Cause (@6524.26): 140 files of a manual check were queued as edit work in the same lane. `Scheduler::preempt` counts them as waiting edits and cancels the background run before it is sent; the start rule ignores them, so the run starts again after the 20 s of quiet that follow a cancel. It repeats until someone runs the manual check. The lines are from row 032-47, so every beta has them; a scheduler test is red on `0e7a43507c`. Earlier checks ended before the 120 s after which background work starts.

Done when: files that Squeal does not start by itself do not count as waiting edits; a real edit still comes first.

Repaired in `60ab20fddb` on 0e7a43507c: one list of what a run may start by itself, used by the start rule, the lane check and both cancel rules. With 7 manual files queued and 3 files left for the background, beta.32 cancelled that run at 120, 140, 160 and 181 s and saved nothing; the repair ran it once at 120.2 s and saved it at 120.5 s. The scheduler test is red on the sources of beta.31 and beta.32.

Beta.34's first candidate `69b936421f` (row 560 part 3) failed the used-store check on this row, 2026-12-24, and is not published. Its order makes files that changed before the start catch-up work, so they went into background runs of 32 files; each was cancelled after about 5 s and repeated about every 28 s. After 200 s 20 files had no result, runs never stopped, and the message about a fixed test was never told (row 571). In beta.33 the same files were an edit's work and finished.

New order, each its own beta with review and checks: 34 row 574; 35 row 571; 36 row 560 part 3; 37 row 559 second part; 38 row 559 third part; 39 row 560, the edited test listed first; then rows 566 and 573. The candidates that exist (`69b936421f`, `7fbbeced24`, `0e7a43507c`, `9b9781addf`) are rebased; their reviews are repeated only for the rebased ranges.

## 575. Status says that queued files are not queued

While the daemon runs, status and hooks read the queue from the store, and the queue is written there only when the daemon stops. After an edit they say "Squeal has not queued them" about manual files, and "nothing queued them" about files left for the background, though both are queued. After a restart the text is right. Found by @6524.26 beside row 574.

Done when: status and hooks tell the queue as the running daemon has it.

Built (@6524.26, `8ce763eb9f`): `squeal status` asks the running daemon for its queue in the one bounded read it already makes. The answer holds keys, at most 1 MB; a larger queue is sent as "not told", never cut. Without an answer, or with one for another revision, the text says that a run may already be queued, and JSON has `queueUnknown`. `status --wait` without a path now waits for queued background files, as TypeScript does; files of an on-request group hold no wait. The harness settle waits in `bench/` read these counts, which were 0 with a Rust daemon before.

Left: `squeal retry` and `why` read the queue from the store alone, and a daemon that does not answer in 750 ms is shown as not running. `run --all` met "daemon refused the request (Unavailable)" in 7 of 37 test runs on the base and 6 of 36 with this change; cause not proven.

## 576. A failure is never told after a lost vote

A hook printed "recovered" at 1,807 ms, just as its 1.8 s ran out. Its vote (the record that this session was told) never reached the store. The next failure of the same check then looked already told, and no hook reported it in 30 hooks. Seen once in 10 tries by @6524.27 on row 571's test bed. Not a change of row 571.

Done when: a failure that comes after a proven pass is told, also when the "recovered" before it was never confirmed; a failure without a pass between is still told once.

Cause (@6524.27, `a89fe1b33c`): the hook prints and votes under one deadline, so a hook that prints at 1.8 s has no time left to vote, and the daemon refuses a late vote. The check then stays at "failure told", and the next failure with the same error is dropped. Now a told failure is new when the store has a pass of that check after the time of telling. Beta.33 has the same fault. A failure, a pass and the same failure with no hook between are now told once; TypeScript stays silent there.

Left: when a printed failure misses its vote and the check then passes, no "recovered" is told.

## 577. A tool call takes 0.7 s in a large repository with nothing running

In beta.35's used-store check (46,000 recorded checks, 2,471 test files) a tool hook took 0.59, 0.76 and 0.77 s (min, median, max of 7) with no run active, and 1.23 s at the median beside another worktree's run, where 6 of 21 were cut at 1.8 s. Stable takes 0.09 s in the same check. Row 571 removed the repeated reads after another worktree's commit; @6524.27 measured there that about 0.5 s of a hook does not depend on what changed. The user waits that long at every tool call.

Done when: in the used-store check a tool hook with nothing to tell and no run active takes 0.2 s or less at the median, no hook is cut beside one other run, and every message still has the proofs it has today.

Step 1 (@6524.27, 2026-12-24, `28851a6242`): with 46,949 checks on a test machine a hook took 497 ms, about 245 of it for the read of all recorded checks. That read was thrown away by the small write each hook ends with. Now it is kept over a write that touched consumer rows only, and used when the consumer's own rows and the engine's evidence are the same: 263 ms with nothing changed, 241 after an edit and its run. Beside a run and beside another worktree's edits nothing is gained yet.

Next steps, each alone: (a) one look at the disk instead of two, about 70 ms; (b) keep the read also over another worktree's writes; (c) a cheaper look, 55 ms for 4,949 files. To measure: the daemon drops its kept reads 30 s after the last write, and agents often think longer than that.

Measured in full and decided, 2026-12-24 (@6524.27, generated store with 46,949 checks, on `e4118b7703`; median and slowest tenth of one tool hook in ms): nothing changed 187 and 222 (stable 119 and 142); first hook after 5 minutes about 1,250 (121); full test run here 161 and 514 (410 and 1,059); an edit every 5 s 328 and 372 (80 and 116); an edit every 0.7 s 1,179 and 1,457 (110 and 328). A hook reads and compares all checks whenever its kept picture is gone: after most commits here, after 30 s without a write, and after the engine's full check. Stable keeps no picture; it reads by index only the checks it could tell. A throwaway version that does the same took 18 to 29 ms at the median. Decision, coordinator: build that, silent path and limited read in one beta, up to about 600 lines; the unshipped step `faf7dd0a6f` is dropped. First the question what else finds an edit that the file watch missed, once a silent hook does not look at the disk.

Repaired after the first review round (2026-12-24): `d029723acc` writes the daemon's log lines after the answer, `eb9dc3a2b1` adds a test for each of three guards that no test held. Later, not now: the store already moves a random mark at each write and the guard compares it, so the extra comparison in `cache.rs` (`with_others`, two table scans per look of a hook with news) can go.

## 578. `run --all` is refused by a daemon that is not available

The test `settings_that_no_longer_load_end_an_older_clean_checkpoint` ended with "daemon refused the request (Unavailable)" in 7 of 37 runs on the base and 6 of 36 with row 575 (@6524.26). The likely cause is a run that meets a daemon that is still stopping; it is not proven.

Cause (@6524.26, 2026-12-24): the first request of `run` meets a daemon whose work on this worktree has just ended. A user can meet it: `squeal stop` and 0 to 60 ms later `squeal run --all`, 50 times, ended 29 times without a verdict ("Unavailable" 12, "invalid data" 15, "No such file or directory" 2). By reading, a daemon that ends after ten idle minutes can do the same. A second race belongs to it: a start that looks at the socket file while the old daemon removes it sees zero links and stops with "unsafe clone layout" (3 of 60 test runs on the base).

Done when: the cause is proven. If a user can meet it, the command waits for or starts the next daemon within its normal start limit; a daemon that cannot serve gives its reason.

## Answers of the human, 2026-12-24

- A Claude Opus reviewer may finish a review when the other provider's safety filter stops it, only in that case. First used for row 566.
- `src/runners/vitest/related.ts` may be changed (row 580). In general: shared TypeScript may be changed, but not the parts that Rust has replaced. A speed-up of the current stable by the same change is welcome as long as it does not distract; no time goes into making a shared change work in only one of the two.
- The remote machine's part of row 570 may be written in TypeScript.
- A test that leaves its file behind gets one extra run with the file in place (row 581).
- Related betas may share one check of the built package, on the conditions in `docs/process.md`, step 6d. First used for betas 38 to 40 (all three: results sooner after an edit); only beta.40 is published.

## 579. The last look before a result is saved can still drop all runs

Row 573 repeats a look when a file is written during it. The last look inside `finish_after` (`run.rs`) does not go through that path: a run's input written at that moment still drops all runs and runners. Found by reading (@6524.25), not reproduced; no wrong result can come from it.

Done when: a test that writes an input at that moment loses no run.

## 580. Which tests an edit reaches is found in seconds

Vitest 4 walks the import tree once for each test file to say which tests an edit reaches: 6 to 10 s after every edit with 2,471 test files. A prototype needed 0.2 s with the same answer for four edits.

Done when: one walk serves all test files, the answer equals Vitest's own for source, test, setup and config edits, cycles, deleted files, `import.meta.glob`, dynamic imports and workspaces with different aliases, in every supported Vitest version, and the original walk stays as the fallback.

Built by @6524.25 as `b19e77893c`. Sixty files spread over a public repository with 2,300 Vitest test files (Vitest 4.1.10): the same answer as Vitest's own walk for all 60, 176 ms at the median and 334 ms at most, before 6,795 and 11,766 ms. Two files edited together in a daemon of beta.42, three times each, one round: the walk 0.1 s instead of 10 s, edit to result 3.9 to 8.7 s instead of 15.7 to 35.3 s (an order of size only). Since row 559 a local edit of one file no longer needs this walk; every edit on a remote machine, some edits of several files and every edit in the stable do. Not covered: for a deleted file, and while a test file has a syntax error, the import closure still runs once per test file.

## 581. A test that leaves its file in the repository

Row 526 saves a test that removes its own files. One that leaves a file is refused: measured on 2026-12-24, five runs in 129 s and no result, where the stable saves the first pass. The human chose one extra run with the file in place.

Done when: if the second run passes, the result is saved with the file as an input and goes stale when the file changes; if it fails, that failure is the result; a test that leaves a new random name each time stops after the extra run and the user is told why. The stable's rule that excuses an ignored file from before the run is not copied.

Decided on the way (2026-12-24): when the extra run leaves other content than it found, nothing is saved and the reason names the file, since the pass was proved for the old content. A file from before Squeal's first run that the test writes again with the same bytes follows the same rule and stays an input.

Decision, coordinator, 2026-12-24: dropped from the betas after two failed review rounds. The extra run itself works; what fails is the proof that the file's content was the test's own. To give that proof, the recorder read files again and wrapped promises inside every recorded test, and this changed what tests see: a wrong pass, a used-up mock, a changed access time. The review's seven points say what a new attempt must cover. The simplest one reads no bytes in the test's process at all and gives such a test no saved result when the proof is missing. Until then such a test runs again after each edit that reaches it, as in every beta before.

## 582. A test that changes its own input runs without end

Measured on beta.42 with real Vitest (@6524.26): a test that writes new content into an ignored file on every run and reads it back was run 9 times in a few seconds and would go on. Each run makes a new key, and the limit of three runs counts per key.

Done when: the limit counts per test file as long as only the run itself changes the inputs, an edit from outside starts the count again, and status names the file and the reason.

Built by @6524.26 as `915b2da4c0`: refused runs in a row count per test file, over the keys. The count ends after 3 when the run itself reports the write or git ignores the file, after 10 when nothing proves whose change it was. With a real daemon: 5 runs, then status names the file and `squeal retry`. Not covered: two tests that each write a file the other reads. The TypeScript stable has the same loop when a child process writes the file (136 runs in 25 s, `src/core/scheduler/ledger.ts:706`); not changed there.

Review round 1 (@6524.32) found a blocker in `915b2da4c0`: at the tenth refusal the limit also applies when an imported module changed in the same run, so a real edit at that moment never runs. In repair.

## 583. No result at all when a setting leaves out a test file

Measured on beta.42 (@6524.25) in a repository with two test files: with `"vitest": {"exclude": ["test/b.test.js"]}` in `squeal.config.json` the daemon never stores a result for any file. `status --wait` ends with "the daemon has not stored its pass over the latest edits", and the log repeats "host omitted test files". Without the setting the same edit is answered in 1.8 s. By reading: the Vitest adapter counts a file left out by the setting as omitted, and the engine refuses every list with an omitted file. Typecheck test files may do the same.

Done when: files left out by a setting do not stop the others, status says which files are left out and why, a list that is really incomplete is still refused, and typecheck test files are tried.

Built by @6524.25 as `0ab6985220` on beta.43, to be put on beta.45: the runner now also says why it left a file out, by the setting or because it is a typecheck file; a list is refused only while it lacks a file that no reason explains. Typecheck files had the same fault. `squeal status <excluded file>` says, as the stable does, that Squeal does not run it.

On beta.47 it is `8e69aceed2` (the same patch as `4cbe289550`), built as beta.49. Suites of engine, scheduler, store, daemon and hooks pass; `store_and_engine` and `status_wait` on Node 26 and 22.

## 584. A pass is not told while other tests still run

Beta.40's used-store check, 2026-12-24 (`86b3071334`): the edited test failed and that was told; its fix was saved as a pass 28 s after the edit, and 30 tool hooks in the next 145 s did not tell it. Ten were cut at 1.8 s, twenty answered in time and were empty. The session's view in the store stayed `fail`. Three to five runs of the rest of that edit were open at any moment, in beta.37 one or two; there the pass was told on the fourth hook. Beta.40 is not published for this reason, and betas 38 and 39 are checked alone.

By reading (@6524.28): when the engine does not answer within the hook's short first timeout, the hook speaks as `Mode::Unanswered`, and `Scope::Failures` (`delivery/scope.rs`) then holds back a FAIL -> PASS. A second path refuses a proof that another run's completion has moved, and the bounded second read can give up. Both exist before beta.40. Which one explains the check is being reproduced.

First half proven (@6524.28), worktree B of the same check: the fix had its result 3.9 s after the edit and was told after 94.6 s (beta.37: 18.7 and 34 s). While the rest of the test files is still being listed (`afd2239ff3`, only in beta.40), the whole-worktree proof says no, so each hook asks, runs out of its first 0.3 s and holds the pass back. With a held second project 5 of 5 hooks were silent in 313 to 315 ms; the first hook after its release told the pass once. 

Second half reproduced (@6524.28), worktree A: a store with 45,627 recorded checks and 24 short completions; 23 of 24 hooks of beta.40 refused without text. `Handle::compare` sees that the whole evidence has changed when any other run ends, and a first read of 0.55 to 1.34 s leaves no time for a second one. Open runs alone do no harm (small store: 24 of 24 told). The code is the same in beta.37, which has fewer completions per edit.

Both halves have one cause: a message about one test needs a proof of the whole worktree. Repair by @6524.27: the proof covers what the message says.

Second half repaired in `f1193b6d16` (@6524.27), planned for beta.48: the last look asks for the policy, the revision, the engine and the files that the message names; a file that moved is left out and stays news for the next hook. With 45,627 checks and 24 runs that end during the read, 24 of 24 hooks told the fix (before 0 of 24), median 614 to 856 ms in the three forced cases. The first half (the first part of a listing stands) is built on `2336ae995f`, which has the changes of betas 38 to 41 on top.

Review round 1 found that a line that counts other files ("2 of 4 test files are current") could be wrong; repaired in `9de3cb0de2`: such a line needs the proof of all files in the last snapshot, otherwise the news goes out without it and the line stays owed. Six of 22 older reread tests had failed once on the first run of the reviewer's sandbox; on a quiet one every test passed 10 of 10 on both commits. `another_turn_ends_the_start_even_when_the_evidence_moved` (three Git calls in place of six) and `a_hook_without_time_for_its_vote_leaves_the_news_to_the_next` judge the machine's speed: with a delay they fail the same way on the base. Their repair is a separate test commit. A hook with nothing to tell that ends in silence: `ce674ff00f`, suites green, in review.

Done when: the cause is proven by a focused test, a fix is told within a few tool calls while many short runs end, no pass is told that is not current, and the used-store check passes.

The whole used-store check of `86b3071334`, 2026-12-24, FAIL: the pass in worktree A never told; two files without a saved result (`test-task-env.test.ts`, row 570, and once `project-migration/engine.test.ts`); in worktree B only the first part was listed when the check looked, as this change means it. Results: first failures 123.5, 32.0 and 18.5 s, fixes 28.2, 3.9 and 27.2 s (beta.37: 275.0, 82.4 and 75.1; 36.1, 18.7 and 19.9; stable in this check 62.9 and 102.7, 10.9 and 19.4). Told 28.6, 3.0 and 36.5 s after the failures and never, 90.7 and 24.8 s after the fixes (stable 11.6 to 13.5). Tool hooks 0.61 s with no run and 1.59 s beside one, 17 of 86 cut (beta.37 0.84 and 1.15 s, 9 of 59). So the results come much sooner and the messages later: betas 38 to 41 wait for this repair, and rows 580, 542, 578, 579 and 582 go out before them, on beta.37.

Measured by @6524.27 on 2026-12-24, all three parts together (`2336ae995f` against `ad3305cdfd`), release builds, a store of 46,949 checks, two pooled runs of each, median and 90% of the tool-call hooks: tests running here and in another worktree 731 to 662 ms and 1299 to 1233 ms (48 hooks each); only the other worktree running 497 to 497 ms and 888 to 1214 ms (33 each); waiting for news after an edit 507 to 534 ms and 629 to 832 ms (31 each). None of the 224 hooks was cut at 1.8 s. All 32 items of news were told in both, after a median of 1.8 to 1.4 s and 2.1 to 2.1 s. The three parts do not make hooks faster. The slower tenth beside another worktree came in both later runs and is neither proven nor explained: compare it in the release check of the beta that carries them.

Seen again after the second half's repair: beta.56's used-store check, 2026-12-24 18:44 Warsaw, worktree A. The fix had its result after 27.2 s and was told once, 111.5 s later, by the 23rd tool hook. Of the 22 hooks before it 7 were cut at 1.8 s; 15 answered in 0.42 to 1.79 s and were empty, while runs 21 to 28 ended one after another. In the checks of betas 51 to 54 the fourth hook told it (20 to 21 s). Beta.56 changes nothing in hooks or delivery, so the case is older and rare. Not blocking: told once, late. @6524.27 looks for the cause, and for whether row 577's narrow read ends it.

Cause by reading the files, with a red test (@6524.27, 2026-12-24): not the repaired race but the older rule of row 545. When the engine does not answer a tool hook in time, the hook tells recorded failures only, because a recorded pass can be older than the last edit (`delivery/scope.rs`, `Scope::Failures`). While the engine stays busy, every hook takes that path. Row 577 keeps the rule. Beta.59 softens it: such a hook asks a second time until 0.3 s before its limit. Decided: 577 also writes the hook's reason to the daemon's trace, and the used-store checks from beta.59 on show whether the case is left. Open option: the hook proves a held-back fix itself, comparing time, size and inode of the test's recorded inputs with the key's; it would not see a new file that changes an import, and it is open whether the recorded file times can be newer than the key.

## 585. A test that changes its own input waits longer each time

Row 582 ended such a test after 3 or 10 refused runs. Its two review rounds found four real edits that were never run, each made during the run that was the last one. Any rule that ends a test for good has that hole, so 582 is dropped and this row never ends a test.

Done when: after three refused runs in a row the next run waits 30 s, then twice as long each time, at most 10 minutes; a known edit (an input while no run is open, known code or configuration at any time) runs at once, and so do `squeal retry` and `squeal run`; an edit that cannot be told apart runs after the pause at the latest; status names the file, the input and the next run, and `status --wait` ends with that. The probes of 582's reviews pass as "late, never lost".

Contract, 2026-12-24: a request that names the test (`status --wait <file>`, `squeal run <file>`, `squeal retry`) runs a resting file at once. A manual group or a commit group does not start by itself after the rest; status then says to ask again and promises no time.

Measured by @6524.26, 2026-12-24, ten minutes side by side in one sandbox, a Vitest test that rewrites a file it reads: beta.47 1,426 runs and still about 125 a minute, this row 7 runs.

## 586. `status --at` can refuse a lock file that is just being closed

`squeal status --at <commit> --run` can end with exit 3 and "unsafe store path .../checkouts.lock-journal" while another Squeal process closes the same lock file. In the tests of `status_at::live`: 1 of 4 group runs with row 583, 2 of 4 on `683757161c`. Beta.6 has it too. By the message, not traced: the journal vanishes between two looks.

Done when: the cause is traced, a test forces the moment, a journal that vanished is not an error, and a symlink is still refused.

Traced and repaired by @6524.25 in `8a5cb3a679` on beta.47: every call that takes the lock makes and unlinks a journal; the check looked twice and refused the same file without a link both times. Such a file now counts as absent; different ones in a row get up to five looks, 1 ms apart. The check has never looked at the owner.

## 587. A remote runner's list can miss a file and nobody notices

Found in the review of row 583 (N2, [row-583.md](../reviews/row-583.md)): the host on the remote machine reports how many test files its list left out, but the engine never reads that number for a remote list (`host/routed.rs:63,92`; `Host::omitted()` stays 0). In a probe with a changed frame the local list with an unexplained missing file was refused and the remote one accepted, so the missing test was not shown. The base has it too. When a real Vitest leaves a file out without a reason is not known.

N1 of the same review: when `vitest.exclude` matches every test file, `status --wait <file>` waits to its deadline and says "unlisted" in place of "Squeal does not run it".

Done when: a remote list with an unexplained missing file is refused like a local one, a list whose missing files all have a reason is accepted on both, and N1 answers at once.

## 588. A remote run is refused when our own work touched the tree

Row 570 kept the names of the paths that our own processes wrote on the remote machine, in logs that later processes removed. Its second review round showed a run that missed such a removal and saved a false failure (2 of 24 runs without aiming at the gap), so 570 is dropped.

This row uses no names and no logs: each of our own writers (sync, invalidate, files from git, the clean-up of an exec, install, setup) leaves a new random value in one small file of the tree before and after its work and marks that it is at work. A run compares the value at its start and end; a new value or a writer at work means that all paths stay inputs, refused as today.

Limits named by the reviewer (@6524.31): two writers must not read and raise a number, a change could be lost; an exec command or an install can outlive its host, so the tree's `dirty` mark counts as a writer at work; any synced edit refuses every open run with scratch files. Before building, count how often that overlap happens in a normal session: if long tests would rarely be saved, the row is not worth it.

Done when: that count is known, and either the row is dropped or round 1 and round 2 probes of row 570 are refused and the ordinary case is saved, on both Nodes.

Counted by @6524.26, 2026-12-24: twelve simulated sessions of 15 minutes (real daemon and runner host behind a fake ssh, one edit a minute on average). Remote runs with one of our syncs inside, refused: tests of 5 s 2 of 62, 30 s 15 of 47, 120 s 13 of 21. Every write seen was the sync of an edited file. The edit pattern is assumed, and the 120 s numbers are small.

Decision, coordinator, 2026-12-24: on hold. In the release check's repository one file of 2,471 ends without a saved result, and the longest tests, which cost most to repeat, would profit least. Take it up when a user's repository has many remote tests that leave files.

## 589. A deleted clone keeps its daemon, and a new clone at the same path does not work

Found by @6524.25 on 2026-12-24 while looking for the origin of leftover test processes. After the whole clone is deleted, stable 0.1.812 ends within 10 s; the native daemon stays (32 of them lived up to 30 minutes on one host, with 3 to 4 inotify instances each). A new clone at the same path then does not work: `squeal start` says "alive", `status` says "store schema 0 is older than supported 1", exit 3. All betas have it.

Measured by the same worker in a sandbox: 0.1.812 looks every 5 s for the root and the store file's device and inode. With nothing at the path the native daemon still ran after 6 minutes, with one inotify instance and about 3% of a CPU. It ends after 30 minutes (3 of 3), the limit for an unhealthy worktree. With a new clone at the path it ended 58 and 68 s after the deletion; `squeal stop` and `squeal start` help at once.

Done when: a daemon whose clone is gone or replaced ends by itself within about 10 s, releases its watchers, its own waits and its lease (a hook waiter that is a process of its own may end at its usual limit of 20 s, silently), and writes and deletes nothing in the new clone; `start`, a hook and `run` in the new clone get a working daemon without the user's help, also within those 10 s, and `status`, which only reads, answers as in a clone at a path that never had one; a clone that is only briefly unreadable, an update, a rollback, `remove` and `git worktree remove` of a linked tree end nothing; an idle daemon costs no more CPU than before.

## 590. A forgotten `await` on a failed file call is saved as a pass

Found by @6524.31 in the second review of row 581, on its base `e678d3fdf3`: the recorder looks at the promise of `fs.promises.open` and `mkdtemp` with `result.then?.(…, …)` (`src/runners/observe/fs.cjs:211` and `:247`) and hands the original to the test. That marks a rejection as handled, so a test that forgets `await` on such a call, and whose call fails, is saved as a pass. Without Squeal, Vitest reports the unhandled rejection and fails. Stable 0.1.812 has the same two places. The file is shared code, so the repair reaches both.

Done when: for both calls, on both Nodes, in Vitest and Jest, a rejection that the test does not handle is reported once, as without Squeal; one that it handles is not reported; the value, the kind of promise and the order in which handlers run stay as without the recorder as far as a test can see; a check goes over every other place in the recorder and the runner that looks at a promise of the test.

Built by @6524.26 as `300ca19e58`. The same handler sat in four files: `observe/fs.cjs`, `node-test/runtime/recorder.cjs` (`mkdtemp`, every node:test run) and the evidence hooks of `squeal ci record` (`evidence-hooks.cjs`, `descriptors.cjs`), so a CI run could also certify such a pass. The caller now gets the promise that `then` returns; Node has no public way to look at a promise without handling it.

Decision, coordinator, 2026-12-24: `RECORDER_VERSION` stays. A wrong pass that is already saved goes away when an input of its test changes. A new version would run every observed test of every user again, and the case is rare; a release drops saved results only when the meaning of a key changed.

Corrected, coordinator, 2026-12-24 15:10 Warsaw: that decision was not the coordinator's to take. The rule of spec 011 (C3, 011-37, decided by the human 2026-10-20) moves a version when a release would store another outcome at the same key, and 011-60 held such a fix back until the next release that re-keys anyway. Measured by @6524.26: a test that does not await a failing `mkdtemp` (node:test and Vitest) or `open` (Vitest) is stored as a pass by the last release and as a failure by `b64b942d66`, at the same key. The rule asks for a raise of `NODE_TEST_ADAPTER_VERSION` (12 to 13) and `RECORDER_VERSION` (7 to 8, in the keys of Vitest and Jest); `VITEST_ADAPTER_VERSION` stays (compared with beta.49). The differing cases are on `cez/60735288-promise-raise`, `5425507147`, without the raise. The human is asked: keep the versions as an exception, raise them, or hold the fix until the next raise. Beta.55 is not published before the answer. `76523475ab` (cases for the changed lines, `promises.test.ts` unrecorded in CI) fits the first choice; it leaves out the differing case and says so.

Decided by the human, 2026-12-24 15:50 Warsaw, on the card "Old results": "Drop them once". Built as `a7da886b55` on `cez/60735288-next-60`: `RECORDER_VERSION` 8, `NODE_TEST_ADAPTER_VERSION` 13 and the version that the Rust CI recorder writes (`squeal-ci`, `record/raw/project.rs`). Every Vitest, Jest and node:test result that an older version saved runs once more. No other change was waiting for such a drop. It goes out alone as beta.60, with the test repairs of row 558.

First candidate `70b9219316`: the review found two ways in which an old wrong pass from CI stays. (1) With `observe.runtimeInputs` off the key holds no recorder version, while `squeal ci record` still watches the calls: `VITEST_ADAPTER_VERSION` goes to 4 as well (`9305c19089`). (2) `squeal ci select` and `ci export --carry` never looked at the version a result was saved under: the project now runs in full (`46145834e0`, by @6524.35). Only the Rust selector changes; stable's keeps the fault. Accepted, coordinator: before any start of the new version `squeal status` still shows the last stored results; the notes say to run `squeal start` first. A node:test part that an older Squeal recorded and this one exports at the same commit names no version; no usual CI setup mixes the two.

Accepted limit, coordinator, 2026-12-24: the promise that the test gets settles one microtask later than Node's own. The reviewer (@6524.32) showed a visible case: a call that its own argument check rejects, raced against a promise that is already settled, loses under Squeal and wins without it. A test must pass wrong arguments and depend on a single microtask to see it. A changed `Promise[Symbol.species]` during the call also gives another class. Both stay as notes; a changed outcome for a call that does real file work would block.

## 591. The daemon keeps working when there is nothing to do

Found by the beta.46 benchmark, 2026-12-24. With three idle worktrees the Rust daemon uses 2.5 to 5% of a core all the time; stable falls to 0 to 0.5% between short bursts. Over the 60 s idle phase of `wt-3`: beta.7 (`14073f2a77`) 1.3 to 2.0% beside stable's 1.6 to 2.1%; beta.46 3.3 and 3.6% beside 1.8 and 2.7%. One worktree at 50% load: 0.8% on beta.7, 1.0% on beta.46. So it probably grew with a change after beta.7 and grows with the number of worktrees; the cause is not known. No result and no message is wrong or late, so it blocks no beta. It must be fixed before a stable release: an idle clone costs battery and processor time, and the benchmark cell cannot pass.

Done when an idle clone with three worktrees uses no more than stable in the same setup, and nothing is reported later than before. The test counts work in an idle period, not CPU time.

Cause, by @6524.34, 2026-12-24, on one sandbox, three idle worktrees of 100 test files, one run each, mean and median 2 s window in % of a core: stable 2.04 and 0.5, beta.7 2.43 and 1.5, beta.46 3.17 and 2.5, beta.59 2.76 and 2.0. Each worktree's engine and the daemon's main thread wake every 25 ms, also with nothing to do; the timer is older than beta.7. New since beta.7 is the thread of the shared test pool (row 556), which every engine wake also wakes, about 146 times a second. The repair comes in two commits: the pool thread wakes only for a change; the engine sleeps until an event or its next due time, at most 1 s. Worktrees with a remote runner and macOS keep the timer at first.

Built by @6524.34 on `cez/60735288-idle-cpu`: `a302ad129c` (the pool thread) and `036074e32d` (the engine sleeps, at most 1 s). Means over 60 idle seconds in % of a core, one sandbox, three versions side by side: one worktree, two rounds, stable 0.68 and 0.81, beta.59 1.16 and 1.41, repaired 0.63 and 0.78; three worktrees, three rounds, 2.16, 2.16, 1.99 against 3.17, 3.50, 2.97 and 1.73, 1.78, 1.48; six worktrees, two rounds, 3.50 and 3.90 against 5.21 and 5.31 and 2.66 and 2.79. Start to all results: as beta.59, within 0.3 s. An edit after at least 30 s of quiet, 24 per version, median and slowest: result saved after 451 and 509 ms (beta.59: 470 and 515), `status --wait` answers after 1130 and 1204 ms (1136 and 1244). A sibling of a worktree that is edited every 2 s wakes 8 times a second instead of 40. `wt-3`, one pair against stable: correctness PASS, idle CPU 1.9 against 2.3%, and the quiet check that stopped beta.46 passes. The short peaks that are left (23 to 25% of a core in one 2 s window) are garbage collections of the idle Node runners; stable's runners do the same. The review passed in round 1. It read every wake source and ran the tests of the change; it made no probe of its own with the real command, and its line on the measurements names the wrong columns (the repaired build is 1.48 to 1.78%, stable 1.99 to 2.16%). Accepted, coordinator: a missed wake can make an engine late by at most 1 s, since every sleep ends then, and both Cezar checks and the edit test cover the rest.

## 592. The daemon does not start while another process writes to a store

Found through a test of `squeal hold` that failed about half the time, 2026-12-24. The Rust daemon opens its three stores with a lock timeout of zero and no retry. If any other process writes at that moment, it ends. `squeal start` then says "daemon exited before ready: exit status: 1" without the reason; a session start or tool hook says nothing, and no daemon runs until the next tool call starts one. Seen in every case with another connection that writes for 300 ms; beside a real `status`, `hold` or second `start` on a tiny store, 0 of 20 each. In every beta since the first. Stable had the same fault and waits (task 001-161, `src/core/daemon/open.ts`); the port left that rule out. Its comment names writes of 11 to 67 s on a large store.

The repair is stable's rule: only the starting daemon tries again every 20 ms for up to 120 s; `squeal stop` and a deleted clone still end it. Red tests: `ef33a221d8` on `cez/60735288-busy-start`. It goes out alone.

Later: `squeal start` should name the reason when a daemon ends at its start. `squeal start` right beside `squeal stop --until-start` failed 2 of 20 with "No such file or directory"; the cause is not known.

Built by @6524.25 as `b7a6d45313` on `cez/60735288-busy-start` (base `10aa2f7244`): the starting daemon tries every 20 ms for up to 120 s, only when SQLite answers BUSY or LOCKED; a deleted clone ends the wait, and `squeal stop` now asks a daemon that has been starting for 1 s to end. A lock held over the whole start, from 0 to 260 ms after it began: a daemon every time, where before there was none up to about 130 ms. Handover from another beta, from stable and from the same version: never two Rust daemons, no run lost, not worse than beta.59. `start` beside an older beta still says "invalid data" in 3 of 10 (beta.59: 9 of 12). `start` beside a later `stop --until-start` ends rightly but with the raw error of a lost connection; one sentence replaces it with row 595.

## 593. One of two sessions that start together gets no start message

Found while repairing row 540, 2026-12-24. When two agent sessions start in one worktree at the same moment, one of them is refused in 39 of 40 runs (beta.58, no lock held): "session-start hook: registration unavailable", exit 0, no word from Squeal. A hook reads "not registered, latest mark X"; the other session registers and moves the mark; the service then refuses the first one's claim as out of date (`consumers/absence.rs`). Open: whether the refused session is registered at its next tool call, and what stable does. Preferred repair: read and submit again until the hook's deadline, without new stored state.

Measured by @6524.26, 2026-12-24: the refused session is registered and told at its next tool call, but a failure that appeared in between comes only as a count. Reading and submitting again is enough for the registration. A third cause stays: a hook that meets another session's registration, which takes a few milliseconds, is refused at once ("hook unavailable"), and an older session's tool hook loses its message for that call too. It will wait for its turn until its own deadline. Three commits.

Built by @6524.26 on `cez/60735288-route-lock`, `4eb7cadcb5` and `dc56bbe6b4`, with row 540 (`7437ac1630`) on top. A hook that meets a running registration waits for it until its own deadline; a refused start reads again and asks again until then. A third cause was new: the daemon serves eight hook calls at once and refuses the ninth as busy; the hook now repeats the two calls that are safe to repeat. Told at the start of 14 sessions (2, 4 and 8 at the same moment): beta.58 3 to 5, now 14 in 40 of 40 runs (debug build, four CPUs) and 39 of 40 (release build); stable tells all. Whoever is not told at the start is told by its next hook, in every run.

## 594. No result is saved while edits come faster than one a second

Found by @6524.27 while measuring row 577, 2026-12-24, on beta.58: with an edit every 0.7 s in one worktree, no result was saved in about 65 s, in every run; stable saved about 6,000 in the same state. With an edit every 5 s both saved 684. The cause is not known. A person does not edit that fast; a tool that rewrites many files one by one can.

Cause, measured by @6524.25 on 2026-12-24 in a project of 2,471 test files: every edit starts the listing of the whole worktree again, 0.65 to 0.8 s here, and a run can start, or an ended run be judged, only after a complete one. With an edit every second 10 of 17 listings were thrown away, every 0.7 s 18 of 20. A finished listing is also dropped when an edit already waits. During 15 s of edits 1 s apart Rust saved 152 results, the stable 1,045; 0.7 s apart none or 57 against 1,311; every 1.5 s and slower Rust keeps up. After the last edit it catches up by itself. Nothing wrong is saved.

Repair, design first: an ended run is judged for each file, also while an edit elsewhere waits, and a listing that edits restarted once is finished for the files they do not reach. This should also remove most of the pause after each ended run (row 602, cause 3).

**Changed, 2026-12-24.** With 600 A results are saved while edits come every second. The part-by-part listing (design B) would only help below 0.7 s between edits and is the change most able to save a wrong result: dropped. The row is now "fewer disk checks": (1) an ended run on a remote machine lists again and checks the disk twice; find out why and avoid it; (2) one check before a save, not two; (3) later, one check for all runs that ended before it began. In the sandbox the checks took about 60% of the engine's time (30% for ended runs, 31% for hooks that had already given up).

**Built, 2026-12-24 (@6524.25, on beta.65).** `35c26ff9bb`: a remote run listed again only because the listing was the one moment that proved the remote environment; the lane is now asked that in one question, as a local session is. The listing stays when the answer is missing or differs, after an edit since the run began, an unclean end, a file that ran here instead, and for pytest and container lanes. `b143f17147`: one whole disk check before a save instead of two. Remote lane, 5,110 files, 80 changed files in 20 runs, three rounds: listings 21 to 1, end of a run to its saved result 738 to 844 ms before, 66 to 76 with both, all 80 done after 41.8 to 44.4 s before, 31.2 to 33.0 with both. Local lane, 235,000 files: 1.7 files a second before, 3.0 to 3.3 after. The first result after a start does not gain: its first run begins 17 to 27 s after the start (connection and first remote listing).

## 595. A session start gets a daemon but its worktree is not registered

Found by @6524.25 while repairing row 592, 2026-12-24. When another process writes to the store just after the starting daemon has opened it (130 to 200 ms into a start), the session start gets its daemon, but the worktree is often not registered, so no start message comes. The next tool call repairs it. Beta.56 does the same. Cause: the hook's first request writes the session, that write gives up after 63 ms, the request is refused, and the hook never asks for the worktree. Repair: that write is tried again until the hook's own deadline; if it still fails, the daemon registers the worktree itself, never the session.

Built by @6524.25 as `5b1b1c53b6` on `cez/60735288-busy-register`. A lock at 30 moments of a daemon's start, 0.3, 1 and 3.5 s long: 30 of 30 worktrees registered and tested. With a daemon that already serves a sibling and the store locked for 3.5 s: 5 of 5; the hook then takes its full 1.8 s and prints nothing, where it gave up after 110 ms before.

## 596. Two starts after a stop block each other

Found by @6524.25 while testing row 592, 2026-12-24. Two `squeal start` at the same moment, after a `squeal stop`, both clear the stop mark. Each keeps a shared lock on the mark's file and waits for the other for 2 s; then one of them, sometimes both, says "could not clear the stop mark: database is locked; nothing started" and exits 1. 27 of 80 pairs on beta.59, 30 of 80 with row 592. When both fail, nothing runs until the next start or tool call.

Built by @6524.25 as `3dbf7be115`: the lock on the stop mark is taken in another order, one line. 80 of 80 pairs exit 0 (53 of 80 before), and a stop after them wins. Stable's own code still takes it in the old order, so a stable `start` beside a Rust one can still be refused after 2 s.

## 597. A beta cannot stop or replace the daemon of another beta

Found by the review of row 592 (@6524.32), 2026-12-24, and measured with the published packages: `squeal stop` beside the ready daemon of another beta ends after 30 s with exit 1, "closed its socket but still holds its lock after 30 s; pid still runs" (51 to 52, 53, 54, 56 and 59; 52 to 53 and 59). `squeal start` ends after 30 s with "no daemon could be reached or started". Each version greets only a daemon of its own version. The same version works.

The upgrade itself is not affected: the public installer of beta.52 over a running beta.51 stops the old daemon for both worktrees, and start, status and stop work afterwards. It greets the old daemon with the old version. The case is left for a daemon that comes back after the upgrade, for example from a session that was open during it and still calls the old version. Then new sessions in that clone hear nothing, and `squeal stop`, the obvious way out, fails.

Answered by @6524.35, 2026-12-24, with the published packages and Claude Code 2.1.358: an open session does not bring the old daemon back. The installer registers one hook path that always runs the current version, so the next tool call of the old session runs beta.52, and one daemon serves both sessions. Commands of beta.51 that still ran during the switch end without starting a daemon. After a rollback to stable, the hook command of a beta session that is still open is gone (exit 127) until Claude Code restarts. What is left is two installations on one clone, another home directory or a development build; Codex, Pi and OpenCode are not checked. So the severity is low, and the repair is small: `stop` greets with the daemon's own version, `start` and a session start name the version that runs. No automatic replacement: two installations could replace each other's daemon in turns.

## 598. A worktree that joins a clone waits for its first result

Seen in the `wt-3` benchmark cell, 2026-12-24 (@6524.34): the first result of a worktree that joins a running clone comes after 11.7 s with the build of row 591, against 1.8 s in stable. Seven earlier Rust runs of the cell, from 21 December to beta.46, had 3.7 to 13.9 s, so it is not new. The first result of the first worktree is 34.7 against 26.1 s (earlier runs 23.7 to 36.7 s). A joining worktree at the same commit should find the results of its siblings without running anything. The cause is not known.

Cause, measured by @6524.34 on 2026-12-24 (500 test files, four processors): the joining worktree takes over every result of its sibling and runs nothing, but before it looks them up its new runner works out the imports of all test files again. That is 74 to 84% of the wait: first result after 3.8 to 7.5 s alone and 4.5 to 10.7 s with two at once, stable 1.2 to 1.8 s. The stable takes the stored import lists of a sibling. The slower first worktree of the benchmark (35 against 26 s) could not be repeated: 25 to 30 s against 27 to 32 s.

Repair agreed: the daemon keeps the import lists of the clone's worktrees in memory, and a joining worktree starts from them. The runner is asked again for each test file whose list holds a file with the same import name as a file that is new or missing here, in any folder, so that an alias with several places cannot keep an old pass. No test runs, and so no result is saved, on a borrowed list; when the worktree is quiet the runner confirms all of them once.

The rule was narrowed on the same day, before any code. Names in any folder ask for everything again: on this repository's `main`, commits 4 h apart, 100% of the test files at the median (315 pairs counted). Now a relative import is asked again only for a new file with the same name in the same folder, and a name in any folder only for imports that are not relative; the runner reports those, a small TypeScript change. A changed `package.json` counts only in the fields that decide how imports resolve. With that, 0% at the median of the tests whose own files did not change, and more than a third in 5 of 82 pairs. Files below `__mocks__`, and everything the runner cannot name, are always asked.

The stable has a fault here that Rust does not have: when a joining worktree has a new file that takes over an import (`value.js` beside `value.ts`, or the first of two alias places), the stable takes the sibling's old pass and calls it current, while the test fails. Two cases, one run each, 0.1.812. It ends with the change to Rust; a script that shows it is kept with the task.

Built (@6524.34, 2026-12-24, `5ae0428f1c`, about 440 product lines). Seconds until a joining worktree has all results, before / with this row / stable:

| | 500 files | 2,500 files (two rounds) |
| --- | --- | --- |
| nothing new | 2.7 / 0.9 / 1.2 | 12.6, 12.1 / 2.8, 2.9 / 2.3, 2.5 |
| ordinary new file | 2.8 / 0.8 / 1.2 | 13.9, 10.4 / 2.4, 2.8 / 2.4, 2.3 |
| new file that repeats a name | 2.8 / 3.1 / 1.4 | 13.2, 12.7 / 14.1, 17.1 / 2.2, 2.3 |

Replayed on main's history, 32 of 80 joins one hour apart ask for more than a third of the unchanged tests. Open before the review: a tsconfig base whose path has no `config` in it, and a plugin with its own import rules, can give an old result until the lists are confirmed after 120 s of quiet.

**Second hand-over, `1e0e691a43` (2026-12-24).** The chain of `extends` and `references` is followed from every tsconfig and jsconfig that git lists; every file in it decides like a config file. The previous head said pass for all of 20 s with a differing base, the new one says fail after 2.9 s. Import plugin (`virtual:x` through a table file that differs in the new worktree, 21 test files, one run each): stable is wrong for more than 11 minutes, this row until 122 s, beta.65 is right after 3.2 s. That is a new wrong pass beside the last beta, so it blocks: a file whose graph holds an edge that the standard resolution does not explain must not be lent.

**Third hand-over, `bace7215f8` (2026-12-24).** The stored lists hold no import text, so an edge cannot be explained from them. Instead the runner reports for each project a hash of the settings that decide what an import means, as Vite resolved them; with another hash, or without one because of an unknown plugin or an alias with code, nothing is lent or borrowed. The hash is in no key. The plugin case is right after 3.0 to 3.1 s (beta.65 3.0 s; the stable wrong for all of 900 s), the tsconfig base after 3.0 s, the join at 2,500 files 3.2 s. Projects with vite-tsconfig-paths, svgr, commonjs or plugin-react 4 and 5 get no faster join. Left: a project plugin with exactly the name of one of Vite's own is not noticed; the confirmation after 120 s stays as the net for it.

The joining worktree with a new file whose name is already used was measured once at 32.5 s. Repeated in pairs on one sandbox (@6524.34, 2026-12-24, 2,500 files, three rounds, order swapped): beta.65 27.0, 24.4 and 24.9 s, this row 23.2, 24.6 and 28.0 s; an ordinary join 27.6, 27.9 and 23.7 s against 3.1, 3.1 and 2.5 s. So that case is as slow as before and not slower. Other machines took much of that sandbox's processor time, which is why both builds need longer than in the table above.

**Fourth hand-over, `3bc5b7b264`, then `da141f592c` (2026-12-25; it only adds `server.forwardConsole` to the harmless settings, which Vite turns on when an agent starts it).** The author found a third wrong pass before the review: Vite 8.4's `tsconfig: "./app.json"`. The rule is turned round: a joining worktree borrows walks only if the whole resolved Vite and Vitest config has the same hash as the sibling's; only settings on a list of proven harmless ones are left out, an unknown setting goes in by its value, and one that has no value (a function, an instance, a path or name of an existing file) gives no hash, so the worktree joins as in beta.65. A test with an invented setting in five places fails on the old rule (6 of 20) and passes now. A plain project, one with plugin-react, this repository and a setup like the Cezar one keep the quick join; vue, svelte, solid, preact, plugin-react-swc and vite-tsconfig-paths do not. Join at 500 files 1.25 and 1.1 s, beta.65 8.0 and 5.7 s. Left: a project's plugin under the name of one of Vite's, a file that a future Vite reads without a setting, and settings that Vite drops from the resolved config; no test runs on a borrowed walk, and the worktree's own walk confirms it after about 120 s.

## 599. A working session is taken for an idle one

The cause of the test `contender_cannot_follow_a_prompt_or_reopened_generation` that fails now and then (15 of 290 alone on beta.58), found by @6524.26, 2026-12-24, with a trace of 100 runs: 14 failed, and exactly 14 took this path. The session is idle and its waiter is parked. Its first tool hook reads the results and has nothing to tell; the engine publishes between that read and the hook's write; the write is refused, rightly for the results, but the same write also says that the agent works again. So the session stays idle for Squeal until the next tool hook that meets no publication. Older than row 551.

What a user can see, from the code: only when an agent works again without a prompt and without a wake by Squeal, for example after another plugin blocked its stop. The old waiter can then interrupt it with a failure that its next tool call would have told, and at a new stop the old waiter can stay in place of the new one and end earlier. No failure is lost or told twice. Repair, approved: after such a refusal, write only the turn, the contact and the cleared leaving mark, compared with the exact ended turn; no result is marked as told.

Built by @6524.26 as `7ba47963e6` on `cez/60735288-contender`, on top of row 540: after such a refusal, and only when the hook was to begin a turn, it writes just the turn, the contact and the cleared leaving mark. The contender test passes 200 of 200, before 24 of 290 failed. The quick path of row 577 does not have the loss; its fall back to the old read has it. Row 599 goes out before row 577.

## 600. A typical edit in a large repository has its result later than in the stable

Found in the benchmark of beta.46, 2026-12-24, cell `size-l`: one worktree, 2,000 test files, edit to verdict 3.8 s, stable code 2.5 s. With 500 files Rust is faster, 1.6 against 2.1 s, so the difference grows with the number of files. Beta.7 was 74% slower, beta.46 54%. Not measured since; rows 577 and 591 may already change it.

Find the cause first: where the time goes between the edit and the saved result, step by step, on both sides, with 500 and 2,000 files.

Cause (@6524.26, 2026-12-24, `5500db21b0`, one sandbox with 4 processors, 23 edits per leg, all verdicts right). Edit to verdict, median of the 15 benign edits: 2,000 files 3.47 s, stable 2.40; 500 files 2.60, stable 1.94. Edits read by 25 test files: 12.5 against 7.3 s with 2,000 files.

1. Every edit keys all test files again (105 ms with 500 files, 390 with 2,000), and the check after a run does it once more (230 ms). The kept keys are found; the time goes into working out each file's installed packages again and into hashing every module and test file twice.
2. A question (`status --wait`) that comes during a run starts the listing over: 0.6 to 0.9 s with 2,000 files, 7 of 23 edits there, 17 of 23 with 500.
3. `status --wait` looks once a second on both sides, so a result is seen about 1 s after it is saved. No part of the gap.
4. A revision writes all rows twice (23 of 23 edits with 500 files). Traced since: row 606.

Decided, coordinator, 2026-12-24: A, keep the package answer per set of imports and a file's hash while its ledger record stands (keys stay byte for byte the same); B, a question during a run compares instead of starting over. In a trial of both, one leg: benign edits 2.22 s, saved result 1.10 s (stable 1.02), 25-file edits 7.8 s. Not measured apart. C, a cheaper look while `status --wait` waits (about 0.3 s, estimated), stays open for later.

Done when: the typical edit in `size-l` is no slower than the stable's of the same day, with no wrong result.

On beta.76 (@6524.26, 2026-12-25): A `5aec419c7b` and B `19528162af`, no line differs from the reviewed commits. Tests on both Nodes passed except two that failed once each: `leaving_run::an_owner_that_never_serves_is_named_at_the_deadline` beside a build, 10 of 10 alone; `envelope::combined_overflow_and_lost_vote_leave_both_news_and_count_owed` with a hook answered "Unavailable", not reproduced (its group 300 of 300 with A and B, 299 of 300 without). Paired run on beta.66: benign edits with 2,000 files 3.30 s before, 2.15 with both, stable 2.05. Edits read by 25 files: Squeal's own share is 1.75 s against about 1.0 in the stable at the same boundary (an earlier 1.7 against 0.6 took two different boundaries); the last result is saved after 6.3 and 6.1 s. 1.14 of the 1.75 s lie in the pauses between the runs: row 632.

## 601. Local test runners run at normal priority

Found by @6524.25, 2026-12-24. The stable starts its local Vitest and node:test runners at nice 10 (`runner.nice`). Rust never passes the value (`squeal-wire/src/client/launch.rs`); only pytest and container runners get it. So the setting has no effect, and background tests compete with the person's own work. It goes out before row 602, which adds load.

Done when: a local runner and its worker processes have the nice value of `runner.nice`, 10 by default, and a run that a person asks for behaves as in the stable.

## 602. Waiting node:test files run one at a time

Measured by @6524.25, 2026-12-24, 500 small test files, eight processors, no edits: with node:test beta.59 saves 2.9 files a second, the stable 16.6. With Vitest there is no gap (batches of 200 files, 7.7 against 7.3 s each). Three causes:

1. The scheduler opens one node:test file at a time (`Busy::holds`, set by row 551 while there was no shared pool; the pool is there since row 556).
2. The engine withdraws a waiting request for a pool place at the next step that does not repeat it, so the pool can hardly ever answer a second one.
3. Each ended run costs about 115 ms of listing and publishing during which nothing starts, more in a larger repository. This belongs to row 594.

A throwaway build without 1 and 2 saves 7.5 files a second. Agreed: repair 1 and 2 together, with the shared pool as the only limit; 3 waits for the report on row 594.

Done when: with no edits, waiting node:test files run side by side as far as the pool grants, two worktrees together never start more than the pool allows, and an edit has its result as soon as before.

Waiting of tool hooks during the first catch-up (@6524.25, 2026-12-24, 2,000 node:test files, two rounds, one sandbox whose speed changes by up to 2): row 602 alone ends 5.3 to 5.6 test files a second (row 601: 1.7 to 1.9), but one of six edits was told only after 6.3 s in both rounds (row 601: 1.8 s at most). Together with both parts of row 600 it is 4.0 to 4.4 files a second and 2.2 s. **Row 602 goes out only together with row 600 or after it.** The engine takes a question within 80 ms; the time goes into the answer, which needs a finished listing, and every ended run begins the next one. With 500 files no question was given up in any build, and with a Vitest project of 2,000 files 601 and 602 do not differ.

**Joined with 734 on beta.111's base (@6524.35, 2026-12-25).** `cez/60735288-node-602-on-740` `a0e1ef27e8` and `cez/60735288-runners-734-on-740` `5e78f94a81`, with the four contract-test commits of 721/722 in front; suites running. As many files side by side as stable (`runner.tierSize`, 4 by default); strictly one at a time needs `maxParallel` 1. Two betas, 602 first.

**Handed over (@6524.35, 2026-12-25, `08482d29d8`); beta.112.** Files a second, 100 files, 8 processors, before / 602 / 602 and 734 / stable: node:test first pass 4.3 / 20.0 / 18.1 / 13.6, branch switch 17.4 / 18.5 / 18.4 / 10.9; Vitest first pass 19.3 / 22.3 / 20.8 / 15.4, branch switch 13.2 / 14.6 / 22.0 / 11.2. Engine and scheduler 942 passed on both Nodes. The daemon suite had one failure on each branch: `first_combined_wire_overflow…` did not wait for a background run (repaired in the test; the base has the race too), and `first_paid_loss_is_quiet_twice…`, a write to a dropped socket that succeeds, not repaired; a neighbour does the same once in 24 on the base. A run is now saved without a new listing if it read only what the listing named; what moves meanwhile is found by one look at the end (tests for added, removed, renamed and edited files). A file changed and changed back between two looks is not seen, as before; one look less makes that window a little wider. The joint review reads this rule first.

## 603. No test runs when node_modules is a link out of the worktree

Found by @6524.25, 2026-12-24. In a project of 20 test files whose `node_modules` is a link to a folder outside the worktree, the stable tests all 20 within 14 s. Beta.59 tests none, also not after 75 s: it starts its runner again and again, and the status says only "still starting". The log names the cause, "install path escapes worktree" (`squeal-engine/src/install/root.rs`). Worktrees that share the main checkout's packages are set up this way, so all betas have a fault here that stops normal use.

Done when: in such a worktree tests run and are reported as in the stable; a changed install in the linked folder makes the results old; a link that leads nowhere is named by the status and does not start the runner again and again.

**Second hand-over, `91fca4173b..334143c330` (@6524.35, 2026-12-24), on row 611.** With real pnpm and npm installs and Vitest the first version kept the old pass in the second worktree, for ordinary registry packages too: Vite gives a file's real path, which lies outside the worktree behind a linked `node_modules`, and the key left the package out. Repaired in `src/runners/vitest/packages.ts` (`022b907bb6`), so the bundles need a stamp.

| Install in worktree 1 | before the Vitest repair | now, both worktrees |
| --- | --- | --- |
| nested `file:` folder, pnpm | worktree 2 keeps the old pass | the test fails |
| registry patch version, pnpm | worktree 2 keeps the old pass | the test fails |
| registry patch version, npm | worktree 2 keeps the old pass | the test fails |

Saved results: beta.56 to this build runs all 20 again once, as 65r2 does; 65r2 to this build none. A folder package of 50,000 files behind the link: `status` answers within 0.8 s, an ordinary edit has its result after 3.3 s (100 files: 1.1 s), the first pass after an install after 13.6 s (1.1 s). When row 559 joins, `keying/index/stands.rs` needs the exemption for lockfiles behind a link (`8082573bd2`).

**Joined with row 559 (@6524.35, 2026-12-25, `f064a92576` on beta.80).** The look after a run whether anything moved (row 559) now leaves out lockfiles below `node_modules`, as the keys do; the fingerprint of the install, compared right after it, answers for them. Red before: a lockfile changed behind the link, a new one where none was, and a real Vitest worktree whose keys were made once more after each run. Engine tests of the keys and the assembly tests of linked and folder packages pass on Node 22.19 and 26. No contact with rows 560, 591, 600, 601; row 611's test behind a link passes. The review of row 603 ran before this commit.

**beta.81's CI, 2026-12-25 (`bfef2fb827`).** The alarm for key versions failed: no case ran the
changed lines of `src/runners/vitest/packages.ts`. A case was added (`e9baa05c55`, a worktree whose
`node_modules` is a link): against 0.1.812 its keys differ and its stored outputs are equal, so no
version has to move. `service::shared_pool::shared::three_clones_together_never_run_more_than_the_shared_slots`
also ran out of time in one of two jobs (over 20 s, normally 10.5 s; it passed in the other job and in
78, 79 and 80). It is only late, on beta.80 as on beta.81: 5 of 20 rounds each on a slow sandbox (row 650). The candidate is now
`69e12f5fe0`: the case and row 644's CI split on top; its Rust code did not change.

## 604. A session start right after a start says nothing

Found in the fresh check of beta.54, 2026-12-24. A SessionStart hook that follows directly after `squeal start` sometimes takes its whole 1.8 s and prints nothing; `squeal stop` in that moment is refused, "daemon refused request: Busy". Every other start takes 0.7 to 0.8 s, also at load 30 of 16 processors, so it is a collision and not slowness. 1 of 14 starts with beta.53, 1 of 14 with beta.54, 2 of 44 with beta.64, which holds the repairs of rows 592, 593, 595 and 596. Large repository, two worktrees, the other one stopped.

Done when: 200 starts in that loop all have the start message, none takes the whole time, and `stop` directly after is never refused, with a forced test for the cause.

Cause proven by trace (@6524.37, 2026-12-24, 46,000 checks, 240 starts: 5 silent, 4 stops refused). The daemon stores a new session in one write transaction that reads every stored result three times: 0.55 to 0.85 s warm, 1.3 to 1.9 s with a cold disk cache or busy processors. Past the hook's 1.8 s nothing is printed, and until the write ends every `stop` gets "Busy". Second way: with a listed engine the start reads all results once more to confirm them (0.8 s) and has nothing to fall back on. The clearing of dead sessions is not the cause. The review of beta.65 also saw `stop` report "Busy" although it had worked.

One read in place of three does not work (measured): the counts take 60 to 90 ms, opening the reader 8 to 9 ms, the proof "matched recorded inputs" 390 to 520 ms, and the proof must cover what the opening has just written. A picture of the checks that the daemon keeps between starts would help; row 577's `decode_beside` could be its base, in a later row.

Repair: `stop` asks again for the same registration while it is busy, and reports what happened; a start that runs short of time gives its message with recorded, unconfirmed results.

Built (@6524.37, 2026-12-24, `7dab5780cd..7b47011cc6`, about 150 added product lines). With 46,000 checks: four starts at once, 240 starts, 0 silent and 0 stops refused (before: 10 and 4), longest hook 1.38 s. Under overload, eight at once: 14 of 240 silent and 0 refused (before: 69 and 38 of 120). The stable: 3 of 100 silent, hook median 2.0 to 2.3 s. A start that had no time for its proof says "Recorded at revision N; workspace not confirmed." and the next hook tells what is due.

## 605. A first listing holds up small writes for two seconds

Found by @6524.27 in row 577's measurement (24 Dec, `81b555291e`, a sandbox, the Cezar clone with about 2,500 test files and two worktrees). A tool hook 35 s after the daemon's start had its answer after 53 ms. Its own small write (session seen) then waited behind one 2.2 s write: the first full listing of the other worktree after a start. The hook was cut at 1.8 s. It had nothing to tell, so nothing was lost. The code before row 577 queues behind the same write.

After row 577 this is one of the few cases left in which a tool call waits. Look at writing the first listing in parts, or at hooks that do not wait for the "session seen" write. Rows 600 and 594 change how listings are written; look at their result first.

## 606. A hook that reads beside a starting run counts as a damaged store

Traced by @6524.26 in row 600 (2026-12-24, `5500db21b0`, 500 test files; the code is the same in beta.66). About 70 to 120 ms after an edit is saved the hook reads the store, while the daemon has just claimed the files for the run. The engine's facts and the rows then differ, and `context/proof.rs:48` answers `InvalidQuery`. `writer/transaction.rs:469` takes any failed read for a damaged store and forgets that the rows were checked, because `hook_read::published` knows the error `Moved` only. Two costs at each edit: the next revision withdraws and writes all rows (11,958 with 500 files), and the daemon refuses that hook after 240 to 406 ms, so it takes its slower way and asks again. After one second without a write the writer forgets the check as well (`transaction.rs:170`).

Repair: the difference is a moved engine, not a damaged store, and must be told apart from one. Which of the five compared things differed is still to be shown.

Done when: a hook beside a starting run is neither refused for this reason nor makes the next revision write all rows, a really damaged store is still noticed, and the hook's time after an edit is measured before and after.

## 607. A tool hook proves a held-back fix itself

A tool hook that gets no answer from the engine in time tells recorded failures only and holds every pass back (row 545, `Scope::Failures`). While the engine is busy, a fix stays untold: 111 s in beta.56's used-store check, for good (145 s, 30 hooks) in beta.59's (row 584). In beta.59 the worktree had all its keys, unchanged, in every one of about 45 samples of that time, so the store alone could have proven the fix.

By reading (@6524.27, 2026-12-24): an edit is stored in two steps (`journal/batch.rs`). The first writes the new `file_hashes` and in the same transaction clears the key of every test file it can touch; the second, seconds later, writes the new keys. So a key that is present with a result `current` at it was made from the `file_hashes` that stand beside it.

Repair: for each file whose pass is held back, in one snapshot: key present, result current, trusted input list; then every input on disk equal to its `file_hashes` row in mtime, ctime, size and inode. All equal: tell the fix, worded as recorded and not confirmed. Anything else: silent, as today. This comes before the hook asks the engine a second time.

What it cannot see until the engine reads it: a new file that changes how an import resolves or that a glob takes in, a changed install, Node version or environment. The stable's behaviour in these cases is the measure: not weaker than it.

Done when: a saved fix is told by the next tool hook while the engine is held, an unread edit of any input keeps it silent, the fix is told once, and the used-store check tells every fix.

Trial on 2026-12-24, not for publishing (beta.59 to 66 with rows 577 and 600 on top, `0c0ec328a2`, used-store check): the fix in the used worktree is told once, 89 s after its result was saved (beta.59: never in 30 tool calls; stable 12 to 15 s). 21 tool calls took 0.04/1.53/1.81 s (min, median, max), 3 of 19 were cut at 1.8 s. So faster hook work alone is not enough, and the speed part of beta.59 waits for this row.

**Blocks every further beta since 2026-12-24, 20:30.** beta.60 rebuilt on beta.56 (`6b47a5491c`, no speed change in it) failed its used-store check on the same step: the fix was saved after 33 s and not told by 30 tool calls in the 131 s after it. The same step in all checks, time from the saved result to the message:

| Betas | Told after |
| --- | --- |
| 33, 35 to 37, 45 to 54 | 20 to 22 s, at the third or fourth tool call |
| 34 | never, then 104 s |
| 44 | 52 s |
| 56 (published) | 111 s |
| 59 (not published) | never |
| trial `0c0ec328a2` | 89 s |
| 60 (not published) | never |

Neither beta.56 nor beta.60 changes the telling. A tool call has to meet the engine in a free moment while about ten to forty runs end one after another; that is luck, and since beta.56 it went wrong each time. So the fault is old, and this row goes out first, on beta.56, with row 577 below it. Betas 60 to 66 are rebuilt on top of it. The checks of 61 to 65 were stopped before they began.

**Cause measured, 2026-12-24 (@6524.25).** The hook asks the engine whether a saved pass still holds. The engine answers after one check of the whole disk; when that takes longer than the hook waits (about 0.7 s), the answer is thrown away and the next hook begins again. Sandbox, 2,551 test files, 80 due, local tests, one run per row:

| tracked files | one disk check | hook with news | fix told after the edit |
|---|---|---|---|
| 5,000 | 0.06 s | 0.33-0.37 s | 3.3 s |
| 45,000 | 0.22 s | 0.54-0.73 s | 3.5 s |
| 175,000 | 0.7 s | 0.74-1.13 s | 6.9 s |
| 175,000 | 0.8 s | 1.52-1.62 s | not in 45 s |

A hook skips its first check only when the last check took 0.2 to 0.8 s (row 549), so one slow check switches that off. With this row the hook proves the pass itself, and the bound stays.

Measured in the used store, 2026-12-24. The check of `e4cba32868` (rows 577 and 607 on beta.56): the fix is told 13 s after its result, by the first tool call after it (beta.56: 111 s); in the new worktree also 13 s. Every message once. Tool calls in that step 0.04/0.84/1.30 s, none cut. In a sandbox with 2,471 files and an edit every 0.7 s in both worktrees (@6524.27): 0 of 5 fixes told within ten hooks before, 4 of 5 after, 6 to 21 s after the save.

## 608. A Stop waiter can end silently beside another Stop

Under suspicion, not proven. `history::waiting::private_during_record` failed three times in CI (beta.35, an older candidate, beta.65). @6524.37 looped it on 2026-12-24 (`7dab5780cd`, one sandbox, 16 at once on 8 processors): 2 of 74 runs failed, at `waiting.rs:215` with epoch 2 in place of 3 and no hold. The slow Stop hook had written its record, a fast Stop came, and the slow hook ended with exit code 0, no error text and without holding the Stop. The path is the native hook without an engine.

If that is the product, a session that ends its turn is left without a waiter and is not woken for a failure that comes later; the next prompt or tool call still tells it.

Done when: the cause is shown with the hook's output and the refusal it met, the case is repaired or shown to be the test's, and the loop passes 300 times.

Proven for the shipped package (@6524.37, 2026-12-24): Claude's waiter and the slow Stop read the store once and without a second try before they connect to a daemon. When that read meets "database is locked", the waiter ends with exit code 0 and says nothing: an idle session is not woken by a later failure, and only the next prompt tells it. Forced with a lock of 0.2 s at the Stop. With a running daemon 0 of 23,615 reads were locked; around `squeal start` after a stop it was 2 of 12 starts. So it needs a daemon that starts at the moment of the Stop. Repair: try again within the hook's time, and never end without a word.

Built (@6524.37, `7dab5780cd..0b3b12a1da`, 65 lines added): the waiter looks again every 50 ms for its whole wait, the slow Stop for 2 s; a damaged store ends both. Stops 0 to 50 ms after `squeal start`: the beta lost 1 of 240 waiters, the stable 0 of 240. Known limit: a second waiter that finds the lock taken has only 1 s; if the store is held longer it ends, while the first stays.

The slow Stop, repaired (@6524.37, 2026-12-25, `625328d3cc`..`daf00451f8`): it asked once and left at any refusal; now it asks again every 250 ms while its turn is the same, for at most 2 s, and never after a lost answer. The real command in a debug build on a busy machine lost the failure in 25 of 38 runs before and 0 of 38 after. With release packages, 40 rounds at 4 at once, beta.56 was silent 3 times and the repair 4 times, and in all 7 the fast Stop had been refused, so that nothing was recorded for the slow one to tell: row 627. With the store held for 0.5 s as the slow Stop starts, beta.56 was silent in 5 of 5 and the repair in 0 of 5; with a daemon that just starts, 5 of 5 and 1 of 5.

[Review](../reviews/row-608.md), 2026-12-25: FAIL on `daf00451f8`. The waiter half `0b3b12a1da` stands. The slow Stop said nothing in 10 of 10 rounds with the daemon ended without a mark and the store held for 0.5 s, as beta.56; and in 1 of 20 random rounds it told a failure after the test was fixed, twice, which beta.56 did not. Back to @6524.37, first attempt used; if the second one fails, the waiter half goes out with row 627 and the slow Stop stays as it is.

## 609. Two ways to a wrong pass that every beta has

Found by @6524.34 while building row 598 (2026-12-24), without that change: (1) a test that calls `import()` with a computed name, when a file of that name appears later; (2) a new `__mocks__` file for a package. In both the old pass stays although the test would now read the new file. The stable 0.1.812 has both too (@6524.34, 2026-12-24: 8 runs, stable and Rust, one worktree and a second one, each once, all the same), so this is no regression of the Rust version and does not go before row 598. One worktree is enough: the test passes, the new file appears, `vitest run` exits 1 and `squeal status --wait 20000 value.test.ts` exits 0 with "no known failures".

- Computed name: the test expects `import(name)` to reject, with `name` joined from parts when it runs; then `src/value.ts` appears.
- Package mock: the test calls `vi.mock("vite")` and there is no mock file; then `__mocks__/vite.ts` appears at the root and Vitest uses it.

Done when: for both, a red test on the current beta, the stable's behaviour written down, and either the result becomes old when the file appears or the limit is in the notes with the reason.

Built (@6524.34, 2026-12-25, `c1aef5c688` on beta.65). The Vitest adapter notes each import of a run that found no file and adds the paths that would have resolved it to what the test read; a folder where a read found nothing has its own mark in the key, and all other keys stay as they are. Both cases were wrong in 4 of 4 runs of beta.65, in one worktree and in a joining one, and are right in 6 of 6 with the change, `existsSync` of a missing folder included.

Decided (@6524): the recorder's version stays, so nothing runs again after the update. Passes of the first kind that were saved before it keep the gap until their test runs again; the next change that drops all results anyway takes them along.

Left: (a) and (b) are row 621. (c) A computed import through an alias or a package name notes no path. (d) Results recorded by `squeal ci record` do not hold these paths.

## 610. A config file that is empty for an instant ends a starting engine

Found by @6524.35 on 2026-12-24 while repairing a test; from the code and a forced test, not yet with a real daemon. An editor or a tool that writes `squeal.config.json` in place empties it first. An engine that starts at that moment reads it empty, fails and ends. `squeal status` then names a config problem that is already gone, until the next hook or command starts another engine.

Done when: tried with the packaged daemon and with the stable; if it happens, the start reads the file again after a short moment before it gives up, a file that stays broken is named as before, and a red test holds it.

## 611. A package from a local folder changes

Found in the review of row 603, 2026-12-24. A test imports a package that pnpm installed from a local folder (`file:../inner`). The folder changes, `pnpm install` copies the new files, and the old pass stays current; nothing runs again. By reading (@6524.35): `lock.yaml` records such a package as a folder without a hash, so neither the file's bytes nor the package's marker in the key change. The stable has the same rule (`src/core/keys/pnpm-graph.ts`). No link and no nested package is needed.

Proposal: hash the installed files of each package that the lock file records as a folder, and put the hash into the package's identity. Projects without such packages keep their keys.

Done when: a table shows stable, beta.56 and the new build for a folder package with pnpm and npm, a packed tarball with a new version and a registry package with a new patch version; the folder case runs again and fails; the cost per listing is measured.

Measured, 2026-12-24 (@6524.35; one worktree, real `node_modules`, pnpm 12.15.0 and npm, Vitest 5.0.3, one run per cell; a test imports `outer`, which imports `inner`, and `inner` changes):

| Change of the nested package | stable 0.1.812, beta.56, 65r2 and row 603 |
| --- | --- |
| registry, new patch version, `pnpm update` and `npm update` | right, the test runs again and fails |
| packed tarball, new version, `pnpm install` and `npm install` | right |
| `file:` folder, `pnpm install` | the old pass stays |
| `file:` folder with npm (a link to the folder outside the worktree) | the old pass stays, also without an install |
| `file:` folder with `npm ci --install-links` (a copy) | the old pass stays; the stable gave no answer, its daemon had ended |

So users of registry packages are not affected, and the fault is not row 603's. The linked folder is a second fault: nothing looks outside the worktree there.

Built (@6524.35, `807ca1a85e..91fca4173b`, about 360 product lines). For packages that came from a folder the installed files are read and their hash goes into the key of every test that uses them. With it pnpm, pnpm's flat layout and `npm ci --install-links` show the failure after 1 s. Where pnpm links files hard, an edit in the source folder changes the installed file without an install; the failure then comes with the next full look, 28 s here. Cost: 1,000 files 19 ms once and 1 ms a look; 50,000 files 0.9 s and 0.1 s.

## 612. A tool hook says nothing while the engine is not ready

Found by @6524.27, 2026-12-24, beside the measurements of row 607. After an edit of 400 files the engine answers a hook in 0.05 s, but with "not ready" (`Busy` or `Unavailable`), and an older rule lets such an answer silence the hook: failures and fixes wait for a later one, 3 to 11 s in the sandbox. Row 607 covers only an engine that does not answer in time. In the used-store trial of 2026-12-24 it was 3 of about 20 held hooks.

Repair: such an answer is read like no answer. Recorded failures are told, passes only by the hook's own proof. Refusals that mean something else (a clone that is gone, another store version, a worktree being removed, a stop) keep their silence.

Built `c637ae1855` (2026-12-24, on beta.67; joins row 606 without a conflict). Not ready in all its causes (an edit to read, a listing, a full queue, a comparison for another hook, lists that moved) counts as no answer, for tool and prompt hooks only; a stop, a removed or replaced clone, another store version, another engine and evidence that is not whole still refuse. A failure whose file has another key by now waits for its new run. Measured with 2,471 generated files and hooks every 2 s, hook that told it: with 400 files changed at once, failures at 2, 1, 3 before row 607 and at the first or second with 607 and 612; with both worktrees edited every 0.7 s, every failure at the first hook (before: third hook in two of five). Fixes do not gain there, since the store holds no key at that time. No hook was cut; the longest took 958 ms. Failures at the second hook that are left are row 606's case. Open: right after an edit in a small repository a failure of the content before it can be told, labelled; how often, beside the stable, is being measured.

On beta.68: `6025cdb7ab` (`9e1cf3d8ce..6025cdb7ab`). 51 test files, 30 rounds of break, saved failure, fix, hook 0 to 100 ms after it: the old failure came at the first hook in 30 of 30 with the stable, 7 of 30 with 612, 0 of 30 with beta.67; always one 'fixed' after it, never a message twice. Left as it is. With row 606, 400 files at once: 6 of 6 failures and 6 of 6 fixes at the first hook, longest hook 351 ms; an edit every 0.7 s in both worktrees: 4 of 4 failures at the first hook, fixes at hook 5, 2, none in ten, 7.

Correction: all 2,471 keys go at nearly every edit of that test, and NOT because the other worktree changed the shared lists (their counter did not move). The real condition is being traced.

## 613. A package linked to a folder outside the worktree

`npm install` with `file:../folder` and `npm link` make a link to the folder. Nothing in the worktree changes when a file there changes, and the rule of spec 001 ("Installed dependencies") leaves entries outside the worktree out. The old pass stays, in the stable too (measured 2026-12-24, row 611). Row 603 follows a linked `node_modules`; whether its watch can carry this case is the first question.

**Proposal (@6524.35, 2026-12-24).** The installed lockfile names the folder for npm `file:`, `npm link` and pnpm `link:`. New rule in place of "an entry outside the worktree is left out": a package that the installed lockfile links to a folder outside is keyed by the files in that folder, without `node_modules` and `.git`, and by that folder's own install; any other outside path stays left out. A: whole folder, found at the full look within 30 s or at the next edit, 100 to 150 lines, no watch. B: A and a watch on the folder, about 1 s, one watch for each directory. C: only the files that a test loaded, by far the largest change. Recommended: A, without a size limit, in Rust only. Vitest needs a step like the one of row 603. **The human chose A on 2026-12-24 ("Yes, within 30 seconds").** The rule in spec 001, "Installed dependencies", changes with the landing.

Built (@6524.35, 2026-12-25, `78c5b496bf`, `3247115a31`, `deda144972`, `33b36fd2d3` on row 603's `334143c330`). Real installs with npm `file:`, `npm link` and pnpm `link:`, a change in the folder, in a third folder it links to and in the folder's own install, for node:test and Vitest: all 14 cases tell the failure after 28 to 29 s; the stable and the build before keep the old pass in all 14. Jest works (one npm case); yarn and bun keep the old pass. A project without such a link keeps every key. The keys of a project with one move once, in the stable too because the Vitest part is shared; that is not tested. `78c5b496bf` is a clippy repair for row 611 and goes out with it.

**After the review's FAIL (@6524, 2026-12-25).** The first plan was to leave out the files that the tests themselves write, known from the recorder. At 541 added product lines, with about 100 still to come, it was stopped (kept as `cez/60735288-linked-613-writer`). Decided instead: a linked folder that refuses runs three times in a row is not followed any more in that worktree. That is saved, is part of the key, ends with the next change of the install, and `squeal status` names the folder and one file. Such a folder then behaves as in the stable; all others are followed within 30 s.

**Repaired (@6524.27, 2026-12-25, `ca824f308e`, `d2b68d2de0`, 498 product lines added).** A folder that changes in three runs in a row of a test that uses it is not followed any more; tests of the group that do not use it keep their result; an install ends it, or, once for each folder and install, a run that left the folder as it was. A package that writes a log or `dist` in each run: three refused runs, then nothing runs in five quiet minutes. A log line each second from elsewhere: about one run more for each look. A change is seen after 24 to 34 s. 0 of 220 keys move in a project without such a link. With 50,000 files behind the link an edit takes 1.0 to 1.3 s (before 0.5), a hook 0.34 to 0.43 s (0.05 to 0.12). Known: while a folder is not followed, an edit in it is not seen until a test that uses it runs for another reason, and its old result stays current until then.

**Second review: FAIL (@6524.31, 2026-12-25).** In 18 of 36 ten-minute sessions with `tsc --watch` in the library Squeal stopped following the folder, and all 18 ended wrong (17 an old pass). Shortest case: two bursts of three saves, one in each run of a 5 s test, silence, then a break.

**Third version, decided (@6524 on @6524.26's plan and simulation).** The folder is always followed. After three refused runs the next waits until the folder was quiet, 30 s and doubling up to 10 minutes; a change in the pause starts it again. Only files that the runs themselves write are left out of the key, by name: changed in at least two runs after such a pause, never between runs, with a quiet time of at least twice those runs; after that one more quiet look before the next run. A change outside a run takes the file back. `*.log` in a linked folder is never part of the key. Nothing of this is saved; a new daemon learns it again. Simulated: no wrong pass in 12 patterns of 10,000 sessions; the right result 1 to 2 minutes after the last save, 5 in the worst pattern. A person who saves the same file in five runs in a row, never between two, and again in the next run, keeps an old pass until the next save. Limit: 498 product lines for the whole row.

**Third version, a wrong pass found before its review (@6524.26, 2026-12-25).** 35 of the 36 sessions of the second review are right (140 of 140 words, at most 82 s); the last one stands on a wrong pass. Reading: after a refused run Vitest starts again and loads the package's old file for the listing, the build writes the new file some 100 ms later, and the run's key then names the new content while the process holds the old module. The adapter compares each loaded module with the disk before a run, but only inside the worktree. Repair in the shared TypeScript: the same check for modules outside it.

**Third look, part B still wrong (@6524.31, 2026-12-25, `bcb18107df`).** The linked package is broken and the failure known; an edit in the app starts the test (6 s); during the run the good text is saved in the package, the test loads it, and the save is undone before the run ends. The pass is kept and is still there 150 s later; the other way round a wrong failure stays. node:test 4 of 4, Vitest 4 of 4 in the first run after a save in the package. The same folder inside the worktree: refused and repeated, 4 of 4 right. Cause: `Folders::moved` compares the digest before and after, which is the same again. The two builds before have it as well. Decided: a blocker for this row, since undoing a change for a moment to see a test fail is ordinary work. One repair by @6524.26: the comparison around a run also looks at the newest change time; a run that rewrites a file with unchanged content keeps its result and that file stays in the keys. If it does not hold, the row is dropped for now.

Fourth look, 25 December: FAIL ([row-613-4.md](../reviews/row-613-4.md)). A 20 s test that loads the package half-way, and two tries in
the package 20 to 30 s apart, can end with a wrong pass that stays until the next save. Over 16 paired sessions the answer was wrong for
6 of 224 minutes with the row and 29 without, but some cases are wrong only with it, so it is not published yet. Left to do: while a run
is open, look at the linked folders it uses once a second and refuse the run when they differ; such a run does not count as a try; forget
what is known when a run leaves the file alone. If the cases of this look still find a wrong result that the line without it does not
have, the row is dropped.

## 614. An edited tsconfig base keeps the old pass

Found by @6524.34 in row 598 (2026-12-24), in one worktree and without that row: a tsconfig extends a base whose name has no `config` in it (for example `strict.json`), and an edit of that base leads an alias to another file. The old pass stays; beta.65 and the stable 0.1.812 were watched for 60 s each. Row 598 brings the reader for the chain, so this row stands on it.

Done when: a red test on the current beta, and the edit makes the results old that it can reach.

Built (@6524.34, 2026-12-25, `b16714e48a` on 598 and 609). It was wider than thought: with `resolve.tsconfigPaths`, or a tsconfig given to Vite by path, an edit of `tsconfig.json` itself kept the old pass too, because Vite reads these files once. Now an edit of any `tsconfig*.json` or `jsconfig*.json`, and of another JSON file that the `extends` or `references` chain of one holds, starts Vitest anew and walks the imports again. Six of six real cases are right. Such an edit costs a restart of Vitest; other JSON files stay as cheap as before. Left: a compiler option that changes only the generated code (row 013-12), and `references` inside a tsconfig given by path.

## 615. A run beside an ending daemon names the wrong reason

`leaving_run::an_owner_that_never_serves_is_named_at_the_deadline` failed 10 of 72 times on beta.67 with the deadline spread over 1.4 to 1.6 s, and 3 of 72 on 7096b4b704 (@6524.37, 2026-12-24): `squeal run --wait` then prints the general text 'the deadline passed before the daemon answered' and not that the daemon is ending its work. By reading, `serving.rs`, `opened()`, looks every 50 ms and forgets the end it met when the deadline falls inside a look. The verdict is the same, only the reason is missing, so it holds back no beta. It can fail the CI of any beta.

Done when: the last end that was met is named, with a red test that places the deadline inside a look.

Built `d864c8bef0`, [review](../reviews/row-615.md) PASS (2026-12-25): the real command beside a real `squeal stop`, 20 deadlines each: the end was named in 12 of 20 runs, 1 of 20 before; in the other 8 the daemon ended after the last look. The wait and the exit code are the same. Tested on one Node only.

## 616. A quiet edit rewrites every key after a pause

Traced and measured by @6524.27 (2026-12-24) on generated repositories, beta.68 beside beta.56. At one quiet edit all keys are withdrawn and written again when: (a) the edit comes less than about 2 s after the one before, while the engine has not finished listing that one and cannot name the files it reaches; (b) the store's writer rested: 30 s without a job when a hook's read is kept (a working agent), 1 s when none is (an editor without an agent, the first edits of a daemon); (c) nothing ran for 2 minutes and the daemon closed its test runners (row 618). A new or deleted file, a file that more than a quarter of the tests read, an install and a branch change withdraw all by design.

After 35 s: 2 of 3 edits lost all keys at 2,471 files and 3 of 3 at 500, the same in both betas, so row 577 did not make it more frequent. One such edit at 2,471 files writes 296,630 rows instead of 7,640, puts 150 to 264 MB on the disk instead of 73 to 83, locks the store for 0.4 to 2.3 s in all, and leaves the worktree without any key for 0.5 to 2.2 s. The hooks of beta.68 hardly feel it. Counts are small: orders of size only.

Built (@6524.27, `ac61049c21` on beta.68, about 90 product lines): the clean-up after a pause no longer drops the trust. It ends when another connection wrote before, during or after the clean-up, or when the store's file is not the one the writer left. After 35 s none of 6 edits lost all keys (beta.68 and beta.56 5 of 6 each), one key and 7,640 rows were written. Without hooks at one edit every 1.5 s or slower: 0 of 14, before up to 14 of 14.

(a) stays open: at 0.5 s 9 of 14 edits still take every key, at 1 s 4 of 14, from 1.5 s on none. To close it the engine must keep the last finished index while it makes the next, and carry the files of the unfinished edit: 100 to 200 lines where a mistake leaves an old pass, so it needs a random test of its own. The first edit after a daemon start and the first after another worktree's first list still take every key once, by design.

Done when: one quiet edit after a rest of less than 2 minutes withdraws only the keys it reaches; a foreign write, an older version or a restored copy still makes the next edit check all rows; the time from the edit to its result and of the next hooks is measured before and after at 500 and 2,471 files.

## 617. A tool call takes 0.6 s in a store that was used for long

Cezar checks of beta.67 and beta.68 (2026-12-24): in a fresh clone the median of a tool hook is 0.03 to 0.04 s (stable 0.09 to 0.14), over a copy of a used store 0.57 to 0.62 s (stable 0.13), with 5 of 114 cut at 1.8 s. The repository is the same, 2,471 test files; the store differs (about 46,000 recorded checks, many worktrees and sessions). Row 616 (a quiet edit rewrites every key) can be part of it.

Done when: the parts of the time are named on a generated store of that shape, the largest is gone or its reason is written down, and the median is at most twice that of the stable.

Diagnosis (@6524.25, 2026-12-25) on beta.68, generated stores with 2,471 test files; "used" has 46,949 checks, 90 worktrees and 1.35 million states. The size of the store is not the cause: at rest a hook takes 0.09 s in both. Two things are.

A. A loop. A new test case, or the first run of a test in a new worktree, must be marked as told. That is silent, but the quick path (row 577) counts it as a doubt and goes to the ordinary read, which asks the engine to compare the worktree with the disk. If that takes longer than about 0.5 s it is cut, the answer is thrown away, nothing is marked, and the next hook does the same. With a comparison slowed by 0.5 s, 12 of 12 hooks took 0.85 to 0.9 s, in the fresh store too; with 0.3 s only 1 of 12.

B. A hook with nothing to say records its contact before it answers, and so waits for the store's writer. While an edit rewrites all keys that is 0.4 to 1.6 s. This is the likely source of the hooks cut at 1.8 s.

That the Cezar checks are in the loop A is inferred from the pattern of their times (0.3 and 0.6 s, the two cuts); their logs hold no line that proves it. Rows 616 and 620 make B rarer and the comparison shorter, they do not end the loop. Repairs: 623, 624, 625.

## 618. The first edit after two quiet minutes rewrites every key

Found in row 616. After 2 minutes without work the daemon closes its test runners. The engine then withdraws every key at the first edit (`assembly/writer.rs`, the `quiet` branch of the watch step sets `force_withdrawal`), whatever the writer knows. beta.56 does it too. The cost is that of row 616.

Done when: after a rest of the runners the engine proves that the installed packages and the test list are as before and withdraws only what the edit reaches; an install, a new test file or a changed config during the rest still withdraws all, each with a test that fails without its check.

Built (@6524.27, 2026-12-25, `c9554abff0`..`c45f75e229` on row 620, 71 engine lines added and 12 removed). The last list holds while the runners rest and no look at the disk finds a change; the look that finds the edit must explain every path it was told about, with the same settings, installs and Node. One edit 2.5 minutes after the last, 2,471 files: 1 key withdrawn and not 2,471, 7,640 rows and not 296,630, 35 MB and not 92; the other keys are never gone (before: 1.3 to 1.8 s here, 7.6 to 11.9 s with a remote runner). The result does not come sooner: that is row 626. Installs, new, renamed and deleted test files, configs, a changed ignored file that a test reads, another Node, a branch change, pytest and containers still withdraw all. Where a script or a version manager's shim starts Node, an edit after a rest still takes all keys. No single check for the Vitest config, the setup file or the policy can be shown alone: several hold each at once.

## 619. A narrow edit writes a row for every test file

Found in row 616. An edit that reaches one test still writes 7,640 rows and 29 to 38 MB at 2,471 test files: the revision number in the row of each test file, which a trigger counts twice more. As in beta.56.

Done when: the rows a narrow edit writes grow with the tests it reaches and not with the repository, or the reason they cannot is written down.

## 620. With a remote runner every edit rewrites every key

Found by @6524.27 while on row 618 (2026-12-24), read in the code: the check that allows a narrow answer (`can_confirm_refresh`) accepts only runners on this machine. With a live remote runner every ordinary edit therefore withdraws and writes every key again, also without any pause. A repository that runs its tests on a remote machine, as in the Cezar checks, pays the cost of row 616 at each edit.

An edit says nothing new about the remote machine, and what it can change is on the local disk, so the same facts can carry the narrow answer. The remote Node, platform and install are reported again at the next listing or start; another answer must replace every key before a result of that run is saved, also with row 594, which saves a remote run without a new listing. Python on a remote machine and containers stay as they are.

Done when: with a live remote runner one ordinary edit withdraws only the keys it reaches; another remote Node or install, a reconnect in the middle of a run and a changed set of sent files still withdraw all, each with a test that fails without its check; the time from the edit to its result and of the next hooks is measured before and after at 2,471 files.

Built (@6524.27, 2026-12-25, `c9554abff0` on row 616, 11 product lines without comments). Real ssh to another user on the same machine, 2,471 files, median of 9 edits: keys withdrawn 2,471 before and 1 now, rows 296,631 and 7,641, bytes 91.5 and 28 MB, longest write 418 and 95 ms, edit to result 2.42 and 1.98 s, with row 594 merged 1.35 s. New, deleted and renamed files, a changed ignored file that a test reads, package.json, a lock file, squeal.config.json and every edit beside a pytest lane still withdraw all. With another Node, processor type or install on the remote side nothing is saved under an old key, also with row 594. The first edit after a daemon start still takes every key once, with row 594 the first two.

## 621. A deleted folder and a computed import without coverage keep an old pass

Found in row 609 (@6524.34, 2026-12-25); older than the betas. (a) With coverage switched off, an edit of an existing file that a test imports by a computed name keeps the old pass; with coverage on, the default, it is caught. (b) A test that found a folder (`existsSync` true) does not notice when the folder goes away.

Done when: both cases run the test again and tell its failure, each with a test that fails before; no result of another state is dropped.

Two betas (2026-12-25): the computed imports need no version raise and go out first. The folder part changes what a run records as read, so it raises the recorder's version from 8 to 9, and every saved result of an observed file runs once more; it goes out last, together with any other row that needs a raise, so that this happens once.

Built (@6524.34, 2026-12-25, `cez/60735288-computed-imports`): `839f395bde` computed imports, `a6edaeb410` with `532450dac1` the folder and the raise. Real program, 11 cases: 8 wrong passes before, none after. Rows 603, 611, 613 and 562 need no raise, so nothing shares this one yet.

Order for the betas, tried once on beta.76 as `cez/60735288-stack76` (top `6568f45a7a`, bundles built at every commit): 609, 621 part 1, 598 with its join to 560 (`6e1713cafe`), 614, 621 part 2. The stack has 598 and 614 before 621 part 1; the other order gives the same tree without a conflict in any source file, and only the bundles in between must be built again. On the top: engine sets 398 of 398 on both Nodes, `test/runners` and `test/keys` green after two test repairs, key-format green. `a35ab3b5b8` (a test case that differed from itself) goes with the first of them. Left open: with `isolate: false` on Vitest 5 a module that another test file of the worker has loaded by its plain name may be missed; a computed import by an alias or package name that finds no file names no path; `squeal ci record` without coverage does not hold computed imports.

## 622. An edit soon after a start can still wait 14 to 26 seconds

Measured by @6524.35 (2026-12-25) after the speed part was moved to beta.68's line: 2,400 Vitest files, 8 processors, 300 files stale at the start, three rounds in turns.

| | before | with 559 and 560 |
| --- | --- | --- |
| first result after a start on a used store | 138, 115, 143 s | 3.3, 2.2, 1.8 s |
| all files current since the start | 167, 133, 166 s | 109, 160, 127 s |
| typical edit after the background work | 2.5, 2.6, 2.5 s | 2.3, 2.9, 2.2 s |
| typical edit soon after catching up | 1.7, 1.9, 2.0 s | 3.0, 2.7, 2.5 s |
| shared file, first of 8 results | 2.3, 3.4, 3.3 s | 3.2, 2.8, 2.3 s |
| file that every test imports, first result | 5.3, 7.6, 5.2 s | 6.0, 2.5, 5.0 s |

Left: one edit in each quiet round waited 14 to 26 s soon after the start, probably for the full look that follows the first part, and ordinary edits in that time are about 1 s slower than before.

Done when: the waiting time is named by parts; an edit made during the full look does not wait for its end; the longest wait of three rounds is measured beside the version before it and the stable.

Built (@6524.35, 2026-12-25, `183032fdbb` with the red test `807bad9297` on beta.76's speed branch, 57 lines added and 46 removed in two source files). The runner was asked which files an edit reaches before it had read them, and read all 2,400 for one answer in one call of 7 to 13 s that no next edit could end: 7.5 of 8.5 s and 12.6 of 13.5 s of the two traced edits. The walks now come first, 32 at a time, and give the answer. Local runner, 2,400 files, three rounds in turns, before / with this / stable 0.1.812: longest edit after a quiet start 1.3, 0.9, 6.2 / 1.0, 0.7, 0.9 / 5.2, 6.2, 23.1 s; second edit with 300 stale files 6.9, 0.7, 0.6 / 0.5, 0.5, 0.4 / 0.2, 0.2, 0.4 s; ordinary edits later 0.84, 1.11, 0.81 / 0.72, 0.60, 1.13 / 0.45, 0.35, 0.54 s, no gain there. The figures were taken with the remote half still in the build. That half is dropped, row 626 does its work. On Node 22.19 nine tests about a project's own Node fail in the author's sandbox with and without this change; the cause is not known.

## 623. A hook with only a silent mark to write goes the slow way

Loop A of row 617. If the hook has no line to tell and its only marks are recorded passes that are no news, the quick path writes them itself, after the writer has checked that the rows are unchanged, without a look at the disk. The mark says that this recorded pass is known, not that the files are current: a later failure is told as before. A pass after a told failure is news and stays on the way with its proof.

Done when: with a comparison slowed by 0.5 s a hook with nothing to tell takes less than 0.15 s at the median (0.86 to 0.9 before); a failure between the read and the mark is told once; every kind of news is still told exactly once.

**Handed over (@6524.25, 2026-12-25), `23d11628d4` on beta.68, branch `cez/60735288-used-store-hook`.** A tool hook that finds only new passes marks them itself, without the engine or the disk; the writer reads the same rows again unless nothing was committed since, and leaves the mark out if they differ. Hooks over 250 ms while passes keep arriving, +500 ms: 12 of 12 before (median 863 ms), 1 of 12 now (158 ms), 0 of 12 with row 624 (63 ms); on a used store 12 of 12 (976 ms) and 0 of 12 (78 ms) with both. A pass that becomes unknown and passes again still needs the full read, and so do a new skipped check and a told check that is gone: row 625. Daemon library 772 of 772. The CLI's `update::` tests did not really run on the sandbox; CI has to show them.

## 624. A hook with nothing to tell waits for the store's writer

Part B of row 617. The hook hands in its contact and its marks and answers at once. If they are lost, the next hook writes them again.

Done when: beside a rewrite of all keys no quiet hook waits for the writer; the next hook, a Stop, a second session and the end of the daemon in the meantime lose no message, tell none twice and start no idle waiter for a session that works.

**Handed over (@6524.25, 2026-12-25), `ae1eaf3a56` on row 623.** A hook that has only its time of contact to store answers at once, and the store takes it when it is free; at most one such write waits per session. A hook that begins a turn, a child that was leaving and every mark still wait. While another process holds the store for 4 s hooks answer in 0.04 to 0.2 s. After `kill -9` or a stop in that time the session is kept and the next failure is told once; the waiting contact is lost, and the time of the hook before it stands. Daemon library 778 of 778. Two hooks beside a busy writer still took 414 and 838 ms while it was not writing; the cause is not known.

## 625. News beside a slow comparison costs half a second

Part three of row 617. A Read hook counts as an edit until the quick path clears that, so the way out of row 549 (compare once, after the read) stays closed. If the last comparison took longer than a hook can give, the hook should tell what is recorded at once and compare only now and then, so that a change to UNKNOWN is still told. Not before the checks of 623 and 624.

Done when: a hook with news takes at most 0.2 s more than one without beside a comparison of 1 s; the proof before a message is unchanged.

Built 2026-12-25 (@6524.25): `770a871fb9` and `bc8f25cf5d` on 624, the same two on 640 as `1324b24ce9`, `7dfc95a333`. One hook for each agent and worktree takes the time of the proof (at most 1.5 s), the others pause it for 30 s and tell other news from the record: a failure with "workspace not confirmed", a fix only with row 607's proof. Generated store of 539 MB, one tool hook a second, hooks over 0.25 s: UNKNOWN with git +0.25 s 13 of 35 before, 1 of 30 after (stable 1 of 30); +0.45 s 17 of 45, 1 of 45 (stable 2 of 45); failures and fixes with +0.5 s 8 of 61, 3 of 61 (stable 13 of 60). None cut. The hook that tells the UNKNOWN takes 0.9 to 1.3 s, so the 0.2 s of the board row is not met by that one hook. Daemon tests 797 of 797 on 624.

## 626. With a remote runner the first edit after a rest waits for the whole repository

Found by @6524.27 in row 618 (2026-12-25): after the runners rested 2 minutes, the first edit has its result after 22.2, 14.5 and 23.3 s with a remote runner, and after 2.2 and 2.9 s with a local one (2,471 files). 15 of the 22 s are one question. For a local runner the engine answers "what does this edit reach" from the import walks it kept (`scan.rs`, `cache.affected`); `remote/discover.rs` always asks the new lane, which reads the repository for it. Row 622 meets the same question soon after a start.

Done when: after a rest the first edit with a remote runner has its result within 1 s of the time with a live one; a random test finds no file that the runner reaches and the walks do not; both times are measured beside the version before and the stable.

Built (@6524.27, 2026-12-25, `e50a6d271f` on row 618, 77 product lines added, 52 removed). The engine answers from the imports it keeps of every test file, as it did for a runner on this machine; the runner is asked after an edit of a config or setup file and when it sends no imports. First edit after 2.5 quiet minutes, remote runner, 2,471 files, 5 rests each, in turn: 11.1 s with 620, 9.4 with 618, 3.6 (3.3 to 6.1) with this. 800 random rounds against the real Vitest and node:test gave the same answer; one gap found there (a changed snapshot) is repaired. Of row 622 only the local half (`183032fdbb`) is still needed; the merge of both is described in @6524.27's hand-over: `reached` and `affected` from 626, the import line of 626 in `scan.rs`, `&& pick.is_none()` at both conditions after the walks in `discover.rs`.

## 627. A refused Stop records no end of the turn

Found by @6524.37 in row 608 (2026-12-25). When the store or the engine refuses the fast Stop for a moment, no end of the turn is recorded, and neither the slow Stop nor the waiter has anything to tell: 3 of 40 Stop pairs with beta.56 and 4 of 40 with row 608, release packages at 4 at once.

Done when: the fast Stop asks again inside its own time while its turn is the same, and never after a lost answer; the end of the turn takes no longer than its limit today; 40 pairs of release packages lose nothing, beside beta.56 and the stable; the silent case with a daemon that just starts has a named cause. Goes out together with row 608.

Built (@6524.37, 2026-12-25, `daf00451f8..07bf103ab7`, about 230 product lines with comments, on 608's second attempt). Three causes of a silent fast Stop, each with a red test: it met the slow Stop's write and was refused as busy; beside a daemon that has just started it counted the wait for the engine as reading time and saw no room for a second look; its first answer named no engine, and every later question without one was refused after the project was registered. Release packages, four at once, without a waiter, rounds that told the failure: live daemon 20 of 20 (608 19, stable 20); a daemon just starting 35 of 40 (608 12, stable 30, beta.56 0). With a waiter every version told every round. Fast Stop, middle: 0.44 s live, 1.34 s just starting (stable 0.11, 0.61), longest 1.81 s.

The two findings of the 608 review: (1) a slow Stop alone beside a dead daemon is silent with and without a held store, in beta.56 too; the next prompt tells the failure in 10 of 10. In Claude Code all three hooks start together. (2) No message came twice in 1,000 rounds. A failure told after its fix was on disk: 7 of 150 with 608, 3 of 150 with beta.56, 52 of 150 with the stable in one loop; 1 of 200, 1 of 200 and 18 of 200 in another. The Rust text says "stale" and "workspace not verified" there. Decided (@6524): kept, since the message says what it does not know and the stable does it more often.

[Review](../reviews/row-627.md) of rows 608 and 627, 2026-12-25: PASS on `07bf103ab7`. No harm in 40 rounds with a live daemon, 40 with a fresh one, 100 with a fix around the hooks, 20 with a held store and 20 with a refused start; nothing told twice or falsely. In none of its setups did the base, beta.65, lose a failure either, and its test of a waiter alone woke nobody, with or without a lock. So the gain is shown by the author's red tests and runs beside beta.56 only (@6524): before it goes out, one run without a waiter, beside a daemon that just starts, against beta.82.

## 628. After a rest, a Node from a shim costs every key

Found in row 618 (@6524.27, 2026-12-25). Squeal takes the first `node` on the PATH of whoever starts it, or the real binary when the repository pins one exact version in `.node-version` or `.nvmrc`. nvm, fnm and mise in an activated shell give the real binary. mise's shims, Volta and asdf give a script or a link to their own program, which may pick another Node, so the first edit after two quiet minutes withdraws every key there, as before row 618.

Done when: after a rest the shim is asked once which Node it picks, within a limit, and the same Node leaves the keys that the edit does not reach; another Node, a failing or a slow shim withdraws all; measured with the real tools and with a version switched during the rest.

Built (@6524.27, 2026-12-25, `61bb6ef633` on row 626, 118 source lines added; tests also `46eaa020dc`). The look that finds the edit asks the shim once, with the folder and variables of the runners, at most 1 s, and compares version, platform and architecture, for node:test also the whole build, with what the keys of the last list hold. Real mise shims, Volta and asdf, 40 files: 1 key withdrawn with the same Node, all 40 after a switch and after switching back; before it 40 each time. 2,471 files, two rests each: 1 key against 2,471, 7,640 changed rows against 296,630, edit to result 2.6 and 3.0 s against 2.8 and 4.1: results stay valid and little is written, but nothing is much faster. The question takes 30 to 53 ms, 207 ms the first time. All keys still go with a node:test project that has its own `node`, `cwd` or `env` and a shim, and with a remote runner whose Node is not the one the shim starts here. On a slow sandbox some hook tests with a clock stayed red; whether they do without this row is being checked there.

## 629. A random name in a failure message makes the failure look new

Found in row 621 (@6524.34, 2026-12-25). A test that fails with a random name in its text, for example the letters of a `mkdtemp`, gets another fingerprint at each run, so the same failure is told as changed each time it runs. `src/core/state/fingerprint.ts` masks other changing parts, not such letters; the stable has it too.

Done when: the same failure with other random letters of a temporary name keeps its fingerprint in both implementations, and two failures that differ in a real name keep two.

## 630. A tool call before an edit can wait 1.8 s during the full look

Found by @6524.35 in row 622 (2026-12-25): soon after a start the hook before an edit can hold the agent for its whole budget while the engine looks at the whole tree, with and without row 622. The edit times of row 622 do not hold this wait.

Done when: the wait is named by parts; during the full look a hook before an edit takes no longer than at rest plus 0.2 s, or the reason why it must is written here; an edit made in that time still counts.

Diagnosed (@6524.35, 2026-12-25): the hook asks the engine for a fresh comparison with its whole time (`before/peek.rs`, `Command::Fresh`), the request joins the listing (`registration/drive.rs`, `join_listing`), and it is answered when the listing ends. 2,400 files, hooks in a row after an edit that started the daemon: 1804, 1805, 1804, 1593 ms, then 74 to 197; stable 63 to 304 throughout; the hook after a tool 345, then 21 to 25 ms. Not 623 or 624. Repair in row 634: ask the store first, and read the recorded results when the engine does not answer in a short time.

## 631. An edit's own test can wait two minutes when a second edit follows at once

Found by @6524.35 in row 622 (2026-12-25), older than that row: if a second edit arrives before the tests of the first one have started, the first edit's own test can fall into the catch-up queue, which waits for two quiet minutes. A failure that the first edit causes is then told late.

Done when: a red test shows it; the tests that belong to every edit since the last started group run with the edits, not with the catch-up; the number of tests that an edit starts stays within its limits; measured with two and with five edits within a second, beside the version before and the stable.

Built (@6524.35, 2026-12-25, `183032fdbb..bf9ecae75d` on row 622). Two causes: (1) as described; the choice of an edit's tests is now kept until one is published whole. (2) The first edit often starts the daemon and then counted as older than the start, so beside a second edit its own test waited for the full look. With fewer than ten changed files each is an edit now; that changes the rule of row 560 on purpose. 2,400 files, longest wait for an own test, median (worst), with this / before / stable 0.1.812: two edits 150 ms apart that start the daemon 1.2 (1.6) / 21.6 (32.0) / 11.0 (11.3) s, five 1.6 (2.2) / 11.4 (35.7) / 9.6 (15.5); at rest two 1.8 (2.6) / 1.7 (1.8) / 0.8 (1.4), five 2.1 (2.2) / 2.8 (122.2) / 1.0 (1.9). No file ran twice; the stable ran each own test twice. Five edits within a second start each one's own test and up to `tierSize` others for all together. Not repaired: a killed daemon, row 636.

**Open question (@6524.25, 2026-12-25).** `bf3503415f` keeps an overtaken test with the edit only if its run was an edit run. If the first run was a background or catch-up run, which the first run of a test without any result can be, the test still waits two quiet minutes. Seen in beta.76's check with `pid-file.testkit.test.ts`; the store does not keep the kind of that run. To be shown by a forced case; the stable waits there too.

## 632. Pauses between the runs of one edit

Found in row 600 (@6524.26, 2026-12-25), 2,000 test files, an edit that 25 of them read, 7 runs, mean of 8 edits: 1.14 s in the pauses between the runs, stable about 0.1 s per pause.

1. 0.30 s: the engine has nothing to start until `status --wait` names the files. It names them only after a look in which nothing moved, tries again after 60 ms and then once a second. New since the hook answers in 30 ms (row 577), as the command now starts before the listing is ready.
2. 0.20 s: the pool answers the next batch with "wait" and the engine asks again up to 25 ms later, sometimes twice.
3. 0.56 s: two looks at the whole tree after every run. Not to be built before it is written down what each look proves and which change only the second one catches.

Done when: 1 and 2 are repaired without a check less, no wake-up is lost and the idle processor time is unchanged; the edits of row 600 are measured beside the version before and the stable at one boundary; 3 is decided.

Correction (@6524.26, 2026-12-25), by traces: (1) was not "something moved". The first look of `status --wait` had 750 ms for everything, a bound that is meant for a sleeping remote; a refresh after an edit takes 300 to 680 ms at 2,000 files, so its last question ran out of time and the command slept a second. Repaired in `76548e8238`: the bound covers the refresh only, and a refresh without an answer is asked again at once. (2) needs no repair: the pool does wake the engine; the time went into its small lock files on a slow disk (7 to 27 ms, 1.1 ms with them in memory, as in a normal Linux session). The benchmark keeps them on disk for both sides.

**Second cause (@6524.26, 2026-12-25), not final.** The row is now `76548e8238`, `1d6c3d1d5f` and `43f9de5d99`. The naming of the readers was late for two reasons: the first look had too little time for its proof, and results that landed during a look made it wait a second. The first commit alone does not help: a gap of 0.7 s in 3 of 12 edits, against 1 of 12 in `19528162af`; with both 0 of 12. Edit that 25 files read, saved, 2,000 files, median: base 4.38 s (16 edits), this row 4.12 (12), stable 4.46 (16); the gain is small because the gap was rare in these legs. In one leg three edits started their first test 3 s late; whether the base does that too is being measured.

**The two whole-tree looks after a run (on paper, nothing built).** Look 1 starts after the last test ended and proves that nothing the run could have read differs from its key. Look 2 comes after the comparison of settings, packages and Node and proves that nothing moved meanwhile, 25 to 50 ms at 2,000 files. Look 2's test contains look 1's and is nearer to the write, so if one goes it is look 1; no way to a wrong pass was found, only a longer time in which a true pass is saved while the tree has just moved on. Look 1 saves work when an edit of a settings file falls into that time. Decided (@6524): nothing goes in this row; it gets a row of its own only if a typical edit saves about 30 ms or more. Measured then: a typical edit has 1 run in 11 of 14 cases, look 1 costs it 19 to 37 ms (median of four legs) of 770; an edit that 25 files read has 7 runs, 136 to 219 ms of about 4,400. So both looks stay.

**Order.** Rows 632 and 635 touch the same lines, so they are one line of commits and two betas: first `76548e8238` with row 635 (`c09047bbfe`), then the two later commits, adapted to it, on `cez/60735288-wait-632b`.

**Final numbers (@6524.26, 2026-12-25, `272ad7f73b`).** 2,000 test files, two legs per version in turns, no wrong result in 108 steps. An edit that 25 test files read, median and slowest tenth: 3.68 / 5.45 s before, 3.77 / 4.20 s now, stable 4.04 / 4.48 s. A typical edit: 0.68 / 1.63, 0.69 / 1.56, stable 0.72 / 2.23 s. The medians are equal within the noise. What goes away is the long pause: before, 1 of 8 such edits had one of 0.79 s, now none is over 0.09 s (0 of 12 in the legs before, against 3 of 12 with the first part alone). Idle processor time was not measured; no timer was added. The CLI and workspace suites pass on both Nodes; two pytest stop tests did not run on Node 22, for want of a Python in the sandbox.

Open: in 1 of 15 legs three edits had their first test only after 3.0 to 3.5 s, 4 to 9 s after the step before (seen on `43f9de5d99`, never again). Cause unknown.

## 633. A session start with an empty text on a slow machine

Found by @6524.27 (2026-12-25): the test `large`, run alone on a sandbox with a slow disk, got no text at the session start in 4 of 10 runs (3 at startup, 1 at resume), and in none of 134 runs on other machines. The cause is not known; rows 604, 603 and 611 were not in that build.

Done when: the cause is named by time marks; the count of the published beta, of beta.76 and of the stable on the same machine is written here; a session that starts on such a machine gets its text, or the reason why it cannot is in the notes.

Counted by @6524.27 from the log (2026-12-25), release builds, silent starts of 10 at a quarter of a core: beta.72 7, beta.76 8, row 628 8, row 628 with row 604 2, the stable 0. Why 604 still leaves 2 is being looked for.

**Cause (@6524.27, 2026-12-25).** At a session start the hook reads all recorded checks in full twice, for the proof and for the answer. If the second read does not fit into the hook's time, the hook ends with nothing, and no log line says so. It is old and not from row 628. Row 604 (beta.78) limits the proof but not the second read. Half a core, debug builds: 10 of 10 silent for beta.72, beta.76 and row 628, 0 of 10 with 604. The four silent starts of the nightly that ended after 1.0 to 1.7 s have another cause that nothing names; a registration behind a long write lock would be silent too.

Decided (@6524): on beta.79 a limit for the second read with a short true text, and a log line that names the part that ended a silent start. Reading only once is row 645.

**Built (@6524.27, 2026-12-25): `26a4a4f8cb` the fix, `2c5775a93e` the log line.** A second read that runs out of time gives the short text, and the first tool call tells once what it left out. Decoding the results and building the status looked at no limit either; now they do. The late read is forced by a pause point: 4 of 8 tests red before, 8 of 8 pass. Starts without a text, 20,000 checks, 40 starts per build: half a core 0, beta.79 1, stable 1; a quarter of a core 0, 0, stable 35. The counts are too small to prove it; the forced tests do. All 17 test targets of the daemon pass on both Nodes. One CLI test failed once and is being repeated.

Still silent: five reads that all disagree (now with a log line), a client that gives up between two requests, a registration that waits for the write lock to the end (now with a log line). For the last one a fixed text was considered and declined (@6524): the agent can do nothing with it, and the next prompt registers the session and tells the state. At half a core nearly every start gives the short text where the stable gives the full one; row 604's rule asks for twice the expected time and could now be relaxed, together with row 645.

The third level is complete: at 40% of a core 0 of 40 starts were silent, beta.79 1, the stable 5. The CLI tests on Node 22 pass 92 of 92 on both builds.

## 634. The hook before an edit does everything before it knows whether there is news

Found in the benchmark of `19528162af` (@6524.34, 2026-12-25): the only typical value that is clearly worse than the stable's. 71 against 53 ms with 500 files, 205 against 67 with 2,000. Two comparisons with the disk of about 15 ms each and about 50 ms to read the results from the store. The hook after a tool had the same three parts until row 577 let it ask first whether there is anything to tell (5 to 7 ms).

Done when: the hook before an edit asks the store first, by count of comparisons and not by time; nothing is told less, and its other work (the mark that an edit follows, contact, registration, start of the daemon) is as before; p50 and p95 with 500 and 2,000 files stand beside the version before and the stable.

Beside it, not started: the first hook after an edit that still has an earlier fix to tell takes about 200 ms (stable 80), twice per session, because it waits 145 to 173 ms until the daemon has taken the new edit in.

Built (@6524.34, 2026-12-25, `197869f7f8`). The first 12 s after a start with 2,000 files, 3 rounds, hook before an edit, typical: stable 84 to 95 ms (slowest 385 to 651), `19528162af` 1,810 ms each time, this row 24 to 57 ms (slowest 89). A recorded failure is told by the first hook in the stable (0.28 to 0.33 s) and here (0.57 to 0.96 s); `19528162af` does not tell it within 12 s. Whole daemon suite on Node 26: 793 of 795; the two were expectations of the old way and are corrected, the suite runs again.

## Benchmark of beta.76 with row 600, `19528162af` (@6524.34, 2026-12-25)

Against the stable code of the same commit, boat.dev, four processors; the full reading and the scorecards follow. Every verdict right and no message missed in `ref` (3 pairs), `wt-3` (2), `load-50` (3) and `size-l` (2 of 3). Rust / stable: edit to verdict 1.32 / 1.50 s, 1.35 / 1.84, 2.01 / 2.14, 2.14 / 2.34; hook after a tool 14 / 67 ms, 22 / 155, 35 / 142, 19 / 111; idle processor time 0.44 / 0.47%, 2.1 / 2.4, 0.58 / 0.82, 0.45 / 0.75.

`stress`: the Rust leg failed as with beta.46, since the last edit, which reaches all 500 files in each of six worktrees, was not finished after 300 s (296 to 496 of 500 pending per worktree). Nothing false was told. The stable did not finish it in 300 s either, in none of the recorded runs of 13 and 21 December. Beta.46 got further (about 1,220 files against 350) because it ran the tests at normal priority (row 601); its numbers under load are no target.

**Handed over (@6524.34, 2026-12-25, `4277fcff89` on 623 and 624).** Whole hook before an edit, middle and slowest twentieth, in ms: 500 test files 12 / 67 (stable 49 / 82, before 71 / 95), 2,000 test files 12 / 51 (stable 56 / 96, before 205 / 266), two legs each, before the join with 623 and 624. After the join, in the first 12 s after a start with 2,000 files and nothing to tell: 41, 19, 22 (stable 111, 100, 120, before 1,810 each time), slowest hook 72 (stable 643). With a failure on record it is told 1.1 s after the start, as with the stable; before, not in 12 s. That one hook takes 573 to 595 ms (stable 302 to 341): row 647.

One thing changes: the old read also made the engine look at the disk; now the file watch and the look at most 30 s later do. The daemon suite passes on both Nodes but for `growth::a_file_that_grew…` on Node 22, which fails under load on the base too. The older `fast::` tests of the first Stop fail now and then on this host on the base too (7 of 46 rounds; 6 of 62 here): they ask once and take "engine changed" or "store busy" for a fault.

## 635. A wait for a result asks for the queued tests only once

Found by @6524.34 in the benchmark (2026-12-25, `size-l`, 1 of 11 Rust legs of the day): `squeal status --wait 60000 <file>` ended after 60 s with 17 of 25 files queued and the line "readers not moved up: operation would block". After an edit that many tests read, 8 files run at once and the rest waits for 120 quiet seconds or for somebody who asks. The daemon refuses that question while it is not ready (`move_up` in `assembly/groups.rs`), and the command asks once for each wait (`status_wait/ask.rs`). So nothing ran for the whole minute. Nothing false was told. It is a race that a larger repository meets more often; the code is from the beta.5 line, so every published beta has it.

Done when: a refusal because the daemon is busy is asked again within the wait, a refusal that stays is named, a red test shows the first refusal and a verdict after it; nothing else is asked twice. On top of row 632, which changes the same place.

Built (@6524.34, 2026-12-25, `c53ba331cc` on `76548e8238`, red tests `1a53ca8eba`). Row 632 alone does not close it. A second half was found: the daemon also takes a question at a revision that it has just left, and moves nothing, so an edit during the wait lost its readers without any line. Now a busy daemon is asked again at the next look, never after it took the question at that revision; a new edit's readers are asked for at the new revision; another refusal is told at once; a daemon that is busy to the end is told at the end. `status --wait <test file>` asks for a named own file only once in the same way and does not tell a refusal: repaired in the same row before the review. `squeal run`, `run --lint`, `status --at` and `retry` already repeat.

Second part (`8ec5c3938b`, `c09047bbfe`): the request for named files repeats on busy in the same way, once taken never again in that wait. A named file of a manual group had nothing else that held the wait: with a busy daemon `status --wait <file>` ended at once with exit 3 and no line. The two questions are apart, and each still busy at the end has its own line. The tests of the wait pass 57 of 57 on both Nodes.

## 636. After a new start of the daemon an edit's own test waits for the full look

Found by @6524.35 in row 631 (2026-12-25): the daemon was killed 0.1 s after two edits and started again by a session. Longest wait for an own test 26.4, 13.3, 8.7 s, stable 1.7, 5.0, 3.7. No result was lost. By reading: the killed daemon had saved the new file hashes, so the next one finds no change and makes no first part, and the queued rows do not say which came from an edit.

Done when: it is written down how the stable does it, whether a new mark in the store is needed, and how often it matters (a stop and a start, an update with an open session); then a repair if it is small.

Diagnosis (@6524.35, 2026-12-25). It is a loss, not a delay. With the default `baseline.onStart` (lookup-only) the edit's test never runs: the first numbers came from a project set to lookup-then-run-missing, which hides it. Three red tests on `bf9ecae75d`: the daemon killed right after it stored the edit, stopped in order at that point, and killed after the listing. The next start lists the file as not current and runs nothing. The hand-over at an ordinary stop knows only tests already queued or running. The stable writes a `queued` mark with the edit and looks up the stored revision at the start (`src/core/scheduler/handover.ts`). Exposed time, from the code: from an edit until its test starts, 1 to 2 s at rest, the whole look while a full look runs (9 to 36 s), so an update just after an edit can hit it.

Repair in work, without a mark or a schema change: a test is an edit's test at a start if it has no result at its present key, reads a path of a stored revision and its last run began before that revision; a revision of ten or more paths makes catch-up. Open for the hand-over: weeks of small untested revisions in a long-used store must not all start at once.

**Built (@6524.35, 2026-12-25, `197f2f33d4` on row 631).** A start looks at the last 64 stored revisions; ten paths over all of them together, newest first, count as edits, the rest is catch-up, and all of it goes behind an edit made now. Restart to the result of the edit's own test, 2,400 test files, three rounds, in seconds: stop at rest 0.9 / 1.2 / 1.1 (before: never; stable 4.1 / 4.8 / 4.8); stop during the full look 0.7 / 1.6 / 1.4 (before: never); daemon replaced during the look 0.8 / 1.8 / 2.1 (before 10.7 / never / never). "Never" is: not within 8 s after the full look. The query costs 1.4 to 1.7 ms, 28 to 38 ms in the worst store built. The first numbers above (26.4, 13.3, 8.7) are withdrawn: that script did not find the Rust daemon's process. Nothing runs when the edit was undone, when another worktree has the result and this one has none, or when no last run is known.

Limits: an undone edit followed by a change of environment can cause one extra run; paths that are not UTF-8 are not covered; a sleeping remote is not woken by such an edit. A kill while the test runs is row 648. This also answers row 416.

## 637. After a break of hundreds of tests, most "recovered" messages come minutes later

Found by the nightly check of beta.70 (@6156, 2026-12-25, large used-store benchmark, 2,550 test files, two worktrees, 4 vCPU). An edit broke 425 tests, twice, in the new worktree. The first message after the fix named 136 as recovered; the other 289 were told about 2 minutes after the fix the first time and about 25 minutes the second time (the script made few or no tool calls in that time). Stable told its rest after 40 s and about 7 minutes. No message was lost and none was wrong.

The same nightly, in short: beta.70 is the first beta that passes this benchmark (36 of 36 edits, 16 of 16 alerts, longest store lock 17 s; stable 35 of 36, 440 s, failed). Slow there: the first start message in the known worktree after 54 s, on the twelfth ask (stable 2.9 s; row 633 and the used-store rows), and 19 of 38 hooks before an edit used the whole 1.8 s (row 634). From now on a failure of a beta in this benchmark blocks by the nightly's rules. Eight macOS tests fail (macOS is deferred).

Done when: it is known whether the 289 waited for their runs, for the next tool call or for a limit of the message; then a repair if they waited with a result already there and a tool call to tell it.

## 638. `squeal run` asks the daemon every 35 ms while it waits

Measured in the benchmark of `19528162af` (@6524.34, 2026-12-25): in the project with six busy worktrees the command `squeal run --all` uses 18.6 s of processor time itself, the stable's 1.4 s; with one worktree of 500 test files 1.0 s of 43 s. While it waits it asks every 35 ms (`squeal-cli/src/run/live.rs`).

Done when: a wait longer than a second asks at a longer pause, the end of a run is still shown within a quarter of a second, and the command's own processor time is no more than twice the stable's.

Built (@6524.34, 2026-12-25, `50cfe796c2` red with 71 questions in 2.5 s, `3d03d5a750`): after its first second a wait looks each 200 ms and only in the store; the daemon is asked once a second whether it still runs and holds nothing. Tests of `run` and `status_at` 108 of 108 in both Node orders. Processor time and the time from the end to the return are not measured yet.

**Measured (@6524.34, 2026-12-25, `19528162af..3d03d5a750`).** After the first second the command looks every 200 ms, only in the store, and asks the daemon once a second. `run --all`, own processor time before, now, stable: 500 files 18.1 and 13.2, 3.5 and 4.0, 4.4 and 4.0 s; 2,000 files (one round) 63.0, 11.4, 12.5 s. It returns 0.4 to 0.9 s after the end of the run, the stable 0.8 to 1.5; "within 250 ms" was never true of either, so the condition is now "no later than the stable". The suite on both Nodes: one cold first pass failed three `first_edit` tests and one `codex_forwarder` test, not repeated in three rounds beside the base; the review looks at them.

## 639. With six worktrees the daemon uses six times the stable's processor time

Same benchmark, one leg a side on two machines: 212 s against 34 s (beta.46: 157 s). 46 s fall in the about 100 s in which five worktrees join, then about 12 s a minute during the edits against about 4. In every other part of the benchmark the Rust daemon uses less than the stable's. The cause is not measured.

Done when: a trace names what the time goes into, for the joining and for the edits; then a repair by what it shows.

**Correction (@6524.37, 2026-12-25, checked in the raw files by @6524): the factor is about 1.6, not six.** The stable runs one daemon for each worktree, and 34 s is the largest of them with its store process. All six use 122.6 s and the store process 7.0, together 129.6 s; the Rust daemon, which also writes the store, 212.3 s. The "4 s a minute" for the stable's edits has the same fault. Whole clone: tests 741 s against 487, commands and hooks 158 against 107. The same sum is too low for the stable in every cell with several worktrees. A paired run on one machine is under way.

**Pairs on one computer (@6524.37, 2026-12-25), beta.82 with 654;** 12 steps, broad edit cut at 300 s. The earlier "no excess any more" compared two computers and is withdrawn. Processor seconds, stable / Rust, computer B (stable first) and Q (Rust first; then the control `19528162af`): daemon and store 89 / 112 and 45 / 82 (control 81); tests 362 / 450 and 203 / 346 (314); commands and hooks 65 / 119 and 28 / 84 (85); all 515 / 681 and 276 / 513 (480). Edit to result, median: 6.5 / 5.7 and 3.0 / 4.5 s (5.5). Join of the five worktrees: 21 / 65 and 9 / 38 s (43; row 598). Highest memory 2,002 / 1,315 and 2,163 / 1,451 MB. No leg finished the broad edit.

Where it goes: in the broad edit Rust starts twice as many test processes (919 against 434 on B), at the same price for each. One waiting `status --wait` uses 14.5 s in 300 s, the stable's 2.3: row 642. In the daemon the coverage pass is the largest item, 13.4 of 37.5 sampled seconds. Open: whether test runs were thrown away; a leg with a limit of 900 s runs. Next 642 in the same cell; nothing is built for this row before.

**Correction and first causes (@6524.37, 2026-12-25).** The totals and process counts above cover unequal times: the bench stops 4 s after the last wait with the stable and 129 s after it with Rust. Up to the same point, stable / Rust: 481 / 550 CPU s and 433 / 761 test processes on B, 269 / 385 and 430 / 659 on Q (control). The daemon's numbers for the edits (31 / 26, 15 / 22) and the broad edit (32 / 59, 17 / 38) stand. Thrown away: nothing (corrected the same day: the 5.5 and 2.9% first written here were about 140 short processes a leg that the daemon starts itself, not a runner; in all seven legs every ended test process belongs to a saved or a still open run); files run twice at one revision: Rust 0, stable 96. The stable's own coverage step, for row 670: 17.0 of 97.2 s of daemon time (17.5%), Rust before the repair 13.4 of about 60 (22%), on different machines and with the profiler on. The coverage pass: row 670. The same bench fault is in the 212 against 130 s of beta.77: up to the same point about 195 against 130, so about 1.5 times (estimated from the samples).

**The broad edit with a limit of 900 s (@6524.37, 2026-12-25, one leg a side on one machine).** Neither side finishes it in any worktree. Of 3,000 files Rust saves 1,738 (276 to 333 in each worktree), the stable 607 (149 to 151 in four, 4 in two); some of Rust's ran up to 130 s after the last wait, without them it is still more than 2.5 times the stable. Processor time of the clone in that window: 548 s against 281, so 0.32 s a file against 0.46. Most of Rust's higher processor time in the broad edit is therefore more tests done in the same time.

## 640. A fix is told only after the new edit is taken in

Same benchmark, 500 test files: the slowest 5% of hooks after a tool take 171 ms against 108. It is one call, twice a session: the first hook after an edit while a fix is not told yet. It waits for the engine to take the edit in (145 to 173 ms), then compares and reads. The stable tells the recorded fix in about 77 ms and names the revision before the edit.

Decided (@6524): do it as the stable does; the message carries the revision the result belongs to, so it says nothing that is not true. A failure that the new edit may have changed keeps its present way.

Changed (@6524, 2026-12-25, on @6524.34's finding): not as the stable in every case. Row 607 (beta.67) keeps a fix silent when the new edit may have changed the test's inputs, and that stays. In the benchmark's sessions the edit is in another part of the code, so the proof of row 607 (the inputs on the disk are those of the recorded key) should hold; the 145 to 173 ms come from asking the engine first. Now the proof comes first; without it everything is as before.

2026-12-25: the full suite, with `hook_process` (left out before), found a wrong message in `0187679cef`: when Squeal had already run the tests for the agent's own edit, the hook told the fix as "workspace not confirmed" and "stale" (two goldens, every time). `6118c73eaa` takes the shortcut only when no revision has begun since the agent's last hook, else it asks the engine. Seen once and open: after 9 idle minutes `squeal status --wait` 1 s after a breaking edit did not say "fail"; not reproduced. Fresh clones of 60 files, 570 s idle, a breaking edit and `status --wait` at once, then the fix: beta.93 16 of 16 right, stable 14 of 14, 668 4 of 4, 640 4 of 4; with 2,000 files one clone each, all right; without idle time 51 of 51 over the four builds. The one miss kept neither text nor exit code (its script saved only "not fail"), the script now saves the whole answer. **Cause, most likely (@6524.34, the same day):** the Rust daemon lets a worktree go after 600 s without use, also while a session is registered in it, and ends 60 s after its last worktree (`service/registry.rs`); the idle rounds waited 570 s, 30 s too short. In the real run the answer 1 s after an edit without a hook, 13 minutes after the last hook, was exit 3, "no-daemon": no verdict, no wrong pass. In all betas by the code; stable keeps its daemon while a session is registered. An idle session after its Stop, with a person's edit after 690 s, is being measured on beta.93 and stable.

**A hook without an answer in beta.110's CI (2026-12-25, 17:19Z).** `busy::a_busy_engine_costs_no_failure_and_tells_no_old_pass`, floor-first: one hook beside a busy engine ended after 1.80 s with nothing. The test passed in 104 to 109; its group took 690 s, before 414 to 529, so the machine may have been slow. A green second run proves nothing here: beta.110 waits for @6524.26, 40 runs each on beta.109 and line110, with the hook's times.

**That hook explained: beta.110 is not slower (@6524.26, 2026-12-25).** 40 runs each, in turns: 40 of 40 passed on beta.109 and beta.110, each hook's median and longest level (beside the busy engine 619 and 643 ms against 617 and 647). A hook there takes 0.62 or 1.80 s, nothing between: after a comparison with the disk of 200 to 800 ms it leaves out its early one (032-549), and the last one waits for the busy engine to the end. Forced, both builds give CI's message, 3 of 3. That hook says nothing, the next one tells the failure. So beta.110 goes on. Open: whether a hook that only waited for a busy engine leaves its wait behind as a comparison's time, which would cut the next one without need (row 699 if so).

## Benchmark of the code of beta.77, 2026-12-25

`19528162af` beside the stable of the same commit (@6524.34, scorecards in commit `e36ebac080` on `cez/60735288-bench77`, to be landed with the code): complete pairs ref 3, load-50 3, size-l 2, wt-3 2, stress one leg a side. No wrong result and no missed message. Quicker than the stable or level in ref, size-l and wt-3, with about half the memory. Behind in the hook before an edit (row 634) and in the stress project (rows 638, 639). In the stress project neither side finishes the edit that reaches every test in 300 s. The third size-l pair failed three times: once for Rust (row 635), once for each side because the broad edit passed 300 s on machines where other tenants took 13 and 23% of the processor.

## 641. Two waiter tests now and then find no notice

`waiter::contender_cannot_follow_a_prompt` and `waiter::expired_stop_leaves_no_waiter` fail in 3 to 10 of 40 runs, with 608 and with 627 alike (@6524.37, 2026-12-25). In a trace the test pauses the waiter right after its admission, and the waiter then never looks at the moved turn. It is not known whether only the test pauses too early or whether the hook has a gap there.

Done when: that is known; a gap is repaired with a forced test, a test that pauses too early waits for the right moment.

**Cause (@6524.37, 2026-12-25).** Neither the waiter nor the tests: a tool hook before it has nothing to tell, the engine publishes, the hook's write is refused and the start of the turn is lost with it. That is row 599, repaired in `11aa2d5f02` and shipped since beta.67; rows 608 and 627 are built on beta.56 and lack it. Beta.77's code: 0 failures in the first 26 runs; 80 runs of the branch with and without that commit are under way.

**Result (@6524.37, 2026-12-25).** 8 of 80 failed at `07bf103ab7`; with `11aa2d5f02` added 1 of 80, then 0 of 240; beta.77's code 0 of 80. The one failure has the same line and no known cause. Its 80 rounds are run again when rows 608 and 627 are on the beta line. `lost_live_vote` is a test fault, repaired in `72f6425561` (row 627), so it can still fail on betas before that.

## 642. `squeal status --wait` uses four times the stable's processor time

Found in the benchmark of `19528162af` (@6524.34, 2026-12-25). The command's own processor time while it waits for the edit that reaches every test, Rust against the stable: size-l 17 to 25 s against 4.5 to 6, load-50 6 to 9 against 1 to 2.4, wt-3 6 to 8 against 1.2 to 2.9, ref 1.2 to 1.9 against 0.2 to 0.3 in most legs, stress 12 to 15 against 2.0 to 2.3 in each of six worktrees. In size-l that is about a tenth of a core for three minutes. Guess, not measured: each look reads the row of every test file. Rows 632 and 635 change the same command, so measure on top of them.

Done when: a trace names what each look costs; the command's own processor time is at most twice the stable's, and a verdict shows as soon as it does now.

**Built (@6524.26, 2026-12-25, `d4ed9d6438`, `885dcfaf5a` on `272ad7f73b`).** The daemon answers one small question, whether one of at most 64 files is still queued or running at this key and revision; the wait asks it each 200 ms, and every "no", new hold or missing answer leads to a full look, which alone gives a verdict. Broad edit, 2,000 files: 13.3 to 14.8 s of processor time before, 0.8 to 1.2 now, stable 2.2 to 2.4. From a saved result to the exit after a small edit: 965 ms before, 174 now, stable 1,004. All suites green on Node 22.19 and 26.13. Known: if the daemon stops during the wait, the command runs to its deadline (as before; the stable ends sooner); a full look still costs about 110 ms at 2,000 files.

**Six worktrees (@6524.37, 2026-12-25; the same two commits on beta.82 with row 654).** Stress shape, 500 files, 300 s limit, one machine, in the order base, 642, stable, 642, base, 642. One command that waits the full 300 s: base 10.0 to 13.3 s of processor time, 642 1.5 to 1.8, stable 1.9 to 2.1. All commands of a round: 80 and 103, 23 and 27, 47 s. Edit to result at the median: 4.2 and 5.5, 5.1 and 5.7, 5.5 s; nothing missed or wrong. Daemon, edits: 18.6 and 23.2, 24.8 and 24.0, stable 22.3 s; two legs a side and 40% between base legs cannot exclude a small extra cost. The first 642 leg was lost: the bench's join step gives up after two "busy" answers (`settle-stats.mjs`); seen in no base leg (0 of 2), so the review looks at it. `run --all` as a command stays at 6 to 9 s, stable 1.4 (row 638).

## 643. An install behind a linked `node_modules` while no daemon runs waits for an edit

Read in `plan.rs` by @6524.35 (2026-12-25), not measured. With the default lookup-only, an install in the linked folder while Squeal is not running changes the keys, so the old results are not current. But no path of the worktree changed, so the start runs nothing until an edit or a command asks. An ordinary install is noticed by its lockfile. It was so before row 559 too.

Done when: after a start the tests that such an install concerns run as after an ordinary install, or the notes keep the limit.

## 644. The clone daemon's CI step reaches its time limit

The parity step "Clone daemon (dev-first)" of beta.79 (run 51722394221) was cut at its limit of 20 minutes, with 478 tests passed and none failed. Beta.78 needed 1,191 and 1,195 s, betas 74 to 77 between 943 and 1,170 s. Test by test beta.79 is as fast as beta.78 (476 tests in both, median ratio 1.02), so the list has grown to the limit and no code got slower. The tests run one at a time. The job is now two for each Node pair: `service::` and all the rest, exact complements by the same filter. The cut job was started again.

Done when: the two parts together run the same tests as before, each in at most 12 minutes.

The split (`c811c8d9ca`) is in beta.81's candidate since `69e12f5fe0`, not in 82.

## 645. A session start reads all recorded checks twice

Found with row 633 (@6524.27, 2026-12-25). With 20,000 recorded checks a start takes about 0.55 s on a quiet machine, the stable's about 0.25 s. The hook reads every recorded check once for the proof of the registration and once for the answer.

Done when: the size of the second read is measured with 20,000 and 46,000 checks; then a start reads them once, with nothing told less, or the reason why not is here.

## 646. A catch-up test overtaken in its first run waits two more quiet minutes

Found by @6524.35, 2026-12-25, with a forced case on row 631's head. A test that only a declared input reaches has its first run after two quiet minutes. When an edit overtakes that run on a remote, the result is refused and the test waits two more quiet minutes. Row 631 covers the first runs that an edit starts: a new or edited test file, and the first listing after a sleeping remote wakes. beta.76's fresh check (`pid-file.testkit.test.ts`) was of that kind: the run began about 73 s after the first edit, with no two quiet minutes before it.

Repair planned: a running test without any result joins the edit's other tests, inside the limit they have today. The limit stays; an edit that has fewer others today can start up to it.

**Built (@6524.35, 2026-12-25, `d440d753fc` on row 631).** A second fault was found by the limit's test and repaired with it: when a run ended while the edit was being listed, the next listing no longer knew which tests the edit reaches and started all of them at once (five with a limit of two). Both tests are red on row 631.

## 647. The first tool call that tells a failure after a start waits for the engine

Measured by @6524.34, 2026-12-25, on row 634: such a hook takes 518 to 575 ms inside the daemon: 10 to 18 ms to ask the store, 270 to 277 ms waiting for an engine that is still starting (its limit), 230 to 290 ms reading the results. The store alone could answer in about 0.3 s, as the stable does. Once per start and inside the hook's limit, so it waits.

The same worker traced `a_stop_after_a_quiet_hook_decodes_no_result`, which failed now and then (1 of 32 on `19528162af`, 2 of 32 with 623 and 624, 4 of 32 with 634, always in its group, never alone): the edited file's failure is recorded between the Stop's two looks. The Stop is then silent and the waiting hook tells the failure at once, exactly once. The stable's code has the same gap and the same net (`src/core/delivery/turn.ts:175`, read, not measured). Repaired in the test (`168881c319`), with a second test that forces the other order.

## 648. A daemon killed while the edited test runs starts it again late

Left open by row 636 on purpose. After a hard kill in the middle of the edit's own test, that test runs again only after the full look, 13 to 36 s after the restart, as before row 636. The test itself may be what killed the daemon, so starting it early at every start could end every start. "Early once, late after that" needs a count in the store. An ordinary stop and an update are not affected.

## 649. A result of another worktree is not taken over beside an older own one

Found by @6524.35 in row 636, 2026-12-25. When a test already has an older result in this worktree and its present state has passed in another one, the stable takes that result over and the Rust daemon runs the test again, for an edit made now too. A worktree that has no result of its own takes it over in both. It costs runs after a merge, a rebase or a branch switch, where another worktree has usually run the same state.

Done when: a red test in two worktrees shows it beside the stable; the reason in the code is named; the result is taken over under the same conditions as in the stable, a failure as well as a pass, told as the stable tells it; the runs after a merge of main in a second worktree are counted before and after.

**Cause (@6524.35, 2026-12-25), beta.81 and stable 0.1.812 beside each other, by edit and by merge.** A pass that stays a pass: the beta runs it again, the stable takes it over with 0 runs. A failure that became a pass: the beta runs it again, the stable takes it over, tells it once and names the worktree it came from. A pass that became a failure: both run it here (001-170, a failure of another worktree counts only after a run here), and that stays. Three places prevent the take-over: other worktrees are asked only until a daemon's first full listing (`assembly/complete.rs`, `key()`), a test with any own result is skipped (`peer_results()`), and so is one with any stored state (`results/dormant.rs`). No rule in the specs asks for it; spec 011 C4 step 3 says the opposite.

Repair: ask after each full listing for the tests whose key has no own result; replace an own result only if it is for another key; write the transition once, with its origin.

## 650. Clones that share the test slots leave them empty for up to two seconds

From beta.81's CI, 2026-12-25: `three_clones_together_never_run_more_than_the_shared_slots` ran out of its 20 s. Alone on a slow sandbox it failed in 5 of 20 rounds on beta.80 and on beta.81 alike (median 17.8 and 17.6 s, longest 23.7 and 30.2 s). All twelve files ran in every round, only late. Three daemons share two slots. A freed slot goes to the clone that has waited longest, but that one notices it only at its own next look, up to 2 s later, and a younger one is refused meanwhile. The code says that the stable looks as often.

Done when: the test needs fewer turns, forces its peak of two instead of hoping for it, and still fails when three run at once; the empty time is measured beside the stable, and repaired only if the Rust one is longer or a repair is small.

**The test (@6524.37, 2026-12-25, `60da2ed8f1`).** Two files per clone instead of four; no file ends before every clone runs one or was refused, so the peak is forced. With the limit at 3 or switched off it fails 20 of 20 with "left: 3, right: 2", never on the time. Alone it passes 80 of 80 on both Node orders, median 7.6 s, longest 9.9 s, the 20 s unchanged.

**The empty time (@6524.37, 2026-12-25).** Three clones, two slots, four files of 250 ms each, beta.81 and stable 0.1.812 in turns, 20 rounds each. A freed slot stays empty for 1.90 s a turn (middle 1.99, longest 4.34), with the stable 1.53 s (1.81, 4.14). A round takes 11.4 and 9.3 s for about 1.5 s of work. Never more than two at once in either. A clone that takes its own freed slot again needs 1.7 s, the stable 0.4; that explains at most a third of the difference, the rest is not traced. It matters only when several clones wait at once with short runs; worktrees of one clone share a daemon and are not concerned.

**Beta.82, planned (2026-12-25): rows 615, 635 and 632 together** on beta.81 with this test. All three change what a command that waits for a result does, none changes a result, and each has its own review. They apply without a conflict (`cez/60735288-pre82b`).

## 651. A new worktree takes over a failure without a run

Found by @6524.35 in row 649, 2026-12-25. When a worktree without own results starts, beta.81 takes over the failures of another worktree without a run (2 of 2); the stable ran both itself, by the human's decision of 2026-10-09 (001-170). The accepted test `unchanged_sibling_inherits_without_a_run` of row 318 uses a failing test and fixes today's behaviour. Seen beside it, cause not looked for: the stable runs a new own failure a second time, the beta does not.

**Built (@6524.35, 2026-12-25, `eb737748f4`, `bca86eb8a6` on 657).** Another worktree's failure is run here before it counts; a pass is taken over as before. First start of a second worktree with 500 test files, runs and seconds until all are current, one round each: Vitest with 5, 50 and 500 known failures 5 / 1.7, 50 / 4.5, 500 / 22.0 (stable 5 / 1.9, 50 / 3.6, 500 / 23.1); node:test 5 / 1.9, 50 / 12.2, 500 / 97.6 (stable 2.7, 4.9, 23.7 s). node:test is slower because the beta has one place for its local background files; an edit goes first. `bca86eb8a6` corrects a test that is red on row 657 itself.

## 652. A test runs although another worktree is running the same state

Left out of row 649. When another worktree finishes a state only after this one has queued the test, this one runs it too. The stable looks once more just before the run and can wait for the other worktree's run.

## 653. A repaired file's tests take over a minute on a slow machine

Found by @6524.39 in the review of row 635, 2026-12-25, on a sandbox with 2,000 test files. A source file that 25 test files read is broken, its failures are found in time (15 of 15), then it is repaired. `squeal status --wait 60000` ended without a verdict in 4 of 5 rounds on beta.76's code (47 s in the fifth) and once on row 635's. Status then says "affected timed out" for Vitest. In one round all 25 results were there after 106 s, all passing. A direct Vitest run of the 25 files passes. Nothing false was told. Not known: why the repair is slower than the break, how much of it is the machine, and what the stable does there. In the benchmark the same kind of edit takes 4.3 s, stable 5.0.

**The bed was unhealthy (2026-12-25).** In the raw files Vitest's `affected` call itself ran out of time, more than one daemon fought for the clone, and the rounds started a new daemon each time with a repair 0.25 s after the break. It is repeated with one daemon per clone, `squeal start` and stable beside it.

**On a clean bed (@6524.37, 2026-12-25), beta.81 and stable 0.1.812 in turns, 10 rounds a shape.** From the save to the right result, middle and longest: repaired to the old content 4.4 / 5.1 s (stable 1.2 / 4.0), repaired to new content 3.4 / 62.9 s (3.1 / 4.6), repaired 0.3 s after the break 4.0 / 5.2 s (1.0 / 1.5). So it is a stall of the beta, now and then: 8 of the 25 files run, 17 stay queued on an idle machine until the next `status --wait`. That is what rows 635 and 632 repair; the same hunt runs on beta.82's candidate, 60 rounds beside 60 of beta.81. A stall there holds beta.82. The steady difference of 3 s in the first and third shape is not explained yet.

**The steady 3 s are row 655:** the 25 results are made again. Two daemons cannot serve one clone (tried 10 times at the same moment); the "lock was still held after 30000 ms" is a text of the stable, so in the first bed a stable daemon was started beside a Rust one.

**The hunt (@6524.37, 2026-12-25), 60 rounds each in turns on one machine.** Beta.81: 2 stalls, 63.3 and 62.0 s. Beta.82's candidate `c3b47dad16`: none, longest round 5.1 s; without the stalls both are alike (3.5 and 3.3 s in the middle). Both stalls traced: the wait asks once to move its 21 queued files up, in the few ms in which the first run ends; the engine answers "operation would block" and beta.81 never asks again, so 17 files stay queued on an idle machine until the next wait. Rows 635 and 632 ask again. In beta.82's 116 traced questions the engine was never busy, so the case is now forced on both builds.

**Forced (2026-12-25):** both builds refuse the first question of every revision. Beta.81 stalls in 4 of 4 steps (64 s); beta.82's candidate in 0 of 28, longest 7.3 s. What is left of such a refusal is 1 to 2 s.

## 654. A waiting clone hears of a freed test slot only at its next look

From row 650. A clone that was refused a test slot looks again every 2 s, as in the stable. Idea (@6524.37, not built): every release already rewrites a mark in the shared pool folder. While a clone waits, and only then, it watches that folder and looks at once when the slots given to others went down. The order rule and the 2 s look stay. The trap: a refused look writes a mark too, so waiting clones must not wake each other without end.

Tests to force: a release is taken in under 1 s with the next look far away; two refused clones beside a full pool make no looks between their own; a release between the look and the start of the watch is not lost.

**Built** `46ec23b3c3` (red tests), `e579f8ba33` (@6524.37, 2026-12-25). While a clone is refused, its agent reads the change time of the pool folder every 100 ms, and the marks only when it moved; only a grant of another clone that went down prompts a look. No watcher thread. Three clones, two slots, 20 rounds each in turns, beside beta.81 and the stable: a freed slot stays empty 0.60 s on average (2.00, 1.51), the longest 3.3 s (4.4, 2.7), a whole round takes 4.6 s in the middle case (12.5, 8.9), never more than two at once. The refused clone's agent uses about 0.7 ms more processor time a second. A killed daemon's release is not heard, the 2 s look finds it. The goal of 0.2 s is not reached: the rest is the order rule, a clone that has just had its turn is refused while others wait.

## 655. An own earlier result is never used again

Found by @6524.37 in row 653, 2026-12-25, in the stores of real rounds. A source file that 25 test files read is broken, the failure is told, the old bytes come back. Beta.81 runs all 25 again, the last result 3.1 s after the edit; the stable runs none. The key is the same each time. The reuse decision (`hit` in `assembly/owed.rs`, `trusted` in `plan/evidence.rs`) compares the new key only with the last known result, the look-up skips files that have one, and `results/dormant.rs` refuses rows of the same worktree. By reading, not measured: the same happens after an undo, a stash or a branch switch and back, for every file the switch touches. It costs runs and time; no result is wrong.

A trap: `trusted` also wants the runner selection that made a result, and a stored row does not have it.

Built 2026-12-25 (@6524.35), `1b0a7a2fe5` (red tests) and `0ae507e2f1` on 649. The look-up also reads this worktree's own rows at the present key: only a whole set of one accepted run, with its original run, revision and time; a failure stands again too, as in the stable. Branch switch where 200 of 300 test files differ, runs and time until all is current, switched back: before 200 and 14.8 s, now 0 and 0.44 s, stable 0 and 0.87 to 1.10 s. Undo, stash, pop and switch with six affected files: before 6 runs and 1.1 s, now 0 and 0.05 to 0.09 s, stable 0 and 0.6 to 0.9 s. `run --all --force` and `retry` always run. Local pytest and remote tests run again.

Measured by @6524.34 on `0e3735d555`, 2026-12-25: a source file that 2,000 test files read is broken and put back. With this row 0 test files run and all 14,000 results are current 3.2 s after the undo; without it 2,000 test files run again, about 4.5 minutes; stable 0 runs, 6 s. One leg each.

## 656. A second `squeal daemon` ends without a useful word

Seen by @6524.37, 2026-12-25. When two start at the same moment only one serves, as it must, but the other prints "operation would block" or "No such file or directory (os error 2)", or ends with 0 and no text. Beside a running stable daemon `squeal daemon .` hung for 45 s without a word. Nobody needs that command by hand, so later.

**Built (@6524.35, 2026-12-25, `a3afc75efb` on beta.81).** The process that loses asks until the winner serves, for at most 10 s, says that the clone's daemon already serves it and ends with 0; beside a running TypeScript daemon it names its version and `squeal stop` and ends with 1. With the real binary 10 of 10 and 1 of 1; before, "operation would block" or silence. A TypeScript daemon that holds its lock but does not answer yet is not recognised. Node 22.19, both rows together: 652 touched tests green. Not run: the full suite, macOS.

## 657. A result of another worktree counts only while that worktree stays there

Found by @6524.35 in row 655, 2026-12-25. A results row is accepted from another worktree only with the "last known result" proof beside it (row 318, "complete, independently witnessed"). That proof goes when the other worktree moves on, so its valid pass is lost here and the test runs again; the stable takes the row by its key alone.

The rule was there to reject rows that no accepted run wrote. So first a list of every writer of results rows (Rust, stable, remote runs, imports, migration, rows from before beta.69): is the set complete, are refused runs left out, does the key hold what the proof checked. Only proven writers count. Passes only (001-170). Its own beta, after 655.

**Built (@6524.35, 2026-12-25, `f5a080cc75`, `c37c368ba3` on 663).** All writers of results were listed from the code. A pass of another worktree now stands without its witness if its rows prove it: the file's row has the lowest rowid and a test after it, one run and one time, the run is on record as completed for that worktree, revision, time and file, and no row is a failure. Sets of the stable, of `squeal code --base`, of betas up to 81 and of a CI import never meet this and run again. The clean-up of row 666 must therefore remove whole sets, the file's row first. 300 files, 200 differ, the source worktree back on main: 200 runs and 16.6 s before, 0 and 0.45 s now, stable 0 and 0.78 s.

**Row 032-318, requirement 1, amended (032-657).** A peer result needs an independent witness, or it is a pass that its rows prove themselves. The rows prove it only if all of these hold: the file's row has the lowest rowid and at least one test follows it (this daemon writes it first, and a clean-up removes the lowest rowid first); all rows are of one run and one time; `runs` has that run as `completed`, of the same worktree and revision, ended at that time and with this file; and no row is a failure. Sets of the TypeScript daemon, of `squeal code --base` and of betas up to 81 (file's row last), and of a CI import (`import:`, no run), never meet this. A failure of another worktree still needs its witness and a run here (001-170). Requirement 4 stays: a result of this worktree at the present key is never replaced.

## 658. An UNKNOWN after a crash is told after 20 seconds

Seen in row 625, 2026-12-25, with git calls slowed by 0.25 s. After a crash of the daemon the stable tells the UNKNOWN after 2 s, the beta after 20 to 26 s: its engine is not ready for that long, and no hook has the proof before. Rare in daily use, so later. `squeal status` shows it at once.

## 659. An edited test waits for the groups of the edit before it

Found by @6524.25, 2026-12-25, in the saved evidence of the checks of beta.76 to beta.78. In worktree B the fix comes in the second in which other tests of the failure edit start. The edited test starts only after all of these groups have ended, 4.5 to 13.9 s later; in A behind a group of 32 files up to 35.8 s. With nothing running before, the wait is 0. The stable starts the new tests beside an older group. Saving a result takes 3.4 to 4.0 s in the used store (1.1 in a fresh clone, stable 0 to 0.3), and the engine starts nothing meanwhile, so it counts twice. "Keys ready" takes 3 to 14 s, the stable 0.2 to 0.7; rows 622 and 626 shorten that.

**Two faults found (@6524.25, 2026-12-25), both reproduced on generated repositories with beta.82; no built row repairs them.**

1. *Saving makes all keys a second time.* After a run the engine asks whether new keys would be the same (`keying/index/stands.rs:46`, row 559). It says no as soon as one learned input name without a file is a folder in the worktree, although the key maker leaves folders out. Such a name gets in when a test asks for a path while nothing is there and a folder comes later, and it is never removed. With 2,331 test files a result is readable after 0.25 to 0.56 s in place of 0.12 to 0.21. Counted in the used store of beta.79's check: 4 such names in 9 test files in A, 3 in 6 in B. Repair: a folder that the last look knew does not count as a change; a new or vanished one still does (row 609).
2. *An edit before the first whole listing takes every test it reaches into its own groups.* Any later edit is cut to its own test, its namesakes and a few nearest readers, and the rest follow one by one. The edited test starts beside single tests but not beside a group in the same lane, and all node:test projects share one lane. The stable cuts at the start too (`edit-cut.ts`). Repair: the same cut at the first listing.

Expected in Cezar, an estimate: saving 1 to 1.5 s in place of 3.4 to 4.0 after every run; B's wait 0 to 1 s in place of 4.5 to 13.9. Open: why a group whose edit was overtaken ran on for 12.6 to 20.7 s there.

**Fault 1, built (@6524.25, 2026-12-25, `d84defe621..643ada045f`):** a learned name at which a folder stands is no doubt if the last look knew the folder and a folder, not a link, is still there. Generated store, 90 worktrees, 552,000 states, 2,331 test files, one such name for each; from the end of a run until its result can be read, two pairs of four edits: base 0.42 to 0.95 s, repaired 0.08 to 0.27. So it saves 0.2 to 0.8 s for each run there and does not explain the whole 3 to 4 s of the used store. Engine suite 426 passed, two failed for lack of pytest on that computer.

**Fault 2, built (@6524.25, 2026-12-25, `643ada045f..6ce3a37bb3`):** an edit made before the first listing is cut as a later edit is; the rest is catch-up (Vitest after two minutes without an edit, node:test beside the edit). Engine suite 429 passed, 3 failed: two for lack of pytest, one for time, 6 of 6 alone. No time measured yet; the review does.

## 660. `squeal status --full` takes 24 seconds after a fix

Same source. After a fix in the used store: 26.5, 8.1, 23.7 s in B (stable 14.4, 10.3, 12.9), 6.8 to 8.6 in A (stable 10.5 to 12.7); fresh clone about 1 s for both. Its text said "stale" and "workspace not confirmed" although no file had changed.

**Cause, by reading (@6524.25, 2026-12-25).** `--full` judges every import of CI results in the store and prints two or three lines for each: 817 imports with 922,145 rows in the used store. The daemon's record of a slow call: 16.2 s, all in one read of the store, no lock wait. The beta is not slower than the stable: a call soon after another one 6.2 to 8.6 s (stable 10.0 to 14.4), the first one for some minutes 16.3 to 25.4 s (stable 10.4 to 39.7). The numbers above compare a first call with a second one. Kept for later: print the newest five imports and a count of the others. That changes the output, so not before a stable Rust release.

## 661. The Cezar check measures its own waiting

Same source. Two printed numbers are wrong. "Told after the saved result" holds the check's own `status --full`, which runs before the next hook: 23.7 of the 28.3 s of B's fix with beta.78, 12.9 of the stable's 13.7. The time of a result is the stamp on it, not when it can be read: 3.4 to 4.0 s too early for the beta in the used store, 0 to 0.3 for the stable. Both hold for all betas so far, so comparisons between betas stand, and the beta's gap to the stable in fixes is larger than printed. In B the beta gets its fix while older tests run and the stable does not. The check is changed after beta.82.

## 662. A tool hook never tells an edit that breaks thousands of tests

Found by @6524.34 while measuring row 640, 2026-12-25. Beta.77's code, 2,000 test files, one edit that makes all 12,000 tests fail, the daemon idle: eight hooks in a row say nothing. Each ends at 1.8 s; the daemon's log says "nothing told: Unavailable" after 1.9 to 3.4 s. Since row 577 (`d166837a65`, in all betas from 67 on) a hook with news asks the store first and then reads the results again, and the first question uses up the time of the second. Row 640 alone does not change it. Being measured: the count at which it starts, the other hooks, `squeal status`, and the stable.

**Extent (@6524.34, 2026-12-25),** three tool hooks in a row on the unchanged state, 14,000 results, four processors: 3,000 fresh failures told by the first hook in 0.88 s, 6,000 in 1.59 s, 12,000 never (8 of 8 silent). About 0.24 s for each further 1,000, so the limit is near 6,900 there, by calculation. A Stop tells 6,000 in 1.22 s, a hook before an edit in 0.91; `squeal status` names all. **Decision (@6524):** not normal use, so no beta is withdrawn; it stands first in the notes from beta.78 on, and its repair is the next beta after those in the queue.

The other ways with 12,000 fresh failures: a Stop tells them (1.6 s), the hook before an edit tells them and stops the edit (1.1 s), `squeal status` names all (1.0 s); a prompt is cut and silent.

**Built (@6524.34, 2026-12-25, `4ec52c0c9a`, `9c6cab6cbc` on 665).** A tool hook or a prompt reads at most 250 files or 1,500 tests with news, failures before fixes, and one sentence counts the rest exactly from the store. What is counted is marked as told; another result of it is news again. 12,000 failures in a store with 14,000 results: told after 1,256 and 708 ms, the next hook silent after 110; in a store with 48,000 tests 1,232 and 120. 3,000 failures there: 720 ms, before 1,586. 40,000 in 80 new files: 1,000 to 1,076 ms. Still cut beside 12,000 new ones: the Stop, and in the large store the hook before an edit; the next tool hook tells them. Suites on both Nodes: `every_hook_answers_with_many_checks` failed 2 of 12 times against 0 of 12 on 665, being compared again; it fails on plain beta.81 on a slower machine too.

## 663. Results of a remote run are never taken over

Found by @6524.35, 2026-12-25, after a question of @6524. Row 649 (and 655) work only for local JavaScript runners. Two worktrees, four node:test files, a fake ssh; test files run in the worktree, stable beside Rust (beta.81 with 649):

| Step | Stable | Rust |
|---|---|---|
| the second worktree starts, first edit | 0 | 4 |
| it makes an edit that the first has passed | 0 | 4 |
| own undo to a state that passed | 0 | 4 |
| own return to a state that failed | 0 | 4 |
| a state that failed in the other worktree | 4 | 4 |

The guest's platform and Node are in the key, and a connect compares its install. `peer_results` (`assembly/complete.rs`) asks the store for local runners only. It may ask for a routed file if its key holds no input that a test makes itself and its imports are complete.

## 664. `squeal stop` fails while tests run on a remote

Check of beta.79 in a fresh clone, 2026-12-25, once in 43 checks. The stop at the end of the check came while five node:test files ran on the guest. It ended after 8.3 s with 1 and "daemon cleanup failed"; the store holds "host shutdown: timed out waiting on channel" (`assembly/host/worker/retirement.rs`). Usually it takes 2.2 to 3.4 s. No process, lock or guest was left. Beta.79 changes nothing there, so it is no fault of that beta, by reading.

**Built (@6524.35, 2026-12-25, `c475a3e094` on beta.81).** Seen again with a real second machine: 2 of 40 stops at random moments failed, both when the network ended without a word during a run; a paused runner host gives the same. The engine gives its hosts 5 s, but calls to the machine have limits of 30 to 120 s and a lane closes only after them; and the commands that prepare a connection did not hear of the stop at all. Now an open connection watches the exit signal and drops its calls and its ssh after 3.5 s; the preparing commands end at once. Silent network during a run: exit 1 after 28 s before, exit 0 after 3.6 now; while connecting 60 s before, 0.13 now; 40 random stops with the same seed: 2 failed before, 0 now, the longest 3.8 s. 72 lines. A runner host on a silent machine still ends only when that machine notices the loss. Node 22.19, both rows together: 652 touched tests green. Not run: the full suite, macOS.

## 665. A session that starts beside thousands of failures hears nothing

Found by @6524.34 beside row 662, 2026-12-25, with the published beta.79, 2,000 test files, 14,000 current results, two new sessions for each count. With 6, 102 and 1,002 known failures the start names them (0.7 to 1.0 s). With 3,000 the start gives nothing (exit 0, 0 bytes, 0.8 s), and so do the first tool hook and the prompt. So it is no lack of time. Smallest count, reason and first beta are being looked for.

**Reason (@6524.34, 2026-12-25):** the daemon saves the start's record, all known failures with their text, in the store and refuses one above 1 MiB ("invalid query"); the opening is rolled back and the hook answers nothing. 1,602 failures of about 600 bytes are told, 1,800 are not. With long texts it begins earlier, estimated at 800 to 1,000. The session stays unregistered while the failures last, so it misses later failures and fixes too. The limit is from `0b3aaee162` and in every beta. Repair: the record keeps what a start text can show and the total. **Decision (@6524):** 662 and 665 go ahead of the queue as the next beta that is not yet in its check.

**Measured on other versions (@6524.34, 2026-12-25):** beside 3,000 known failures the stable 0.1.812 tells the start in 469 ms; beta.46 is silent, and tells it beside 1,002. So it is a fault of the Rust version only, and main has it. A stored failure text has at most 300 characters, so the limit with long texts is estimated at about 1,200 failures, not 800 to 1,000 (to be measured). By reading: the same record holds the list of changed paths twice, so a checkout that changes some 10,000 files could silence a start without any failure. Repair written: at most 200 failures and 256 KB, 50 paths, and exact counts of the rest.

**A second limit makes it far more likely (@6524.34, 2026-12-25):** published beta.79 beside known failures with messages of 2,000 characters of two bytes each: 120 are told, 240 are not (start 0 bytes in 507 ms, first tool hook and prompt silent; the same with 360 to 1,320). One start may read 8 MB of stored errors of all known failures together; above it the read is an error and the start is refused. The lists of who recorded each failure count too. The repair reads only the kept failures in detail, and above the limit a failure's source is "unknown". Tested with a record that holds 1 of 4 failures: the fix of a counted one is told, a second failing run of it is silent, a new break after the fix is told; the session's own view of each check decides, not the record.

**Usual messages (@6524.34, 2026-12-25), published beta.79:** with a Vitest `toEqual` diff of about 1 KB and its stack, 300, 600 and 1,002 known failures are told at the start (880, 1,042, 1,108 ms). A session that was open before is not affected: with 4 KB messages it heard 300 and then 600 new failures by a tool hook, a prompt or a Stop (245 to 495 ms). A new session beside those is silent at start, tool hook, prompt and Stop. Stable beside 12,000 known failures: start 1,012 ms, a tool hook with the failures 361 ms, the fix of all 754 ms, `squeal status` 1,121 ms.

**The repaired build on a used store of beta.79 with 14,000 tests (@6524.34, 2026-12-25):** 3,000 known failures: start told in 939 ms, a later failure in 352 to 476 ms, its fix in 498 to 563. 300 with texts of 4 KB: 843, 268 to 291, 243 to 318 ms. Two starts at once and a start whose hook was killed after 300 ms are told at both sizes. 40,006 known failures: the start is told in 1,314 ms, later messages are silent (row 668). It goes out alone as beta.85; beta.83 and beta.84 are not published, their changes (rows 609 and 616) follow it under new numbers.

## 666. The Rust daemon never removes old results

Found by @6524.35 for row 655, 2026-12-25, confirmed by @6524 in `6a05264aa5`: the only deletes from `results` replace a set by a newer one. The stable removes results and runs after 7 days, and above a size limit if one is set. With only Rust daemons the store grows without a limit. Not measured yet: how much a day of work adds. First that number, on a copy of the used store, then the clean-up with the stable's settings, in small steps that hold no edit up.

**The stable can show a wrong pass after its own clean-up (one trial, 2026-12-25).** It removes results in batches, oldest row first, and a batch can end inside the set of one test file. One file with 41 tests, red, then green, then the 32 rows that the first batch of the size limit takes were removed by hand, the failing one among them; then the red state again: stable 0.1.812 says "no known failures" and runs nothing. Published beta.81's code runs the test and names the failure. Row 655 would have brought the fault into the beta; it stores the file's own row first, and a set without it does not count. The size limit is off by default; the 7-day clean-up cuts a set only when the daemon stops between two batches or the state returns just then. Not repaired in the stable now.

**The growth (@6524.27, 2026-12-25),** from a copy of a used store that stable daemons wrote, by its row numbers, 16 to 22 December: 319,000 to 1,630,000 results a day, on average 861,000 (547 MB), 25 new worktrees a day at an estimated 45 MB each (1.1 GB), import rows and counts 80 MB: about 1.8 GB a day, 0.6 to 3.4. More than half are rows of worktrees that no longer exist; Rust never removes a worktree either. It reads `store.retentionDays` and `store.maxSizeMb` and uses neither. The stable's clean-up of a normal day would take about two minutes of writing (extrapolated); one of its reads takes 2 s, 20 with a cold cache, and blocks its daemon.

**Decided (@6524):** one cleaner for each clone in idle time, the stable's hour mark, settings and rules, at most 256 rows or 50 ms a step, whole result sets only, and a small step between two runs if an hour has no free moment. (a) removed worktrees, seen as removed twice; (b) results, runs, texts, imports, counts and gate folders; the size limit and giving pages back to the disk later. Each of (a) and (b) is its own beta.

**(a) built (@6524.27, 2026-12-25, `a552a6fcb4` on `6a05264aa5`, 568 product lines).** Removed means: `.git` is missing at two looks 5 minutes apart, the parent folder can be read, and git's own list no longer names the worktree. Its rows go in steps of at most 256 rows or 50 ms in free moments, the `worktrees` row last, so a cut removal goes on with the next daemon; results stay for (b). 2,471 test files: a worktree leaves in 5.5 to 7.1 s; hooks beside it 37 and 44 ms at the median, longest 61 (without: 28 to 32). 10 of 40 worktrees, 1.5 GB: 314 MB of pages free again, edits beside it 82 ms at most, longest write 167 ms. The files do not shrink. 18 stores copied in the middle of a removal read the same with the stable and the base. A disk that is not mounted is never taken for removed; a worktree deleted with `rm -rf` stays until git prunes it; after `git worktree move` the old path's rows go and the new path takes over the results. Suites green on both Nodes but `every_hook_answers_with_many_checks`, which fails under load on the base too.

**Part (b), old results and runs, built (@6524.27, 2026-12-25, `a552a6fcb4..b616873fb2`).** Once an hour, in the same free moments, the cleaner takes what nothing uses and what is older than `store.retentionDays`, the longest of all worktrees; the rules are the stable's, table by table, and it keeps a little more (the run that a worktree's proof names, the newest run, coverage until it is a week old). On one filled store no row was found that only the stable keeps. One write is at most 256 rows or 50 ms; a slow one halves the next. Generated store, 40 worktrees, 3.67 million results, 4.3 GB, one day of it due (860,700 results), an edit saved every 50 ms: 314 s, edits wait 0.8 ms at the median, 87 at the 99th percentile, 238 at most. Under steady work about 1.4 hours for such a day; the first round of a store never cleaned takes 5 to 10 minutes for each million old results. Unit suite 812 of 812 on both Nodes; in the full suites three timing tests that also fail on the base. Left for (c): the size limit and giving pages back to the disk. Not checked: a used store, macOS.

## 667. Two tests that fail now and then

Found by @6524.27 for row 613, 2026-12-25, both with the code before the row too: `a_stop_ends_the_sleep` (daemon) fails alone 3 of 30 times in each; `a_link_that_leads_nowhere...` (engine) fails 28 of 40 times with four copies at once in the base and 29 of 40 with the row. No product fault is known behind them; not looked for yet.

## 668. With tens of thousands of known failures each later message comes too late

Found by @6524.34 with row 665's repair, 2026-12-25. Beside 40,006 known failures the start is told, but each later hook with news, each prompt and the Stop needs more than 1.8 s and says nothing. The cost grows with the known failures, not with the new ones. 3,000 are fine. The cause and the count where it begins are looked for; a repair only if it is small.

**Cause (@6524.34, 2026-12-25).** A hook with news reads again every file that has a known failure, only for the "still failing" line, and asks the store up to five questions for each, compiled anew each time: about 0.1 ms for each known failure. A hook without news does not pay it (20 to 115 ms). So a prompt is cut from about 12,000 known failures on, a tool hook from 15,000 to 18,000; half of that on a machine half as fast. Decided: (B) compile each question once, for every hook; then (A) above 250 files or 1,500 known failures read only the files with news and count the rest in row 662's sentence, below that no text changes.

**B is built (@6524.34, 2026-12-25, `9c6cab6cbc..b941241d4d` on 662).** One read keeps its compiled questions; no question, order or text changed. Beside 12,000 known failures a tool hook with news takes 680 ms in place of 1,005, a prompt 608 to 636 in place of 876 to 921, a Stop 698 in place of 926, a start 700 in place of 1,110; beside 300 about 15% less (medians of 9 to 12 in turns, one sandbox). A follows as its own commit.

**A is built and taken (@6524.34, 2026-12-25, `b941241d4d..25d4d928ca`).** Beside 12,000 known failures, the versions of row 662, B and A in turns: tool hook with news 1,201, 897, 560 ms; prompt with news 1,212, 876, 448; prompt with nothing new 1,803 (often out of its time), 788, 426. Stop, start and the hook before an edit gain nothing from A, they still read every known failure. Up to 250 files and 1,500 known failures the text is the same; above that what still fails is a count, and fixed tests keep their names. Beside 40,000 (80 files of 500) row 662 and B tell 0 of 24 changes, A tells 23 of 24, in 1.2 to 1.6 s; the Stop is cut in all three, the start answers in 1.3 to 1.4 s. With A the limits on that machine (4 vCPU) are: tool hook about 40,000, prompt above it, Stop between 24,000 and 28,000 (slowest 1.65 s at 20,000, so "about 20,000" in the notes), the hook before an edit the same (8 of 8 told at 20,000, 7 at 28,000, 4 at 40,000); the start always answers. Whole suite of A: 2,028 of 2,030 on Node 26 and 2,027 on 22.19; row 675, Python 3.10 missing, and once `fast::live::moved::a_first_stop_whose_every_read_moves_ends_in_time_and_opens_nothing`, a Stop refused before its first read, 12 of 12 alone.

## 669. Results are told as stale although nothing changed

Found by @6524.25 for row 660, 2026-12-25, by reading. In the used store the told results of beta.78 and 79 that were looked at say "stale" and "workspace not confirmed" though no file changed; the stable's do not. A hook keeps 1.2 of its 1.8 s for the saved results and asks the engine for the rest, 0.25 to 0.55 s. Without an answer it tells what is saved and words every current result as stale (`context/recorded.rs`, `demote`). The daemon's log has ten lines "no engine answer in 238 to 547 ms". Why the engine does not answer is not known; one candidate is row 659's first fault. An agent that reads "stale" may distrust a true failure.

**Cause (@6524.25, 2026-12-25, beta.81's engine):** the engine lists or settles at that moment. In the Cezar checks since beta.78, 18 of 19 told results in the used store and 15 of 18 in fresh clones had that wording, the stable's 0 of 25. Row 659's faults change nothing in it. A second way to silence: when the engine refuses at once (`WouldBlock`, "nothing told: Busy", 16 ms), a hook with saved news says nothing; on a sandbox 39 hooks in a row over 20 s beside a saved failure, after row 671's fault; in the checks one line in some daemons. A proposal follows after rows 671 and 672.

**Counted in nine checks, beta.78 to 97 (@6524.25, 2026-12-25).** Messages that call a told result "not confirmed" and stale: beta 99 of 110 (used store 54 of 56, fresh clone 45 of 54), stable 0 of 74. In 8 of the last 10 checks at least one hook said nothing with "Busy" after about 16 ms, once 39 hooks in a row on the bed. Two repairs, each its own commit. A: `answers()` in `hook_read/owner/mod.rs` takes only a time-out for "the engine does not answer"; an engine between two states says "would block", which becomes Busy and silence, also with a new failure in the store. It is treated like the time-out. B: a hook proves passes on disk by itself (row 607) but not failures; it does the same for the failures it tells and says "current" when every input is on disk as recorded.

**A, built (@6524.25, 2026-12-25, `2714164ec8` on `a043013a8e`; about 14 product lines).** A refusal at once (`WouldBlock`) no longer ends the hook as "Busy": the saved news is told, not confirmed; 20 of 22 "nothing told: Busy" lines in the last checks are this case. A hook does not wait for an engine that is not ready, except while a finished run settles (`stands`), because otherwise it told the old failure of a file whose run had just fixed it. Measured by @6524.27 on the join, two runs each: during a listing of 2,471 files the hook that tells took 338 to 342 ms with the wait, 42 to 55 without; with an edit every 2 s 80 of 80 were told both ways, none twice, "not confirmed" 29 times with the wait and 18 without. On 2,334 files with this commit 310 ms fell to 19. Beside a large run two messages said "not confirmed" that the base confirmed. Between the end of a run and `stands` a short gap is left; its length is being measured. `squeal-daemon` on Node 26: 1,930 passed; on Node 22 one failure for lack of Python 3.10.

**The gap of A (@6524.25, 2026-12-25).** Between the end of a test and its saved result A asks no engine for 4 to 99 ms with a local runner, as the base. It told no failure that was already fixed more often than the base: local 0 of 74 against 0 of 75 rounds, over a remote runner both 40 of 40, because the result there takes 0.6 to 2.3 s until it is saved; the message says "revision 3 pending" or "not confirmed", and the next hook tells the pass.

## 670. One worktree's coverage record wakes the pass of all six

Found by @6524.37 for row 639, 2026-12-25. The counter that starts the coverage pass belongs to the clone (`coverage_generation`, `registration/mod.rs:55`), so each saved record starts the pass in every worktree, and it does not say for which keys. In the profile of six worktrees 13.5 of 37.5 daemon seconds; in 80% of the passes at least four other worktrees run theirs within 100 ms. A record that lands during a pass gives another one at once; the stable gathers for 100 ms and rests as long as each step took. The shared wake is on purpose (rows 317 and 318): a worktree that waits for a sibling's record judges it. A repair must keep that. First the stable's own cost for this step.

**Built (@6524.37, 2026-12-25, `93b4037738..40ae60acfc` on 665).** A saved record wakes only the worktrees that have its test at its key; also one whose last pass failed, and one more than 1,024 records behind. A record saved during a pass gives one more pass if it is for an own test. Six worktrees and one record: 6 passes before, 2 now. The whole daemon suite is green on Node 26.13 and 22.19. The stable spends 17.5% of its daemon time on this step, Rust before 22%, in about the same seconds. The legs with six worktrees run.

## 671. A fresh clone throws the first edit's first result away

Found by @6524.25 for row 669, 2026-12-25. In all seven fresh-clone checks since beta.76 the daemon's log says "a run or a runner was dropped: stale scheduler selection" for worktree A's first edit. In beta.79's check the first run ended 43.8 s after the edit; its result was not saved, the remote runner was started again, the project was listed whole, and a second run gave the result at 107.7 s. So about 64 s of the 104 to 131 s are this fault (the stable's 65 to 107). Reading: the first run reads files nobody knew, the file gets a new key, and the publication of a first part does not queue it at that key; the engine then starts the old selection and fails. First in line, on row 665's head.

**Built (@6524.25, 2026-12-25, `5cee099435` on 665).** The result is saved under the new key, as in the stable, if that key differs from the selected one only by contents the run itself read, every one of them stood from before the run to its end, and on a remote the run named each new file; otherwise nothing is saved and the file is queued at the new key. Fresh clone, 2,331 tests, first edit to the told failure: local 44.6, 43.3, 47.8 s before, 3.4, 3.4, 2.9 now; remote 33.8, 39.7, 32.4 before, 4.5, 5.9, 4.1 now; one run in place of two. The stable had its result after 34.0 and 47.4 s. A test that asks for a file that does not exist still needs a second run (2.0 to 8.2 s, before 19 to 35). It came with row 560 in beta.76.

## 672. A record that says nothing new takes every key away

Found by @6524.25 for row 669, 2026-12-25. The full listing after a first part writes one pass that only says "these paths are absent", and they were known as absent. The store takes any such pass as a reason to withdraw every key of the worktree (`journal/batch.rs`, `revoke`). The keys come back unchanged with the listing. A failure is told meanwhile, a pass is held back: in beta.81's used-store check the fix message waited 28 s, five hooks said nothing; the same in beta.79's. Repair on top of row 671.

**Built (@6524.25, 2026-12-25, `48d9bbb328`; 17 product lines).** After a run that reads two missing files, all 2,334 stored keys were gone once more for 0.5 to 0.6 s (2 of 2 runs); now never (2 of 2). A path that appears before the next publication takes the keys again: a normal file, an ignored one, one in a nested checkout, live and after a restart. A first run that reads missing files still runs twice.

## 673. A stale selection costs every runner

Found by @6524.25 with row 671, 2026-12-25. When a selection is stale (`run/launch.rs`), the engine retires every host and waits for a back-off. Row 671 closes the one known way to it. If another exists, it should end that tier as not started and queue its files again at the inventory's key, as the branch below it does.

**Built (@6524.25, 2026-12-25, `e2aa031333`; about 15 product lines).** A stale entry is queued again at the published key; no runner is restarted. No way to reach it is known since row 671, so the proof is a mutation: with 671's repair taken out, two tests of 671 pass with this row and report a problem without it.

## 674. An edit during a first run waits two minutes

Found by @6524.25 with row 671, 2026-12-25. A second edit, of a file that only the test's run reads, while its first run is open: the run is refused, and the next one is queued as catch-up work, which waits for 120 s without an edit. The stable keeps the "recent" mark. Rows 622 and 626 are near it; look there first.

## 675. A start beside many checks can end without its proof

Found by @6524.34 with row 662, 2026-12-25. `large::every_hook_answers_with_many_checks` fails now and then under load at the same place: a start or a resume whose proof does not end in its time. In 20 pairs on one sandbox row 662 passed 10 and row 665 13; in 10 earlier pairs 9 and 10; it also fails on beta.81. So it is not row 662's, and a small difference is not excluded.

**Cause (@6524.34, 2026-12-25): the test, not the product.** A start proves the recorded results and then reads the same again to confirm them for the present files; the second read is skipped when less than twice the first one's time is left (row 604), and the text is then "5 of 5 test files matched recorded inputs" in place of "... are current". The test knew only the second wording, so it passed with the weakest text and failed with the better one. All six measured starts answered in time, 1.0 to 1.6 s with a debug build and 20,006 checks. Repaired in the test alone, `89decfa4a3` on row 668's A: each of the three texts counts, a silent start still fails.

## 676. A file with a new inode and old content retires every runner at the first edit

Found by @6524.25 with row 671, 2026-12-25; reproduced on a bed. In the used-store checks of betas 80 to 88 the test machine is awake 44 s after the first edit, connects again at 46 s and lists everything until 100 to 117 s; no first part is published. The edit comes before the background listing ended, the first part looks at its inputs, and `node_modules/.package-lock.json` has the content the store knows but another inode and time, because the check copies the store into a new folder. The engine takes that for a change, retires every runner session and gives the first part up. Bed, 2,334 test files, with row 671: 45 to 82 s to the told failure this way (4 runs), 10 to 13 s when the listing ended before the edit (8). A user meets it after an install while Squeal was stopped, or with a moved store; whether an upgrade in place has it is tested next. About 40 s of the check's 105 to 125 s pass before the machine connects, for another reason.

Decided: on row 671's head, a file that this start sees for the first time, with the stored content, is no change for a runner this start began, but only when its times are before that runner's start or nothing ran in it yet; otherwise as today.

**Built (@6524.25, 2026-12-25, `608fd7ea55` on 677; 33 product lines).** An ignored file that was replaced by a copy with the same bytes keeps the runner, if its ctime and mtime and those of every folder above it are at least 2 s before the start of the runner's session; else the runner goes as before. **A normal upgrade in place never had the fault:** 2,334 test files, a remote on the same machine, stable used and the beta installed over it, first edit 0.5 s after the start: told after 4.6 and 7.4 s. It comes when packages were installed again, or copied as in our check, while no daemon ran: 54.4, 71.1 and 30.1 s without this row, 6.3, 5.4 and 6.6 s with it. The file is `node_modules/.package-lock.json`. So the 115 to 125 s of the used-store check are mostly the check's own way of copying, and 36 to 40 s of them are, by inference, the new guest's creation and boot (later connects take 9 to 13 s).

## 677. A second listing during the first part leaves only the edited test listed

Found by @6524.25 while testing row 676, 2026-12-25; a red test shows it, no real check did. It came with row 560 (beta.76). After a start an edit comes before the listing ends, so the edit's own tests are listed and run first. If anything asks for another listing while that first part is open (a refresh, an input learned by a peer, a run that cannot start), the short list is kept as if it were the list from before, and the whole listing takes it for its answer. The engine then says "ready" with only the edited test: later edits run nothing for the others until a test file appears or goes, or a refresh. Only local Vitest projects with more tests than the first part's limit; remote runners and node:test always ask again. How often a user meets it is being measured. It corrects missing runs, so it goes out alone, right after row 671.

**Built and explained (@6524.25, 2026-12-25, `d1ce0d9368` on 671; five lines in `First::keep`).** The everyday trigger is a Git commit while the first part is open: 6 of 6 rounds lose 499 of 500 tests, with the repair 0 of 10. Not a trigger in four rounds each: saving another or the same file, `status`, `run`, `git status`, a new file; ten ordinary rounds and twenty more without a commit: none. The first part exists above 200 test files and lasts from the first list until the edited test has run, about a second there. No old pass is shown as current, but the summary misleads: "Known failures: 0; all 1 test file current", exit 0, and `run --all` has nothing to do. Only a restart of the daemon (or once a new test file) lists all again. Engine and scheduler suites green on both Nodes but for two tests that need Python 3.13. An own row for later: a listing that goes from 500 test files to one, with no file deleted, asks the runner again.

It goes out alone as beta.97 on beta.93; row 662 follows as beta.98 and rows 616, 623 and 624 as beta.99. Beta.94 and beta.96 were stopped before their checks.

## 678. A listing that shrinks from hundreds of tests to one is believed

Proposed by @6524.25 with row 677, 2026-12-25. The engine takes any complete listing as true, also one that goes from 500 test files to one while no file was deleted; the summary then says "all current". A second question to the runner before such a list counts would have made row 677 harmless.

## 679. A new failure can stay unnamed after an hour of idleness

Found while the review of row 665 was checked, explained from the code by @6524.34, 2026-12-25; not measured. A session that is idle for more than about an hour is removed: its background waiter ends after 3,600 s, and a session with a free lock and more than ten idle minutes counts as gone. The next hook registers anew with the start message. A failure that began in the pause (another session in the same worktree, a person's edit) is then part of "Known failures: N", but is named only if it fits the list of about 25 names, which is in file order. The total is right and "Not shown: N more" points to `squeal status`. The stable has the same ten-minute rule (`src/core/delivery/expiry.ts`), so it is no regression.

Smallest repair: the start message lists the failures that began last first. A new failure is then named beside any number of known ones, also at an ordinary start. No stored format changes; the text differs from the stable's order, so goldens change.

For test beds: Squeal takes the first ancestor of a hook that is no shell or launcher as the agent, and removes the session when that process is gone. A caller that starts a new process for each hook sees "registered at" again and again. Run all hooks of one session from one living process.

## 680. The daemon ends beside an idle session

Measured by @6524.34, 2026-12-25, beta.93 and stable, 60 files, four clones each: a registered session, 690 s without a hook, then an edit that breaks a test and `status --wait` at once. The stable's daemon lives and the answer is the failure after 1.7 s, 4 of 4. The beta's daemon is gone, 4 of 4, and the answer is exit 3, "no daemon is running", without a verdict. The registry lets a worktree go after 600 s without use and ends 60 s later; it does not look at sessions. All betas since row 069 do this. In ordinary use nothing is lost: a hook starts the daemon again (0.33 s at 60 files, 0.4 at 2,000).

| 690 s idle, then prompt, edit, tool hooks, Stop | Daemon | Failure told after the edit |
|---|---|---|
| beta.93, 60 files, 4 clones | gone | 2.4 to 3.6 s |
| beta.93, 2,000 files, 2 clones (daemon ended by a signal) | gone | 2.8 and 3.8 s |
| stable, 60 files, 4 clones | alive | 2.3 to 6.7 s |
| stable, 2,000 files, 1 clone | alive | 3.7 s |

A living waiter keeps the daemon past the 600 s, 2 of 2; then a person's edit wakes neither version (001 D9), and both tell it with the next prompt (beta 0.1 s, stable 0.2 to 0.3). So the gap is a session without a living waiter (headless Claude, a turn that goes on; other harnesses from the code only) and an edit without a hook.

The words are wrong too: beta.93 prints "Current: 1 pass" and `"state": "current"` for the test that the edit broke, above the right last line. The stable says "Edited, not tested yet" and `unseen-edit` in the same state.

Decided: a worktree with a registered session counts as used. Sessions leave by today's rules, and the daemon ends ten minutes after the last one. The words are repaired in a commit of their own. Idle memory with one and with ten worktrees decides whether this goes out as it is.

**Built (@6524.34, 2026-12-25, `48266ae55a`, `8bf859ac49` on `a043013a8e`; 23 product lines).** Tests with an injected clock: a session keeps its worktree for ten hours while the unused one beside it goes; it goes 600 s after its last session and the daemon 60 s later; a session whose agent died without SessionEnd holds nothing; a stuck engine goes after 30 minutes as before. Service tests 505 passed. Idle memory of one worktree with 2,000 test files after 150 s: 71 MiB, stable 301 MiB (PSS); the words went to row 684. Ten worktrees of 2,000 files, each with a session:

| | Stable | Row 680 |
|---|---|---|
| Memory right after the start (PSS) | 3,708 MiB | 1,269 MiB |
| after 150 s of idleness | 1,314 MiB | 1,595 MiB (the test runners close after 120 s of quiet, a little later here) |
| after 450 s | 1,302 MiB | 364 MiB |
| Processor time in one idle minute, three readings | 0.56, 1.50, 0.81 s | 0.98, 0.87, 1.14 s |

After 13 minutes all ten worktrees of both still have a living daemon. Decided: it goes out like this.

## 681. A busy daemon makes a command say there is none

Measured by @6524.37, 2026-12-25, with six worktrees at once. The daemon answers four questions at a time and refuses the next with "busy". `status --wait` and the hooks ask again: 18 of 18 right, median 5.6 s (stable 4.0 s). `squeal start` does not: 7 of 72 starts ended with exit 1, "no daemon could be reached or started … Busy" (stable 0 of 24). Plain `status`, with the places kept busy on purpose, said 7 of 72 times that no daemon has validated the worktree; without that 0 of 120. `run` has the same gap in the code and never failed in 42 calls. Rows 642 and 670 do not cause it.

Decided: ask again after "busy" until the command's own limit, with the retry that is there already.

**Built (@6524.37, 2026-12-25, `adddb8d7e0`, `a3f3787be5` on `a043013a8e`; 85 product lines net).** The hooks' retry is shared by `start`, plain `status` and `run`; only a refusal with "busy" is asked again, a lost reply is not, and at the limit the command says that the daemon is busy. In turns on one computer: `start` in six stopped worktrees at once, 8 of 72 failed before and 0 of 72 now; plain `status` beside 16 clients said "no daemon" 69 of 72 times before and never now (54 say "busy", 18 answer), beside 5 clients 4 of 72 before and 72 right answers now. Open: `status --wait` looks for a daemon for 750 ms only.

## 682. Six daemons on one remote machine leave a test without a result

Found by @6524.35 with row 674, 2026-12-25. Six daemons share one remote machine, a 20 s test is edited every 5 s for two minutes, and three other tests are edited once. Sometimes those three get no result from a run of about 30 s, are not queued again and wait until the edits stop, about 110 s more: 8 of 10 rounds with row 674, 2 of 10 without. In the three rounds that were logged, row 674's lines had no effect.

**Cause, and not row 674 (@6524.35, 2026-12-25).** The remote machine has room for about three of the six daemons. The others wait there, and the daemon counts that wait as running time, so a run was cut for a newer edit after 8 to 16 s of real work, and its short tests queued behind the 20 s test. Rounds with a cut run, builds in turns: base 12 of 24, row 674 9 of 18, stable 3 of 6; the short results came after 76.1, 75.7 and 75.3 s at worst. Always three of six daemons, so the earlier 8 against 2 rounds were not independent. In 2 of 24 rounds of the base a second cause showed: the long test is sent again inside the same run and the finished short results wait for it (54 to 56 s).

**Built, held (`ca4c0fd416` on 674):** the wait for the machine does not count. 0 of 12 rounds cut, short results after 45.7 s at worst, but the long test's own result after the last edit comes after 47.7 s (base 44.0, row 674 33.4, stable 35.1).

## 683. A test that builds a file it imports runs without end

Found by @6524.26 with row 613, 2026-12-25, on real runs with Vitest 5. A test, or a module it imports, writes a git-ignored `dist/` with a time stamp in each run and then imports it. The file is an input of the test, so each run makes its own result old: 187 to 248 runs in 90 s and never a result. Stable 0.1.812, the build before row 613 and the build of row 613 do the same, so no beta brought it. Nothing wrong is said, but the load never ends. When a `globalSetup` builds the file there is no such loop, and a break is told in 2 s (stable 2 to 22 s).

## 684. Without a daemon an edited file is called current

Found with row 680, 2026-12-25. With no daemon, `status --wait` lists the test of an edited file under "Current: 1 pass" and gives `"state": "current"`, `"verdict": "pass"`; only its last line and exit 3 are right. The stable says "Edited, not tested yet" and `unseen-edit`.

**Built (@6524.34, 2026-12-25, `e7b2d58975`, `3be8ffad93`, `1b7b93f4f9` on `a043013a8e`).** When no daemon runs, each named path is compared by its bytes with what Squeal last recorded; an edit is told in the stable's words, and the tests that read a named source leave "current". A touch with the same bytes is no edit. If only the test file is named and the edit is in a source it reads, both versions still say "current". Exit 3 stays.

## 685. A new worktree of a large store hears nothing while tests run

Found by @6524.27 on row 624's line, 2026-12-25. A new worktree takes over 46,949 results while its session is registered. Its first tool hook has to mark all of them as known: it reads them (0.8 to 1.3 s) and reads them again before it stores the mark (0.7 to 1.1 s). If both do not fit into 1.8 s nothing is stored, the next hook starts from zero, and the daemon still works on the old one. Measured with the code of beta.99 and nothing slowed down: 31 hooks in a row cut, a new failure told 52 s after the edit; with a slowed disk comparison 50 hooks and 79 s. It ends when the tests end. In three of the rounds the first or second hook made it. The checks in Cezar never showed it. Betas before 99 do the same; public builds in turns on two sandboxes, up to two minutes of tests:

| Sandbox | Build | Hooks cut in a row | Failure told after the edit |
|---|---|---|---|
| faster | beta.98, 3 rounds | 49, 24, 29 | 4.5, 6.5, 4.6 s |
| faster | beta.99, 2 rounds | 3, 1 | 5.0, 2.9 s |
| slower | beta.98, 1 round | 66 (the whole time) | not told in 2 minutes |
| slower | beta.99, 2 rounds | 66, 66 (the whole time) | not told in 2 minutes |

So beta.99 stays; a slower computer never gets out of it while tests run.

Decided: one query says that all births since the mark are plain passes, the mark is stored up to that number, and the writer checks only that no birth below it changed; no row is decoded, no stored format changes.

## 686. Ten idle worktrees use more processor time than the stable

Measured by @6524.34 with row 680, 2026-12-25: 0.98 s of processor time in one minute, the stable 0.56; later readings (0.87 and 1.14 against 1.50 and 0.81) do not show that the beta needs more, so ten minutes of each are read next. Two wasteful looks were found in one trace: each engine looks for the folder `test/__snapshots__` once for each test file, 6,000 opens of the same missing folder in one burst; and every 3 s the look at the sessions proves the layout of the clone again, twice for each worktree, 3,520 `readlink` calls in 12 s. Built: a listing opens a missing folder once (50 missing snapshots: 51 and 100 opens before, 2 and 2 after), and one look proves the clone once (8 proofs before, 2 after); a clone that was moved or replaced by a link is still refused. Before row 680 nobody saw this, because an idle worktree was let go after ten minutes.

## 687. A rollback can fail once on a process that is just ending

Seen once by @6524.34, 2026-12-25, in the installer's own test: `install.sh --rollback` ended with "EACCES: permission denied, open '/proc/<pid>/environ'"; the next run passed. The script reads all processes, and one that is just ending refuses that for a moment. A comment in the code knows this case, so a path may miss the second try. Not looked into.

## 688. Queued tests are listed as stale, to be started by hand

Found by @6524.34 with row 684, 2026-12-25. A source that 25 test files read is edited and plain `squeal status <source>` asked at once. The stable lists all 25 under "Pending". The beta lists only the 4 that run; the other 21 stand under "Stale: 1 pass … `squeal retry` … runs it once", although its last line says "4 running, 21 queued". The verdict and exit 3 are right, but the agent is told to start what is queued already.

From the same measurement, a file broken and asked for at once with a living daemon, the test file itself or a source, at 0, 50 and 200 ms after the save: neither version ever called the broken test "current … pass", 0 of 240 each. `status --wait` named the failure in every case, for the source after 5.1 to 5.5 s (stable 11.8 to 12.7; the two ran one after the other).

**Built (@6524.34, 2026-12-25, `8c8f708ac0`, `c393f1150b` on row 684; 41 product lines).** The plain call asks the daemon for its queue, as `--wait` does, and says "4 running …, 21 queued behind 4 running". A file of a manual group stays under "Stale" with its retry. The JSON of the plain call has `pending` for these files.

## 689. A start after a held stop gives up with Pi and OpenCode

Found by @6524.37 with row 681, 2026-12-25. On its computer two tests failed in every run, before and after row 681: `held_stop_new_sessions…` and `sessions_open_at_a_held_stop…`. `squeal start` after `squeal stop --until-start` with Pi or OpenCode gives up after 30 s, mostly with "timed out". Not known yet: the cause, and whether CI passes them.

**689 closed as a test set-up.** The Cargo target directory lay outside `rust/target`, so the debug binary did not find the runner bundle, and each registration of `start` ended at once. With the bundle beside the binary both tests pass, 2 of 2, with no product change. `rust.yml` installs no pnpm packages, so there the `update::stopped` tests return before their first step and count as passed.

## 690. An owed commit line makes every silent hook slow while tests run

Found by @6524.27 with its table of 2026-12-25. A hook with nothing to tell normally asks the store alone (0.03 to 0.05 s). While a commit line is owed it does the full read, and only an engine that answers can settle that line. So beside a busy engine each hook waits, reads about 0.3 s, says nothing and marks nothing, and the next does the same. In the check of beta.99 that was 12 hooks of 0.52 to 1.34 s in a row, in that of beta.100 19. Repair: such a hook takes the short way unless the engine can answer now, and one log line names the doubt when a silent hook leaves the short way. Not explained yet: silent hooks of about 0.3 s after a message of 15 checks.

Where the time of a telling tool hook goes (used store, tests running, mean 409 ms): counting the states of the whole worktree 145, the engine's comparison before the read 74 and after it 75, reading the news 43, the short look 20, code and lint stores 16, connect, process, text and delivery 15, rest 22.

**Two hook tests red in beta.109's CI (@6524.26, 2026-12-25): nothing that blocks it.** `late_ready::released_before_the_handoff…`: a fault of the test. A first start creates three stores with 33 disk syncs one after another; with the syncs slowed by 40 or 70 ms beta.109 gives CI's message, with 20 ms it passes. A user on such a disk loses the start message, not the session: 24 of 24 worktrees registered by themselves 0.01 to 0.65 s after Ready and told the next failure (line110). In CI since beta.28 at the latest, 8 of about 189 jobs. `waiter::late_end::the_daemon_restarts_between…`: once in CI's history with this message, not reproduced (127 runs on line110), cause open. Of two forced states one is only the test's; in the other the idle session is not woken, but the next tool call and the next prompt tell the failure. The test keeps its demand and prints which state it had.

## 691. A ready engine is asked twice for each telling hook

From the same table: 75 to 110 ms per telling hook, and 350 to 540 ms right after an edit that the engine has not seen. Repair: one comparison, after the read.

**Repaired (@6524.27, 2026-12-25, `65995e9c8d` on `cez/60735288-691-on-110`).** The time from which its comparison counts was wrong; suites running.

## 692. Each telling hook counts the whole worktree

From the same table: 145 ms per telling tool hook, 178 ms before an edit, where the hook also reads all results (281 ms against 43). Repair: the daemon carries the count along with each write and corrects only the touched files. The carried count must equal a full count after random writes.

**Early numbers (@6524.27, 2026-12-25).** One pair: 439 to 308 ms, stable 257 to 336. It goes in only with a clear gain (over 80 ms) in more rounds.

## 693. The beta never says how many test files the session's own edit touched

Nothing in the Rust daemon writes `rekeyed.<worktree>`, which stable writes and the hook text reads (@6524.27, by reading the code). Later.

## 694. A run planned here whose remote machine comes back stays not current

Found by @6524.37 with row 733, 2026-12-25, seen once in a probe. pytest runs here because its machine is away, and the machine comes back during the run: the result is saved under the same key, the file stays not current, and nothing runs it again until an edit. Proposal: a saved result whose selection no longer fits queues its file once more, as a settled file already is. It costs one run and can give no wrong "current".

## 696. The first edit after two quiet minutes rebuilds the engine's state

Found by @6524.34 on 2026-12-25 while explaining the open case of row 640. After 120 s without work the engine puts its state away (`QUIET_AFTER`, `service/mod.rs`). The first edit after that builds it again: 8.6 s for 2,000 files, 1.3 s without the rest. All keys are withdrawn first, so in that time a hook can neither ask the engine nor prove a saved fix itself. It happens on the base too: with 12,000 tests fixed at once, the first session heard the fix 9.8 s after its edit with row 640 and 10.0 s without, the seven sessions after it 0.5 to 0.8 s, and none missed it. A failure in that window was not measured.

**735 built (@6524.37, 2026-12-25, `d5e2220a59`, `7df5f4016c`).** The first run of a test learns a read that nobody knew, so its key grows at the same revision; the checkpoint compared with the old key and gave up. Now it follows the worktree: a moved key counts with its new value and is asked for once there. 100 files, `start` then `run --all`, ten rounds each: Vitest, Jest and mixed 0 of 10 before, 10 of 10 now; node:test and pytest 10 of 10 on both. A test that changes its own input with every run still ends after three runs. Someone who edits all the time can now keep the command open until its `--wait` ends; before, it gave up at the first edit.

**669 B built (@6524.25, 2026-12-25, `efd9f3b727`).** A hook beside an engine that is not ready proves its failures at the disk, as it did for passes. A proven failure is told as current, and "workspace not confirmed" goes when every file of the message is proven. Asked on purpose while the engine is not ready: 20 of 20 messages with the line before, 3 of 20 now (1 or 25 failing files); with 250 failing files the line stays, but 3 to 5 instead of 40 of the shown failures are "stale" (limit of 4 MiB for the lists). A hook with news takes 61 ms instead of 29 with one file, 288 instead of 158 with 250, not measured in turns. Accepted limit, as for passes since row 607: a changed environment of the runner that leaves no trace on disk is seen only when the engine has stored it.

**The rest of 20 s (@6524.25).** `globs::an_ignored_file_meanwhile` sometimes waited more than 11 s: it is the planned rest of background work after a run was cut short, the same number as in the stable (`quiet.ts`). Only the test gets more time.

**Built (@6524.34, 2026-12-25, `3ee5b8191e` on `cez/60735288-696-on-110`), suites running.** 2,000 test files, after a pause, start of the test (told) in s, here / stable: new document 1.27 (1.84), 1.11 (1.81) / 5.57 (6.46), 8.82 (10.59); new source 1.33 (2.13), 1.36 (2.14) / 13.22 (14.4), 11.33 (13.11); deleted file 1.09 (1.77), 1.04 (1.77) / 7.33 (8.53), 8.07 (9.34); new test 1.22 (2.08) / 8.05 (9.19). Without a pause: 0.64 (1.61), 0.67 (1.62), before 1.02 (1.93), 1.14 (2.0).

## 697. A group's run right after a start ends without a verdict

Found by @6524.37 with row 735, 2026-12-25. `squeal run tests --wait` right after `squeal start` exits 3, "20 test files without a current result", 4 of 4 with Vitest and with Jest, while all 100 are current. A group's request is not a checkpoint, so row 735 does not reach it. Repair: the same rules.

**735, 697 and 737 handed over together (@6524.37, 2026-12-25, `91d2311346` on `cez/60735288-line112`), after beta.113.** 737: a run that ended without a result keeps its reason for each file (`unknown-files:<worktree>`, the newest 256, while the file's key is the same); the hook, `status`, `status --wait`, `run` and `why` read it. `run --all` waits for files that run again and names each one without a result; a checkpoint that was given up keeps exit 3. Trials with a killed runner and a 6 s limit in Vitest, node:test, Jest and pytest: every file named with its reason, the session hears UNKNOWN once, as with the stable. Full suites, tests of four crates at once: 9 failures on Node 26 and 5 on Node 22.19, three of them the bed's folder, the rest pass alone (`update::live` 13 of 13); the base was not run the same way, so CI's names are read one by one. Left different: a dead pytest run loses the files that had finished (731), "signal 9" for SIGKILL, no run log in `why`. 693 needs its own look.

## 699. A wait for a busy engine counts as the time of a comparison

Found by @6524.26, 2026-12-25, from a red test in beta.110's CI. The engine remembers how long its last comparison with the disk took. After 200 to 800 ms a hook leaves out its early comparison (032-549), and its only one is the last, which waits to the end of the 1.8 s if the engine is busy. A comparison that was cut off because the engine was stuck inside it leaves its wait behind as that time. On line110, with an ordinary comparison of 7 to 30 ms: in 10 of 20 rounds the first hook gave up inside a comparison, and 10 of 10 times the next one took 1.80 s and said nothing; the hook after it told the failure. No case with the engine free again, with a refresh between the hooks, or with an engine that lists. Beta.109 has the same code.

Repair: a cut comparison counts as 200 to 800 ms only if the last complete one was not quick (under 200 ms). Kept: every complete comparison, a cut one after a slow one or with none before, and a cut one of 800 ms or more (032-625 needs it). Left: in a repository whose comparison really takes 200 to 800 ms a stall during the last one still costs the hook its time.

**Repaired (@6524.26, 2026-12-25, `cez/60735288-wait-699`).** The 20 rounds again: the first hook gave up 20 of 20, the next one was slow 0 of 20 (0.61 to 0.64 s, failure told). With no complete comparison before it, the state after an upgrade: 6 of 6 cut before, 0 of 6 now. A comparison that really takes 0.7 s: each failure and fix told by the first hook, 8 of 8; until a Stop has measured one they say "Recorded at revision". Wider hook tests running. Planned in one beta with 691 and 692.

## 700. A new file with a longer extension does not run the test again

Found by @6524.34, 2026-12-25; the stable has it too. Vitest is running, `resolve.extensions` has `.web.mjs` before `.mjs`, and a test imports `./foo`, which is `foo.mjs`. Someone creates `foo.web.mjs`: the import now means that file, but the test is not run again and its old pass stays current. After a pause it is right. Cause: `resolutionBases` in `src/runners/vitest/graph.ts` takes off only the last extension of a new file's name. Red test `d3904f45b0` on `cez/60735288-698-red`. Repair: take off every configured extension that the name ends with. Shared TypeScript; it corrects a wrong result, so it is published alone.

## 701. node_modules counts as the project's own files when git does not ignore it

Found by the joint review (@6524.40, 2026-12-25). A repository with an installed `node_modules` and no `.gitignore`, the stock Vitest config, two test files; ten edits, each beside a plain `npx vitest run`: beta.89 and beta.104 end with "unknown" 10 of 10 after "inputs changed during 3 runs", since Vitest writes `node_modules/.vite/vitest/<hash>/results.json`; the stable has a current result 10 of 10 (1.0 to 2.8 s). In that bed `node_modules` was committed as well; with a normal `.gitignore`, also with `node_modules` as a link to another worktree's, beta.104 has a current result in 20 of 20 (0.4 to 1.5 s). Which of the two states does it is being checked first. No result is wrong. Outside the reviewed range, so it does not hold back the landing. Until then: put `node_modules` into `.gitignore`.

**Not rare (@6524.37, 2026-12-25).** Two Vitest files, stock config, one round per cell, five edits, current results beta.104 / stable: ignored 5 of 5 / 5 of 5; not ignored and not committed 0 of 5 / 5 of 5; committed 0 of 5 / 5 of 5. No plain run beside it is needed: the first `run --all` after `start` already ends with "2 unknown". So a new project without a `.gitignore` has no result from the first minute. Probable cause (`keying/index.rs:329`): each changed path below a `node_modules` counts as a change of all test files; the stable's watcher sees the path too, but no test has it as an input. Moved up, next for @6524.37, published alone.

## 703. A first start writes to the disk 33 times, one after another

From @6524.26, 2026-12-25. A daemon's first start creates three stores (results, code, lint) with about 11 disk syncs each, in a row. On a slow disk that takes longer than a hook's 1.8 s, and the start message is lost. The stores do not depend on each other, so they can be created at the same time, and one store's creation up to the switch to WAL can be one, with one sync of the file and its folder: 33 in a row become about 4.

## 702. A hook whose last comparison is cut says nothing

From 699 (@6524.26, 2026-12-25). Where a comparison with the disk really takes 200 to 800 ms, a hook makes only its last one, and if the engine stalls during it the hook uses its 1.8 s and says nothing; the next one tells the news. Idea: end the last comparison 0.3 s before the hook's own end; if it is cut there, tell the failures as recorded and hold back the fixes.

## 698. Any created or deleted file throws away all import lists

**696 measured (@6524.34, 2026-12-25).** The slow case is not the pause alone, but a file created or deleted after it. Plain edit after 130 s of rest, told by a hook, Rust / stable: 504 tests 1.11 / 1.05 s, 2,004 tests 1.12 / 1.10, 12,000 tests (2,000 files) 1.9 to 2.5 / 1.7 to 2.0. The same with one file beside it, 12,000 tests: new `docs/n.md` 14.1 / 6.8, new source file 10.0 / 6.6, deleted source file 12.5 / 7.6, new test 11.4 / 8.1; without the rest 1.9 / 1.4. One round each. Of the 9.2 s for a new file 8.2 are the import lists of all 2,000 test files, read again in a cold runner: `begin_scan` in `scan/cache.rs` throws all of them away for any created or deleted file. The rest saves about 150 MB per clone (237 to 77; stable 478 to 744, at rest 286) and stays.

Order: first 696, the edited files' own tests and those the old lists name are read and run before the rest, as at a fresh start; no result counts on an old list. Then, with its numbers, 698: keep the lists a created or deleted file cannot change. A kept list that is wrong would give a wrong pass, so 698 needs every way to resolve an import as a test against a full read, and a strict review.

**697 built (@6524.37, 2026-12-25, `e22da0c8cb`, `341302ba39`, `957f1fc876`).** A group's request and one of paths follow their files by the checkpoint's rules. 100 files, `run tests --wait` right after `start`, ten rounds: Vitest, Jest and mixed 0 of 10 before, 10 of 10 now; node:test and pytest 10 of 10 on both; no slower. Someone who edits all the time during `run --all --wait`: the stable ends at the first newer revision with exit 3, here the command ends at its `--wait` with exit 3 and says that the deadline passed.

**The joint review's silent sessions (@6524.40, 2026-12-25).** With 3,000 failing and 11,000 passing tests, five sessions in a row on beta.100 heard nothing, each hook cut at 1.8 s. On clean copies of the same store the betas 89, 100 and 102 told all 3,000 at every start, 9 of 9 (0.6 to 1.1 s; stable 0.6 to 0.7). The first set-up's daemon was dead by the time it was looked at and its own session script was gone, so the cause is not explained: a dead daemon or a wrong runner path in that set-up fits, and neither is proven.

### 704: An edit between a runner's new list and its environment restarts the runner

Found by @6524.35 on 2026-12-25, in published betas too (the code is in `69e12f5fe0`, which beta.107 holds). When an edit arrives after the runner has listed its files again and before it has reported its environment, about a millisecond, the next scan knows each file twice, says "duplicate test closure", and the runner is dropped and started again; some files run once more. No result is wrong. A test aimed at that moment fails 4 of 4 on plain line113. The repair is 8 lines in `scan/cache.rs` (`5f53ddf291` on `cez/60735288-takeover-on-113`). It blocks no beta and joins a later one.

**669 B joined with beta.110's code (@6524.25, 2026-12-25, `f1354a39ae`, `50dfca531a`, `3011e4df41`).** One look at the disk per hook proves failures, passes and 640's fixes, at most 4 MiB of lists and within one time limit. "Not confirmed" beside a right message, before and with B, the hook sent on purpose while the engine is not ready: 1 test file 18 of 18 and 8 of 18 (all eight 0.1 s after an edit of another file), 25 files 18 of 18 and 0 of 15, 250 files 4 of 4 both, but with 1 to 5 of the 40 shown failures marked stale instead of 40. The cost is about 15 to 45 ms for a hook with news. Repeats, 60 runs of 86 tests each: 12 with a failure on B, 14 without it. Suites: 1,993 passed on Node 22.19; 1,992 on 26.13 with one failure for a missing Python. Open before it goes out: the test of inputs that moved while the hook ran now accepts "current" in every case; only the case of a new test file may, so the other three become strict again and run 60 times.

**669 B held (@6524.25, 2026-12-25).** With the three cases strict again, on B over `f312c13c30` and under load, 1 of the first 18 rounds told a failure without "not confirmed" after `squeal.config.json` had changed. So the earlier explanation, that only a new test file gives that text, was wrong. Either the engine answered and called it current, which beta.110 without B could do too, or B's own proof compares only the files in the key's lists and misses the configuration. Looked at first: whether 640 and 625, which are in beta.110, can do the same with a pass.

### 705: Python's cache folders count as inputs of a test that walks a folder

Read in the code by @6524.37 on 2026-12-25, not tried. The stable leaves `.venv*`, `__pycache__`, `.pytest_cache`, `.ruff_cache`, `.mypy_cache`, `.tox`, `.nox`, `.hypothesis`, `__pypackages__`, `*.pyc` and `*.pyo` out of what a test was seen to read (row 011-484). The engine does not; only the CI export has the list. So such a test can get a new key, and run again, when only a cache changed.

**701 built (@6524.37, 2026-12-25, `589b869d91`..`a36ee94ff3`).** Below a `node_modules` that git shows, only the files an install is known by count. Two Vitest files, five edits, results that are current: `.gitignore` has it 5 of 5 with beta.104, 701 and the stable; not ignored or committed 0 of 5 with beta.104, 5 of 5 with 701 and the stable. A real `npm install` to a new version and back is seen, a hand edit is not, as in the stable. Engine tests 521 of 521 on both Nodes. It also holds a repair for row 704: a run that ends between the list and the environment, for example by a commit, no longer lists each file twice. Not tried: pnpm, yarn and bun with a shown `node_modules`, Jest, a remote machine.

**Beta.110 is cleared of that fault (@6524.25, 2026-12-25).** On `8d5025e1b8`, without B, `squeal.config.json` was changed before the hook, between the engine's scan and the hook, and during the look, four rounds a case, engine silent and answering. A fix told from the disk (640, 625, 607) always carries "workspace not confirmed", or nothing is told; with the engine answering it is "observed at revision 2, revision 3 pending". Ten seconds later the new failure is there each time. 640's proof does not look at `squeal.config.json`; without B that can tell an old fix with "not confirmed" where it could have been held, never as current. B takes those words away by the same proof, and that is its whole fault. Not covered: Vitest and pytest beds, variables of the runner's process.

### 706: A hook with news compares the whole worktree and all results

Measured by @6524.27 on 2026-12-25, used store, 46,000 results, beta.110's code with 691 and 692, mean of a clean machine: 344 ms, the stable 181 by median. The largest parts: comparison of the worktree with the disk 114 (git status about 60 % of it, then the stat of 7,429 paths), check of all current results against the engine 71, the read of what is to be told 47, a short look at the store 25, connection 20, the engine's publication 19, code and lint stores 15, process 7, count of all states 4 (95 without 692). To try: compare only the inputs of the files that the message names, or beside the read; check only the files written or changed since the last checked read, noted as 692 notes them. The sum of the parts would be about 180 ms. No code yet.

**691 and 692 (@6524.27, 2026-12-25).** 691: 552 to 441 ms, median of 9 rounds. 692 on top, all rounds of both machines 436 to 371 ms; on the clean one 441 to 339 (95 % range of the gain 90 to 108), on the noisy one 15 ms (-17 to 47). Suites of 691: 110 test programs, all passed but one library test per Node, `fast::live::moved` (13 of 40 without 691, 16 of 40 with it, under load) and a timeout in `registration::faults`. Open: `a_stop_that_a_decode_holds_to_its_end...` failed 9 of 24 with 691 and 2 of 24 without; no news is lost.

**Betas 112 and 113 taken back before their check (2026-12-25).** `run::newer_revision::a_changed_config_has_no_verdict` failed in 4 of 4 Linux jobs (x64 and arm64, both candidates) and passes on beta.111: when `squeal.config.json` changes during `run --all`, the engine ends its work on the worktree ("Unavailable", exit 3, no wrong pass). Row 704's repair is being tried as the cure (@6524.37). Both numbers get a new commit.

### 707: A new file that takes over an import starts no run with node:test

Found by @6524.25 on 2026-12-25 on line113 with B, engine working: `val.js` created beside `val.json`, both reached as `./val`. The key stays the same and no run starts within 10 s, though the result would now differ, so an old pass can stay. Row 700 is the same for Vitest and longer extensions. Not known yet: the stable, the published betas, the other runners.

**669 B dropped (2026-12-25).** Its proof compared the files a test is known to read and the runner's environment files. A key holds more. Forced, engine silent, changed before the hook: `squeal.config.json`, an installed package and a new file under a declared `inputs` pattern were each told as current. The package case matters most: a test fails for a missing package, it is installed, and the next hook would call the failure current. Copying each rule of the key into the hook would hold only until the next change of a key, so only the engine says "current". A test forces the three cases on the line without B, so nobody repeats it. What still lowers the number of "not confirmed" messages is an engine that answers in time (690, 691, 699).

### 708: A panic in the engine leaves no reason

Found by @6524.37 on 2026-12-25. `record_ended` is written for an error, not for a panic. After one, `squeal status` says only "no daemon has validated".

**The panic of 602 (@6524.35 by reading, @6524.37 by a run, 2026-12-25).** `capacity/turn.rs:223`, "local tier exceeds this registration's offer". Since 602 a run that ended cleanly gives its place back before its save and is marked "answered" in the scheduler. A changed configuration replaces the scheduler (`prepare()`, `drive.rs`) while that run is unsaved; the new one does not know it and counts it as holding a place (`scheduler/plan.rs:207`), the pool has no offer for it, and the registration dies. Plain line113 passed 2 of 10 of `a_changed_config_has_no_verdict`, with row 704's repair 3 of 10, so 704 is not the cure. The repair keeps "answered" with the run itself. Being looked at with it: the new scheduler numbers its runs from 1 again, so an unsaved old run and a new one could share a number; whether that was possible before 602 is open.

### 709: A module that a plugin builds from a folder does not name its files

Seen by @6524.34 on 2026-12-25 while planning 698. A Vitest plugin that builds a module from the files of a folder, as routes by file do, names none of them, so a new route file does not run the module's test. Not measured yet, also not with the stable.

**696, 700 and 698 (@6524.34, 2026-12-25).** 696, a module with 12 test readers in 2,000 files: the first results after a pause come 1.5 to 1.6 s after the edit, before 13.4 to 15.3; the last of the twelve on average about 1 s later (at worst 3), warm 0.1 to 0.2 s later. Stable after a pause, first run 5.6 to 13.2 s. The old lists decide only the order; each test's list is asked again before its key is made. A new document alone, and any change beside an open run, make no first part. 700: every configured extension a name ends with is taken off, for deleted files too; 0 of 54,181 file names in this repository select more than before. Suites on both Nodes passed but `globs::an_ignored_file_meanwhile`, a timing fault of the test: 21 of 40 red with beta.110's engine, five at a time; `50dfca531a` repairs the test. 698 closed. The paired benchmark was not run.

**707 corrected (@6524.25, 2026-12-25).** A new file that takes over a plain `require` or `import` is noticed: stable, beta.108 and line113 run the test again after 0.4 to 1.2 s, with node:test, Vitest and Jest, one round each. What nobody notices is a path taken by `createRequire(import.meta.url)` in an ES module, also the stable: no run in 45 s. One round on the stable: a file made while the daemon is stopped is not noticed at the start with node:test. Three rounds for all three versions are running.

**The hook tests on line113 (@6524.25, 2026-12-25).** The 7 and 8 failures were the machine: on the same sandbox line113 without B now passes 146 of 146 twice, with row 704's repair twice, with B 152 of 152; the two red runs had taken 306 s against 134 to 179 now. The panic of 602 is in none of the logs. The test that an old fix keeps "workspace not confirmed" after changed settings, packages or a new declared file is `63df918a6d` (tests only), for a later beta.

**702 built (@6524.26, 2026-12-25, `178f9a6244`, `ad2f5fc028` on 699).** The last comparison of a tool or prompt hook ends 0.3 s before the hook does; then failures are told as recorded and passes are held back. A real hook against a git that hangs, 12 runs a build: a failure as news 1,800 ms and no answer before, 1,509 to 1,511 ms and told now; a fix as news 1,512 to 1,515 ms, told by the next hook in 16 to 18 ms. 1,112 runs of the 556 hook tests over both Nodes, none failed. The cost: a comparison that would have ended in the last 0.3 s proves nothing any more.

### 710: The first edit after a start with a new remote machine loses its runner

Measured by @6524.25 on 2026-12-25 with a new virtual machine for each start: in 6 of 7 starts the first edit's runner was dropped, "routed invalidate timed out after 30000 ms", on beta.110's code with and without 676 and on line113. The result then came after 96 to 165 s, once not within 180; in the one start where the machine was ready in time, after 40 s. The first call on a machine that is not connected yet may take 300 s when it is `testFiles` or `affected`; after an edit it is `invalidate`, with the ordinary 30 s (`remote/discover.rs`). A new machine took 37 to 77 s to its first list, most of it its own start.

**676 measured on two machines (@6524.25, 2026-12-25).** Used store of the stable, packages laid again, first edit 2 s after the start, a machine that is already there: 66.8, 42.3 and 38.9 s without 676; 10.0, 9.7 and 8.7 with it.

**707 closed (@6524.25, 2026-12-25).** Two rounds a cell, stable, beta.108 and line113: a new file that takes over a `require` or an import runs the test again in 0.4 to 1.9 s with node:test, Vitest and Jest. `createRequire(import.meta.url)` in an ES module: nobody. A file made while the daemon is stopped: the betas notice it at the start (1.3 to 2.7 s), the stable does not.

**694 and 739 built (@6524.37, 2026-12-25, `a0ee01caff`, `208e06d7eb` on the repaired 113).** 694: a pytest file that ran here while its machine was away is queued once more when the machine is back. 739: `squeal stop` reads the reports of the runs it ends and saves the finished files, at most 10 s; with three files and one hanging it keeps the same files as the stable (Vitest 2, Jest 1, pytest 1; before, none), in 156 to 348 ms. An edit just before the stop is run again after the start. Suites on Node 26 green but one test, once: `daemon::remote_walk::held::a_bound_walk_runs_the_owed_file_without_client_traffic`, "the owed request ran twice", then 42 of 42 with and without these rows. Its cause is open; if CI shows it, it is not to be called a known flake.

**709 measured (@6524.34, 2026-12-25), stable and beta.108 the same in every cell, one run each.** A plugin's module made from a folder as text: a new, edited or deleted route leaves the old pass, called current, also with `addWatchFile` on each file. With `addWatchFile` on the folder the test never gets a result ("changed on disk after this run loaded it"). With an import, a lazy import or `import.meta.glob` per file, only the new route is missed. A glob in an ordinary source file is seen. Way out in both: `inputs` for the test in `squeal.config.json`. `sources.ts` already knows the files a virtual module declares and uses them only for the check of a run; the smallest repair puts them into the key.

### 711 After a crash during a Vitest run the daemon starts once and then never again

2026-12-25, found by the joint review of beta.105 to beta.113 (@6524.41). Beta.104 has it, stable 0.1.812 does not (7 of 7 fine).
After `kill -9` of the daemon during a Vitest run the first start clears the old `registration-*` folder. The orphaned runner
still lives and makes the folder again (recursive mkdir for its coverage folder) with the normal mode, 755 or 775. At the next
start `service/temp.rs` calls `cleanup_abandoned`, whose `validate` wants exactly 0700, and the error ends the daemon ("need
canonical private registration temp parent"). Nothing removes the folder. The session start exits 0 and says nothing.
Way out, in the notes since beta.111: `chmod 700` on the folder. Repair: a leftover folder of the own user inside the private
parent is made private and cleared, or left alone; it never ends a start. And a start that fails is told at the session start.

### 712 A pytest failure through a computed import stays after the repair

2026-12-25, found by the joint review of beta.105 to beta.113 (@6524.41), 1 of about 1,000 random rounds, forced 4 of 4 on the
113 build and 4 of 4 on stable 0.1.812; beta.104 says "unknown". A new test file loads a module through a computed import and the
module does not load (syntax error, an error while it loads, or missing). The run is saved as "fail, current", but the module is
not in its key, so its repair runs nothing and is never told; `status --wait <module>` says that no test file holds it. It ends
with another change the test reads, or with `squeal retry`. Possible repair: the file of the error, or the missing module's
name, belongs to the reads of a failed run, and without it such a failure is not called current. Parity, so no blocker.

### 713 A resting daemon whose runtime folder is removed stays out of reach

2026-12-25, found in the review of row 711 (@6524.41, script `deaf.py`), on the 113 build and on 711's. While the daemon rests,
`<runtime>/squeal` is removed; a last logout does this to the whole runtime folder and leaves the daemon alive. It holds the
clone's lock, but nobody can reach its socket. Each `squeal start` waits 30 s and ends with 1 without a cause, each session start is
silent, and it was not over after 120 s. Stable 0.1.812 recovers in 13 s. Way out: `squeal stop`, then `squeal start`.

### 714 The first session after an upgrade starts without a message

2026-12-25. In each check on the used store the first session start after the switch runs its whole 1.8 s and says nothing (beta.112:
1.803 s, empty); the message comes with a later tool call. Wanted first: where the time goes, five upgrades, beside a cold start and
the stable; then a proposal.

Evidence (@6524.27, copy-like store of 46,949 results): not the daemon's start. (1) After an upgrade the first start copies the stable's
proofs in one write job, 0.5 s with a warm disk cache and 6.5 to 12.5 s with a cold one; every vote waits for it. (2) Each cold start
reads the code store's line, 4,944 random reads, 0.6 to 0.9 s, after the point where row 604 cuts. Cold, beta.112: 5 of the first 12
sessions after an upgrade silent, a plain start 4 of 4; stable none. A trial that copies 8 files at a time and reads the line beside the
registration: 0 of 15 and 0 of 5. On a disk limited to 2,500 reads a second the start stays silent and the first tool call tells it.
Decided: both. The rule "only the registration's transaction copies" changes to small steps with a note of what is owed.

### 715 Most messages say "not confirmed" beside a right result

2026-12-25. Beta.109 to 112: 11 of 12 told results per check, stable 0 of 8. The counts of row 669 are older than the faster engine;
a tool call now takes 0.05 s, so there is time to wait for the engine's word. Wanted first: each told result with the engine's state
and answer; then a proposal. Only the engine may call a result current (part B of 669 was dropped for that reason).

Evidence (@6524.25, checks of beta.109 to 112): 44 of 48 beta messages unconfirmed. For 40 of them the engine had verified the edited
test but refuses to say so while it still lists the other files; the list was whole 42 to 66 s later, so waiting does not help. The
other 4 fit a hook that stops waiting after 0.3 s for an engine that settles a run (from the times, not reproduced). A prototype in
which the engine answers for the named files only: 6 of 6 confirmed at the start, beta.115 0 of 18; 0.03 s, or 0.4 s with a slow
comparison. Giving the hook the engine's normal answer for that part was worse (first failure 19 to 27 s after the edit, not 6 to 8).
Decided, one change with 716: the engine answers "are the results of these files current?"; a hook with test news asks it with the time
left; a hook without test news no longer waits those 0.3 s. No, an old engine or a timeout gives today's text.

### 710, repaired

2026-12-25 (@6524.25), `e01ab0fd78`, `5585295661`. One thread plans for a routed runner. The first listing holds it until the machine
is there, the edit's `invalidate` queues behind it, and the queue time counted against its 30 s; the lane was thrown away. Now
whatever waits while the lane connects has the start limit (300 s from the start of the connection). Real starts, edit until its
failure was told: guest there within 30 s 72.6, 39.5, 34.5 s before, 42.6, 43.2, 35.3 after; held 30 s longer 103.8, none in 150,
133.2 before, 78.1, 91.0, 84.0 after; lane lost in 4 of 6 starts before, 0 of 6 after; stable 138 and 192 s (one start each).
Local runners still wait for the lane's first listing: one start with an edit in a local node:test file, stable and before none in
120 s, after 40.9 s. No row for that now.

### 716 Tool calls wait longer while waiting tests catch up

2026-12-25. Used store, tool calls while tests run, middle case: beta.109 to 112 0.05 to 0.06 s, 113 0.16, 114 0.17 (6 and 7 calls;
stable 0.11 and 0.15). All of them lie in the last part of the first fix, where the older tests catch up. Single calls of 0.15 to
0.16 s were there in 109 to 111 as well; since 113 nearly each is, and in 114 two took 0.48 and 0.53 s. Likely reason: row 734 runs
that catch-up several files at a time, so a call meets a run that ends or a listing more often. Not proven.
@6524.25: a call is slow when a run has ended and its results are not settled (109 to 112 median 0.139 s, 113 and 114 0.167); the read
of all recorded results takes about 0.1 s of it, and the calls of 0.5 s fit the 0.3 s wait on top. The check did not keep the beta's
daemon log, which names the reason of each hook; it will.

### 742 The first tool call after a branch switch

2026-12-25 (@6524.25, evidence only; the row is on the board since beta.113's runner numbers). The hook waits, at most 0.5 s, until the
engine has published the new HEAD, so that a commit's report comes with the same call. The engine publishes it after the new listing;
stable lists later. Sandbox, 100 files, 30 changed: pytest 442 to 480 ms, of which the listing 273; the same switch with a reading tool 14 and
140 ms; 200 files 516 to 629. The daemon's log line starts after this wait and does not show it; 715 adds it. Later: (a) wait only for the
commit's report; (b) pytest: keep the environment that was read while its files are the same.

### 717 A declared input that Git ignores

2026-12-25 (@6524.43, beside the review of the take-over chain; released stable 0.1.812 and `27ffc9d2c0` alike). `"inputs": ["local/**"]`,
Git ignores `local/`, the tests read it through a child process, and only that file changes. Content of a file that was there at the
start: Vitest and Jest right, node:test and pytest keep a wrong pass. A new file: all four keep it. `run --all` does not help, `--force`
does; after a restart node:test stays wrong. With a declared input that Git does not ignore, changed at the same moment, all are right, so
the trigger or a fresh read seems to be missing (not traced). @6524.37, after 664.

### 718 A new file that settings lead an import to

2026-12-26 (@6524.31, beside the review of row 598). In an open worktree a new file takes an import over because a setting leads there: a
list of tsconfig targets, a single target that did not exist, `baseUrl`, `rootDirs`, `moduleSuffixes`, `resolve.extensions` with several
parts or a dash, an alias in the Vitest config to a file that did not exist. The old pass stays; `status` and `run --all` call it current.
@6524.37, released packages, 33 cases: beta.115 wrong in 17, stable 0.1.812 in the same 17 of the 24 read so far; in the beta stop and
start repairs all but the alias, in stable it did not in the five read. Stable is right, and the beta wrong, in a second worktree that has
only taken results over (4 of 4). Cause by reading: `src/runners/vitest/stale.ts`, `staleTransforms`, shared by both: after a new file only
modules whose present target has a similar name are read again. The engine does ask for every file; the runner answers from Vite's kept
transform. Repair in the shared TypeScript; 598's names rule needs the same.

Built 2026-12-26, `2e0a100744` (red), `869b01d3f6`: the adapter keeps each question that Vite's resolver answered, asks it again when files
come or go, and loads the modules with another answer anew (`src/runners/vitest/asked-imports.ts`). 33 cases, the project's own Vitest as
judge: 0 wrong (base 12, beta.115 and stable 17); 8 more: one stays wrong, a computed import through a target list (row 712); a second
worktree with results taken over: 0 of 12. The environment field `leadsImports` (tsconfig paths, an own plugin that resolves, an alias for one
file) makes such projects run once after the update; an older wrong pass through a folder alias or a root path with the file's ending, whose
error the test catches, stays (accepted: B would run every project with an `@` alias again and still miss root paths). Asking once per folder
is not safe: tsconfig `references` give two files of one folder different paths. Cost: row 765. Jest and node:test: row 766.

### 719 Imported CI results save no run

2026-12-26 (@6524.41, note of the joint review of 114 to 117; proven on beta.113 and `e41074d218`). `squeal import` gives the results the
daemon's own keys, and the daemon runs the tests all the same; with `lookup-only` they stay `unknown`. Stable shows all 12 of the same
files as current without a run. No wrong result, only lost work. Tried with `squeal import`, not with results fetched from CI. The
take-over chain (655) may already answer it: try there first.

### 760 to 763 The first full pass of Squeal's own repository

2026-12-26 (@6524.26, released beta.115 upgraded in place over 0.1.812, new worktree with an own commit, no edit). 2,924 test files; 217
done after 9 minutes, stable needed 35.5 for all. No wrong pass. From the run reports:
- **760**: the first run of 200 ended after 42 files, "an edit arrived during a backlog tier". Files whose key moves by what their own run
  read are queued as an edit (`plan.rs`, `Origin::Edit` when nothing changed), and an edit cancels a background run. Stable: 13 runs, none
  cancelled. After 27 minutes: 928 files, 3 of 9 runs of 200 cancelled this way, 1 lost to 762. The key can also move before the file's own
  run, when another running test writes scratch into a folder it lists.
- **762**: the second run ended "crashed" after 52 seconds. Cause: `listing/inspect.rs` reads a folder twice and refuses when it moved in
  between; a running test wrote into a folder that some test lists; `step()` counts the error as a fault of the whole engine, loses every
  open run, retires the host and lists again (200 files, 52 s of run, 58 s of listing). No wrong result.
- **763** (no board row yet): 10 to 65 seconds between two runs, one engine thread at 100 per cent. Cause open.
- **761**: at the first list after a start every test that an edited file reaches is edit work, without the cut (`plan.rs`,
  `first_edit_of`). Stable cuts there too (`edit-cut.ts`, `cutAtStart`). The first part of row 560 helps only when exactly one test has the
  source's name; 21 of 67 sample sources have two. The same after an edit of `vitest.config.ts`: 230 groups of 4 in 7.5 minutes.
