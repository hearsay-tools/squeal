# Issue 339: dispatch after a machine lease is lost

2026-11-30. Recommendation: approve a repair of busy-lane lease revocation under
026 D15.4, with handover and result acceptance covered by its regression scope.

**Verdict: synthetic continued dispatch after lease loss reproduced.** The exact
reported 0.1.675 to 0.1.676 handover, missing-module FAILs, tree-differs UNKNOWNs
and restart persistence were **not reproduced, because** this bounded probe
injects the reported ownership mismatch into a temporary registry and uses a
fake provider and runner. It neither performs a plugin handover nor runs the
reporter's project. No live reproduction was attempted: the cheap probe answered
whether a lane can keep using a machine it knows it no longer leases.

| Question | Answer | Evidence |
| --- | --- | --- |
| Can a daemon dispatch again after renewal discovers another owner? | Yes, when a run is busy during the loss callback; two subsequent runs used B's machine. | **verified by experiment**, source 0.1.679, probe below |
| Does any lease loss leave the lane stuck? | No. Idle control closed its host and acquired another machine. | **verified by experiment**, same probe |
| What makes the busy case persist? | Renewal stops its timer, loss requests ordinary sleep, busy sleep refuses, and a ready lane keeps its cached host. | **read in source code**, 0.1.679; relevant files byte-identical to 0.1.676 |
| Did this cause the original handover, failures and failed restart? | Not determined, because the experiment starts after the owner mismatch and does not test daemon restart or real module resolution. | **inferred**, limit of the experiment |

## Environment and method

Source: `8c901c9dc85f16791fb441f3e98c810ad5c8cfe5`, package **0.1.679**.
Installed command: **0.1.677**, pinned to this Codex session. Its `--version`
also reported installed Claude Code 0.1.679 and Antigravity 0.1.675; those other
runtimes were not executed. Node **v26.13.0**, Vitest **5.0.3**.

Host check, `cat /proc/loadavg` and `getconf _NPROCESSORS_ONLN`: initially
`4.56 5.36 5.46`, **16 CPUs**; immediately before the first probe
`6.90 6.21 5.77`, 16 CPUs; after the final probe `7.30 6.89 6.09`, 16 CPUs.
The one-minute load stayed below the CPU count. The probe is one worker, two
cases, about 2.3 seconds. No heavy work, boat sandbox or live remote was needed.
The boat.dev note was read; a live or heavy follow-up belongs there.

The session's Squeal skill was read. The command below reported default tests at
edit, zero listed test files, and no coverage for other suites. This explicit
research probe has its own config outside the ordinary test includes, so it was
run directly. The coordinator installed repository dependencies from its local
cache during board verification; this researcher installed none. No full suite,
product build or benchmark ran.

Commands used, from the repository root (`~` abbreviates the home directory):

```sh
gh issue view 339 --repo hearsay-tools/squeal --json title,body,comments,url
git rev-parse HEAD 'squeal--v0.1.675^{commit}' 'squeal--v0.1.676^{commit}'
node --version
cat /proc/loadavg
getconf _NPROCESSORS_ONLN
~/.codex/plugins/data/squeal-hearsay/bin/squeal --version
~/.codex/plugins/data/squeal-hearsay/bin/squeal checks
git diff squeal--v0.1.675 HEAD -- src/core/runner-host/remote/lane.ts src/core/runner-host/remote/share-lease.ts src/core/runner-host/remote/machine-share.ts
git diff squeal--v0.1.676 HEAD --stat -- src/core/runner-host/remote/lane.ts src/core/runner-host/remote/share-lease.ts src/core/runner-host/remote/machine-share.ts
pnpm exec vitest run --config docs/specifications/026-tiered-and-cloud-execution/research/probes/issue-339/vitest.config.ts
```

Final command: **exit 0, 2 cases passed, 2.32 seconds**. These assertions describe
the defect, not correct behavior. The first development run failed because the
fixture omitted `lastNote`; it provided no product evidence. The corrected run
passed; a final rerun changed only output capture. Full relevant stdout and that
history are in [output.txt](probes/issue-339/output.txt).

## Findings

