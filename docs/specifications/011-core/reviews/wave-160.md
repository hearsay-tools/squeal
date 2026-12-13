# Wave 160 final independent review: 011-304

## Verification

Reviewed range: `37da446787224797eb44c3afc434b07905644cc0..97829ceaff3908406df95f714ca4d5e56d3a3375`, candidate `cand/011-304`, version 0.1.811. Fresh final reviewer; no implementation or early-challenge involvement.

```text
export GIT_NO_REPLACE_OBJECTS=1
git rev-parse HEAD
97829ceaff3908406df95f714ca4d5e56d3a3375
git status --short
(empty)
git rev-parse HEAD^{tree}
ee076cee37ee5cbab70b28db937977ae6bedd556
pnpm install --frozen-lockfile
Lockfile is up to date; 325 packages; exit 0
```

Heavy verification ran only on reviewer-owned boat.dev sandbox `bx_s3cdx53y`, with no account secrets. The sandbox received `git archive` of the exact candidate. Its reconstructed tree was `ee076cee37ee5cbab70b28db937977ae6bedd556`, identical to the candidate. Writing the original commit object then gave the exact candidate HEAD above. No product source was changed. The temporary claim probe was removed afterwards; final `git diff --exit-code` exited 0 and `git status --short` was empty.

Provenance limit: lint, typecheck, build and the 16-case runs preceded reconstruction of the original commit object. They ran on the identical tree under a scratch commit, so they are supplemental archive observations, **unverified as exact-commit gates** under the reviewer evidence rule. The three-case probe ran after restoring exact candidate HEAD, with only its temporary test added. The coordinator's exact-candidate gates and this worktree's Squeal evidence remain separate below.

```text
Node 26.13.0; pnpm 12.15.0
pnpm install --frozen-lockfile
Lockfile passes supply-chain policies; exit 0
pnpm run lint
Checked 5425 files. No fixes applied. Found 3 warnings. Found 2 infos. Exit 0.
pnpm run typecheck
tsrs --fast --noEmit; exit 0
pnpm run build
tsrs build and all five plugin builds; exit 0
git status --short
(empty: no tracked build drift)

pnpm exec vitest run test/cli/start-handoff.test.ts test/daemon/start-endpoint.test.ts test/daemon/start-register.test.ts --maxWorkers 1
Node 26.13.0: Test Files 3 passed (3); Tests 16 passed (16)
Node 22.19.0: Test Files 3 passed (3); Tests 16 passed (16)

pnpm exec vitest run test/cli/wave160-review-probe.test.ts --maxWorkers 1
Node 26.13.0: Test Files 1 passed (1); Tests 3 passed (3)
Node 22.19.0: Test Files 1 passed (1); Tests 3 passed (3)
```

The lint warnings and infos concern unchanged `test/ci/endpoints.test.ts`, `test/code/gate/parts.test.ts`, `test/cli/startup-env.test.ts` and `test/e2e/spec-026-slice1-fixture.ts`.

The temporary probe used `startCommand`, real fixture stores, `claimHandoff`, a real daemon lock, socket stand-ins and a spy on `ensureDaemon`. Each case asserted exit 0, exactly one stop to the predecessor, exactly one spawn, the expected `awaitLockMs`, and the successor's registered token. The spawn callback registered the successor and cleared the claim in one transaction.

| Probe | Initial record | Claim | Lock | Observed spawn |
| --- | --- | --- | --- | --- |
| Free-lock fallback | Cleared | Live | Free | No `awaitLockMs` |
| Expired cleared claim | Cleared | Expired by 1 s | Held | `awaitLockMs: 120000` |
| Expired retained claim | Predecessor | Expired by 1 s | Held | `awaitLockMs: 120000` |

Squeal was initially starting with no listed tests. After dependencies were installed and two waits allowed it to catch up, its own results were read with the session's plugin-data launcher:

```text
squeal checks
Default tests after each edit; typecheck/build and excluded e2e are separate.
squeal status --wait 60000 src/cli/start.ts test/cli/start-handoff.test.ts
Selected: 459 test files
Current (458): 457 pass; 1 fail
Unknown (1): test/unit-isolation.test.ts, never run at its inputs, nothing queued it
Worktree: known failures 1; not current: 2 of 2882 test files (2 unknown)
squeal why '<Antigravity warm latency check>'
Current FAIL at clean candidate 97829ce, revision 0:
pre-tool-use (write_file, denying): expected 80 to be less than 80
test/harness/antigravity/latency.test.ts:258:33
```

No latency retry or limit change was requested. This is separate from the coordinator's reported Stop 82 ms failure after its one allowed retry. Both changed Antigravity hook bundles were independently compared with the base: only the version literal changed. The handoff repair is in the CLI bundle, outside those measured hook paths. The brief identifies the existing timing work as 010-43. These results remain failures; this report does not call all affected checks green. The lookup-only unknown remains unverified.

