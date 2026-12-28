# Issue 395: full pools and held browser slots

2026-12-28. [Issue #395](https://github.com/hearsay-tools/squeal/issues/395).

Recommendation: propose a status-observability decision under spec 026, preserving explicit fallback policy and honest uncertainty about queue order and completion time.

## Reproduction verdict

**Partially reproduced:** the actual browser-slot formatter omits holder identity, queue position and retry/ETA information for synthetic held-slot inputs. **The two live contention incidents were not reproduced, because** this bounded documentation investigation did not have their original state or configuration and did not exhaust a shared pool or take another worktree's browser slot. No evidence establishes that either original wait lasted indefinitely or violated its configured policy. The remote failure string and routing rules were read in source, not exercised against a live provider.

Installed launcher: **Squeal 0.1.812**. Checkout examined: `a622d89ff9449049c3c127c6d9726a6da80e7863` (TypeScript sources); no claim about the Rust beta. The original issue gives 0.1.812 as the current host version, but Run 1's actual version and revision were not recorded.

Host, 2026-12-28: `uptime` at 09:43Z showed one-minute load **11.09**, with **16 CPUs** from `getconf _NPROCESSORS_ONLN`; before the formatter probe load was 10.43, and immediately after it was 9.89. The user’s load cutoff did not require skipping. This was a subsecond, read-only module probe, with no browser, remote provisioning, or test suite.

## Questions and evidence

| Question | Finding |
| --- | --- |
| Does the held browser-slot wording identify the holder or queue? | **verified by experiment**, checkout above: `slotWaitText` outputs only the slot and one of four causes; output below. This tests the formatter, not complete `squeal status`. |
| Does a full pool have local fallback already? | **read in source code**, checkout above: `pool-router.ts` chooses local fallback when `stack.whenFull === "local"`; a full pool with `whenFull: "wait"` stays not run and starts the lease retry timer. `whenLost` does not override full-pool policy. An unconditional claim that fallback is missing would be wrong. |
| Is retry cadence defined? | **read in source code**, checkout above: `lease-wait.ts` defines `LEASE_RETRY_MS = 5_000` and `UNAVAILABLE_RETRY_MS = 60_000`. `pool-router.ts` starts the timer when a full pool is configured to wait. This does not establish that the cadence is exposed in status. |
| Where does the reported message come from? | **read in source code**, checkout above: `machine-share.ts:claimSlot` throws `PoolFull` with `pool ${request.pool ?? ""} is full: no lease is free now` when its slot cannot be claimed. The string itself contains none of the requested details. |
| Is holder visibility universally absent? | **read in source code**, checkout above: no. `status/slot-holders.ts:slowSlotOf` reports holders for the default slow tier; `cli/status-at-estimate-holder.ts:slotHolder` can identify a named group's single live holder for status-at estimates, subject to recorded-file and identity checks. Extending ordinary named-group status is distinct from building holder records from scratch. `cli/remote-list.ts` already exposes pool lease counts and slot worktree/scope/index/heartbeat facts through the pools listing surface (026 D23.2); the issue requests those actionable facts in ordinary `status`, not the first registry-holder inspection command. |
| Is a trustworthy queue position/ETA established? | **not determined, because** no live queue snapshot or completion history from either incident was supplied. **inferred:** a policy decision must distinguish a real ordered queue from competing registry retries; report unknown rather than inventing an ordinal or promised completion time. |

## Exact commands and output

From the repository root:

```sh
uptime
getconf _NPROCESSORS_ONLN
~/.codex/plugins/data/squeal-hearsay/bin/squeal --version
git rev-parse HEAD
rg -n 'no lease is free now' src
rg -n 'LEASE_RETRY_MS|UNAVAILABLE_RETRY_MS' src/core/runner-host/remote
sed -n '270,330p' src/core/runner-host/remote/pool-router.ts
cat src/core/status/slot-holders.ts
cat src/cli/status-at-estimate-holder.ts
rg -n 'worktree|slot|leased' src/cli/remote-list.ts
head -65 src/core/state/slow-text.ts
node docs/specifications/026-tiered-and-cloud-execution/research/probes/issue-395/status-words.mjs
```

The first probe invocation used one extra `../` in its import and exited 1 (`ERR_MODULE_NOT_FOUND`) before calling any product function. Correcting that relative path produced exit 0:

```text
the browser group's slot (in use)
the browser group's slot (taken at its last try)
the browser group's slot (its turn went to another worktree that waits for it)
the browser group's slot (taken at its last try, free now)
```

No product tests were run. The probe is not a full contention reproduction and its success is not a test-suite verdict.

## Ownership, overlaps and human decision

Spec **026 D20.8, D21 and D23** owns full-pool fallback, retry and status semantics; D12 covers general remote status. Spec **029 D9** delegates pooling to these rules. Core **011 C10** and check-group **019 D3** are related status/group-slot seams.

The coordinator's duplicate scan found related rows `026-75` (structured not-run reason), `026-77` (full-pool wording), `026-89` (fallback precedence), and `gh-358` (bounded proof lease waits); none alone covers this combined request. Issue #314 is a leaked slot after refusal, distinct from a legitimately busy holder; #378 is remote worker capacity configuration. These overlaps do not authorize widening an approved row or lifting any hold.

The human must decide whether to approve visibility alone (holder, configured retry cadence, policy and any known wait facts) or also a new unit-test-specific, CPU/load-bounded local fallback policy. The latter must specify eligibility and precedence against `whenFull`, remote-key provenance and the project's existing execution policy. Queue position and ETA need explicit unknown cases when no ordered queue or reliable estimate exists.

Sources: the repository paths above; `docs/specifications/026-tiered-and-cloud-execution/spec.md` D12, D20–D23; `docs/specifications/029-proxmox-remote-provider/spec.md` D9; the linked issue. Source claims are at the recorded checkout, not a reconstruction of the unrecorded original runs.