1. **verified by experiment; source 0.1.679.** The real `createDaemonRemote`
   wrapper, machine share, lease heartbeat, remote lane, proxy and tree host were
   connected to the existing fake cloud and runner. After A connected, the probe
   changed only its temporary registry's machine owner to B. While A's first run
   was blocked, renewal logged `its lease was taken`. After that run completed
   and three heartbeat periods passed, two further calls entered the same
   machine's runner while its registry owner was B. No replacement was acquired,
   no host closed, and only one lease-loss notice appeared. In the idle control,
   one host closed and both later runs reached a new machine leased to A.
   The heartbeat is 40 ms in this experiment, production 60 s. This is evidence
   of dispatch after known lease loss, not just a missing guard found by reading.

2. **read in source code; 0.1.679.** `share-lease.ts:161-164` stops renewal and
   clears the held lease before calling `lost`. `machine-share.ts:297-307`
   marks the share not awake, disarms idle checking and invokes `sleepAll`, but
   ignores its result. `sleepChain` returns `{ busy }` at `442-444` before any
   lane closes. The lane therefore remains ready. `lane.ts:598-614` returns its
   cached host without asking the machine share to reach or confirm ownership;
   `remoteTier` uses that host at `1095-1110`. Finishing a run merely decrements
   `remoteRuns` and reports activity (`1116-1118`), so it does not retry the
   refused close. `share.reach()` is in the connection path
   (`daemon-lane.ts:623-627`), which a still-ready lane does not revisit.
   `gitLease()` also does not validate machine ownership
   (`machine-share.ts:833-837`). This explains why adding a check only in
   `share.reach()` would miss the demonstrated path.

3. **read in source code; 0.1.675 and 0.1.676 compared with 0.1.679.**
   The three files in the diff command above are byte-identical between release
   tag 0.1.676 (`d56ef32d469f7095b410fe1aa9ddd31ea5f82941`) and examined HEAD.
   The 0.1.675 tag (`2f95888a87c00f21d2a0da1327e71ba57274cd20`) differs there
   for disk-refusal and removal work, but the loss callback, busy sleep refusal,
   ready-host return and stopped renewal sequence are present unchanged.
   This supports relevance to the reported versions; those complete versions
   were not executed by this probe.

4. **inferred; source 0.1.679 plus issue report.** Two owners syncing the same
   repository tree could explain the reported foreign files and missing modules.
   This experiment did not create divergent branches, emit a FAIL verdict, or
   inspect acceptance into the result store. Per-file proof is not proof of
   exclusive machine ownership. Treat the errors and restart persistence as
   unresolved parts of #339, not as independently reproduced consequences.

## Spec fit and next evidence

D15.3 and D15.4 own claim and re-claim before use; the demonstrated defect defeats
D15.4's recovery after loss. D15.5 and D15.6 own sleep/exit releases. D16.4 and
D16.5 own tree switch cleanup and per-file proof, which must remain correct when
ownership changes. D17.2 explains the registry ownership shown by `remote list`.
D19.5 and D20.8 cover slot renewal and shareable-pool re-claim; this probe used a
legacy lane with no slot, so those paths remain untested. The status log says
Slice 2 shipped in 0.1.673 without live-pool dogfooding; later entries do not
supply evidence for this busy-loss case.

The repair should guarantee that a known-lost lease blocks further dispatch and
sync even while an existing run drains, and should qualify or reject results
whose ownership cannot be trusted. The tradeoff is preserving useful in-flight
work without allowing a busy lane to remain authorized indefinitely. The paired
probe proves that forcing all lanes through ordinary idle sleep is insufficient.
The coordinator owns the design; this research does not choose an API.

Still open: what allowed the initial ownership transfer during handover; whether
the old and new daemon overlapped; why a full restart did not recover; Agent37
with Git refresh; planning/sync loss while busy; stacked-slot loss; proof and
store handling of a run spanning lease loss. Those need regression cases or a
separate bounded reproduction, not a claim that this probe covered them.

Sources: [issue #339](https://github.com/hearsay-tools/squeal/issues/339),
[spec D15-D20](../spec.md), [status](../status.md), the source paths and release
commits above, and [throwaway probe](probes/issue-339/README.md).
