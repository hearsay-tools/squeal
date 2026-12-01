# Issue 343: loss of a remote host without subsequent acquisition

2026-12-01. Recommendation: retain #343 as a bounded recovery investigation; the original incident is not reproduced. A source-level probe confirms one narrower failure candidate: repeated reaches retain a machine whose wake always fails, while a fresh share acquires again. That candidate requires the same machine id to remain claimable; it does not explain the reported absence of a lease by itself.

Examined product: **0.1.699**, commit `c11a07f96e13f033d1a9e76dbb5cc4419ddd2ee2`; probe runtime **Node v26.13.0**. Session Squeal launcher: **0.1.697**. The incident version was **not recorded**; the issue reports 0.1.693 installed when filed. No equivalence between those versions is claimed.

## Questions and verdicts

| Question | Answer and evidence |
| --- | --- |
| Does the original edited-test UNKNOWN incident reproduce? | **Not determined.** No live daemon/provider reproduction was run. The issue lacks the incident version, effective remote settings, JSON status and provider/daemon trace. |
| Does "the host ended" prove the VM ended? | **Read in source code, 0.1.699:** no. `lane.ts:610` emits it when `runnerHostGone(host.adapter)` detects loss of the runner host. A process, SSH channel or VM loss can lead there. |
| Can terminal machine loss fail to reacquire? | **Verified by experiment, source-level only, 0.1.699:** with a retained machine and a lease claim preserving its id, three failed wakes cause zero acquisitions. Clearing the in-memory machine permits one acquisition. Provider and registry behavior are injected assumptions in this probe. |
| Should a lost remote always run locally? | **Read in source code and specification, 0.1.699:** no. D8.3 explicitly leaves files unknown under `whenLost: "not-run"`, the policy printed in the issue. Changing that fallback is a policy decision. |
| Is recovery absent from the implementation? | **Read in source code, 0.1.699:** no. Later planning/runs call the lane's reach function, which reconnects once backoff expires; scheduler recovery and explicit retry paths exist. Whether the reported requests reached those paths is unknown. |

## Evidence

**Read in source code, 0.1.699.** `machine-share.ts:854` handles lane loss by clearing `awake` and the disk verdict, retaining `machine`. `claimFirst` at line 488 reclaims after a loss. `reclaim` at line 360 preserves the machine when the registry claims the same id. `reachOnce` at line 519 calls `provider.acquire` only when `machine === null`; otherwise a non-awake machine calls `wake`. A rejected wake leaves the retained machine in place.

Agent37's `machine.ts:209` wake inspects the existing instance and throws a plain error when it is absent. Its provider's `index.ts:212` reuse path handles an absent instance differently: it returns null, and `acquire` at line 155 creates another. **Inferred, 0.1.699:** repeated reaches of a retained, still-claimable but provider-deleted machine can keep failing in wake, whereas a newly constructed share can reach the provider's replacement path. This fits restart helping in principle, but the issue's "no machine leased" observation does not establish this precondition.

**Verified by experiment, 0.1.699, source-level only.** The throwaway [probe](probes/issue-343/reach.mjs) extracts the actual `reachOnce` source, strips TypeScript types and executes it with in-memory collaborators. It performs no network, registry, daemon or filesystem mutation. Output:

```json
{
  "retained": {
    "id": "gone", "awake": false,
    "wakes": 3, "acquires": 0, "claims": 3,
    "errors": [
      "Agent37 instance gone is gone (deleted, or not in this workspace)",
      "Agent37 instance gone is gone (deleted, or not in this workspace)",
      "Agent37 instance gone is gone (deleted, or not in this workspace)"
    ]
  },
  "fresh": {
    "id": "replacement", "awake": true,
    "wakes": 3, "acquires": 1, "claims": 4
  }
}
```

The probe does **not** execute Agent37, lease selection, scheduler, CLI waits or tests on a real remote. It deliberately injects a terminal wake failure. It proves the branch behavior, not the incident or a provider lifecycle contract.

**Read in source code, 0.1.699.** `lane.ts:601` starts reconnect when a subsequent reach sees `now() >= retryAt`; `lane-planning.ts` uses that reach for planning, and rejects under `not-run` when no host is ready. `outage-recovery.ts` retries matching blocked planning on a request or recovery and stamps still-held requests. `test/runner-host/remote/lane-reconnect.test.ts` already describes channel reconnection and `test/cli/remote-lost-asked.test.ts` describes held-request diagnostics. These tests were read, **not run**. Their existence does not prove that the reported state recovers.

## Commands and limits

Commands executed from the checkout, unless a path says otherwise:

```sh
gh issue view 343 --repo hearsay-tools/squeal
git rev-parse HEAD
cat package.json /proc/loadavg
getconf _NPROCESSORS_ONLN
node --version
~/.codex/plugins/data/squeal-hearsay/bin/squeal checks
node --disable-warning=ExperimentalWarning docs/specifications/026-tiered-and-cloud-execution/research/probes/issue-343/reach.mjs
```

The probe exited **0** with the output above. `squeal checks` reported default `tests`, **0 test files now**, after-edit execution; it excludes typecheck, build and `test/e2e/**`. No affected-test or full-suite result is claimed. Product source was read with `rg` and `sed`, chiefly the paths below.

**Verified by experiment, host observation:** one-minute load was **6.60**, then **5.63**, then **6.73**, against **16 online CPUs**. Load did not prohibit a live attempt. The investigation instead stopped at a cheap source probe within its 15-minute budget: reproducing the original lifecycle safely would require a separately owned provider instance and daemon plus the missing effective configuration and incident telemetry. No existing remote or shared daemon was stopped, no credentials were inspected or forwarded, and no boat sandbox was created. Heavy or isolated live work remains boat.dev-only, per the shared host instructions; a live Agent37 incident cannot be established by terminating an unrelated sandbox.

## Recommendation and open questions

Keep the original symptom unconfirmed and the terminal-machine candidate separate. A follow-up should capture whether the failure is runner-host death, a missing provider instance, lost lease ownership or request starvation; then verify the next edit and named wait reach the expected reconnect/claim path. Preserve the configured `not-run` policy and the existing human holds. Do not prescribe daemon restart as a universal recovery until its necessity is demonstrated.

Relevant sections: **026 D6** (provider seam), **D7.3.4** (wake/rebuild recovery), **D8.3** (remote planning and fallback), **D12** (observability), **D15.3–D15.5** (claim and lease lifecycle), **D20.6/D20.8** (bound pool recovery); **021 D13** (loss and backoff). The missing evidence is the original daemon log around 23:17Z, instance identity/state, registry lease history, effective pool/remote policy, incident version and both selected files' JSON status. Similar diagnostics in #332/#333 and the reported difference from #341 do not establish or exclude a shared cause.

Sources: [issue #343](https://github.com/hearsay-tools/squeal/issues/343); `src/core/runner-host/remote/{lane,lane-planning,machine-share}.ts`; `src/core/runner-host/remote/providers/agent37/{machine,index}.ts`; `src/core/scheduler/outage-recovery.ts`; the two test files named above; [probe limitations](probes/issue-343/README.md).