Supplemental evidence supplied by the coordinator, not independently repeated here: mandatory 19/19, 519 current affected with the stated timing failure; worker boat runs on both Nodes with 10 failing and 2 passing new cases on the baseline, then 30/30 on each Node, plus repeats of the unchanged tier test. Independently, `git diff --quiet <base> <candidate> -- test/daemon/handover-tier.test.ts` exited 0. No full suite was requested or run by this reviewer.

Exact-candidate GitHub observation: [CI 49104696274](https://github.com/hearsay-tools/squeal/actions/runs/49104696274) was **in progress**, including all six Node 22 shards and the Node 24/26 gate jobs. Rust 49104696205, Rust parity 49104696270 and Private material 49104696298 completed successfully. Full-suite CI is not yet a pass.

Required paired performance evidence is **pending**, owned by coordinator `ef199983`: boat job `bench011`, `@quick`, base release 0.1.810 at `c7ea17bd2fed6cadd240f536038e1e1f651e34fb` versus candidate `97829ceaff3908406df95f714ca4d5e56d3a3375`. No timing or correctness result from that job was available to this review.

## Verdict

**PASS `97829ceaff3908406df95f714ca4d5e56d3a3375`. Zero blockers, zero should-fix findings, zero nits.** No proven correctness break of 011 C9 or the Wave 160 done-when was found. This is the independent product review gate, not a release authorization or a claim that CI passed.

## Blockers, should-fix and nits

None. The known timing failure, incomplete affected result and pending CI/benchmark evidence are recorded above, not hidden behind the verdict.

## What fits

- **Handoff identity, source and experiment.** `start.ts:156` reads the registration before its decision ping. A starting successor over a cleared record or retained predecessor record is not a stop target. The claim proves a handoff, not that the listener is its predecessor. The new shared cases assert no successor stop, no second lock waiter, cleared claim, the successor's registered token and serving PID, and exit 0. They exercise registration during the decision and during the wait, rather than delaying `start` until registration.
- **Stopping and replacement, source and experiment.** A genuinely stopping ping remains a target even with its record cleared. A matching non-starting predecessor with store shutdown evidence is also stopped. `pingAt` snapshots the endpoint before connect; `requestDaemon` verifies it on connect. The later stop at `start.ts:275` uses that same endpoint. A socket renamed over the path after the ping receives no wrong stop. The pre-existing short-handoff path still pins its own endpoint, sends step-down, then stops only there. Both endpoint tests passed on both Nodes.
- **Registration races and repeated timestamps, source and experiment.** The claim transaction at `start.ts:358` compares `handoffFrom` values, including the registration token, rather than just `startedAt`. A successor registration atomically clears the claim and predecessor exit mark (`presence/events.ts:69`); it cannot be claimed as the predecessor. `follows` rejects stopping or insufficient-version pings. At equal start times it requires a matching registration and distinguishes a retained predecessor by full incarnation. Shared cases exercise equal times with different versions, equal times and versions with different tokens, and a starting successor that initially shares both time and version. A ping alone does not satisfy those equal-time cases.
- **Fallback, expiry and bounds, source and experiment.** The live-claim free-lock fallback still calls `ensureDaemon` without a lock wait. An expired claim permits a fresh waiter; the three independent probes above covered cleared and retained records. Busy-write refusal still returns without a spawn. The 120 s successor lock wait and the CLI's existing socket/lock bounds are unchanged. `served` still waits for registration before the bound, and still permits an answering daemon at the bound while the printed status retains uncertainty. Both existing registration-wait tests passed on both Nodes.
- **Regression contracts and scope, source.** 032 D13 is met by the TypeScript replay of `test/contracts/start-handoff/cases.json` and planned Rust parity row 032-57. The 12 shared cases preserve stop targets, waiter count, claim state, serving identity and exit behavior. Under 032 D15 these are lifecycle and side-effect requirements, not incidental prose. No wire field, store schema, timeout, public flag or new lifecycle owner was added. The coordinator's version/bundle preparation is reproduced by a clean build; the worker's ownership remains confined to the CLI repair and regression files. The original tier test is unchanged.

## Inputs for integration and the next wave

The coordinator must obtain passing full-suite CI for the exact release commit, and follow the current landing turn and release rules. If the candidate's product tree changes, renew the independent review for that SHA. The paired benchmark owner must collect and record the actual results; a discovered correctness failure blocks landing/release and must be reported immediately. Timing alone does not gate release under process step 6c.

032-57 must replay the shared lifecycle cases without masking exit, ordering, identity or side-effect differences. Preserve the order: read predecessor registration, pin the listener, decide whether it proves a predecessor, send stop only to that endpoint, compare registration and claim in one write transaction, then wait for the serving successor within the existing bounds. Preserve the explicit short-handoff path and the free-lock fallback without a second lock waiter.
