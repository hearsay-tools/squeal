# Beta.7 proposal: prove the installed build on the failed workflow

2026-12-21. Planning only. No new release, live provider run, host change
or waiver authorized. The host is back on 0.1.812. Use isolated fixtures
and disposable Boat for builds. Never operate on the reporter's checkout,
leases or guests. Keep real paths and account details out of the evidence.

## Starting point

Freeze at `checkpoint/032-r6-02` (`662076ccf4359a1f669cfbc4c3c92521572618f3`).
It includes the changes through the [joined settings checks](beta-5-r6-host.md#420-checkpoint-2026-12-21),
not host service activation. Its installer and updater still select beta.5.
This is not a verified release build. Do not copy the [beta.6 waiver](beta-6.md#publication).
Keep 397, 398, 414 and 415 separate until a failing case requires a join.
Keep independently tested source checkpoints before each join. 424 and the
following checks are prerequisites, not a request to finish the entire backlog.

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
used one fresh guest at a time and a different version stamp.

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

## 428. Old hooks after the switch

Use /worker. A pre-upgrade Claude session started a new 0.1.812 daemon
beside beta.6 after cutover. Both opened the same clone store. This was
observed separately from 425. Reproduce in a disposable HOME with a session
that cached its command before installation. Check the reverse switch too.
Propose a safe cutover or refusal before edits. An instruction to restart
sessions did not prevent concurrent writers. Do not kill harnesses or
change the stable plugin distribution. See ADR 0006 decision 6.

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
