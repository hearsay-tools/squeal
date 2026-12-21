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
