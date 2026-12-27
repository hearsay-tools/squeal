PASS 6b18f530ca21f0fae44a4cc655e87129750ddb4e

Independent review against `e2e6ad7fd7f159e3e36ee72f1fc78f884d2bdd9e`: four commits, with `ad52d09981` the sole product change. No proven blocker, should-fix or nit. Product code and callers were examined before the author's invariant notes.

## Verification

- `pnpm install --frozen-lockfile`, `pnpm run build`, `pnpm run lint`, `pnpm run typecheck`, `cargo fmt --check`, and `cargo build --locked --release -j3 -p squeal-cli`: exit 0. All 5,202 tracked product/input files checked against the candidate matched, including all 367 plugin files after building; the baseline's 5,201 files also matched its commit.
- Local Squeal selected no tests for the Rust mailbox/pump paths. Exact-head CI and the required release-build probes supply the Rust evidence; no local full suite was repeated.
- [Parity 52034856886](https://github.com/hearsay-tools/squeal/actions/runs/52034856886): all 14 jobs passed, including floor-first and development-first pairings.
- [Rust 52040524657](https://github.com/hearsay-tools/squeal/actions/runs/52040524657): Linux x64 and ARM passed. macOS has the already-known `TELL` dead-code error at `rust/crates/squeal-engine/tests/assembly/memory.rs:5`, outside this delta. The ARM log explicitly includes the passing daemon-outlives-recorders test. Nothing remains pending in these runs.

## Required A: force the final-check/sleep gap

A test-only barrier was inserted after **both** final checks in `Sleeper::sleep` returned false, immediately before its actual poll. A separate producer published a payload, rang, and released the barrier; the real `Mailbox::next(20s)` had to return and expose the payload. This forces the gap rather than hoping scheduling reaches it. No shipping code was patched.

[Independent targeted release probe 52041654844](https://github.com/hearsay-tools/squeal/actions/runs/52041654844), probe commit `0ca8c50ae159e84088ac7d00bc21ff872e4d09ad` over the candidate: **1,000/1,000 x64** in 47.322 ms and **1,000/1,000 ARM** in 32.332 ms. Only this test ran. The earlier invocation lacking `dev-harness` was a probe setup error, excluded from the result.

## Required B: six owners sharing a clone and writers

Each release used six actual Git worktrees: Vitest, node:test, Jest, pytest, Docker node:test and Docker pytest. Four CPU burners occupied all processors. Each completed **216 alternating break/repair edits, 20 seeded random test-process kills, and 20 daemon SIGKILLs at entry to the second WAL pwrite after the first write**. Restart registered all six owners again. Changed-input readiness was observed through passive service statistics before asking status or a hook; current results were judged by independent plain runners, inside Docker where applicable.

All 216 changed-input notifications were delivered on each release. Each had 254 matching completed current/plain comparisons, plus three deliberate interrupted passing executions reported explicitly as SIGKILL failures. Both releases also produced eight honest UNKNOWN reports after killed runs; all eleven recovery comparisons per release matched the plain runner. These fault outcomes are pre-existing, not a new result-honesty regression. Three delivery rounds per release needed repeated bounded hooks after empty replies; the maximum was eight calls on the base and four on the candidate. Exploratory probe attempts are excluded from these measurements.

Worst changed-input delivery, seconds, including the independent judge and delivery calls:

| Runner | Base | Candidate |
| --- | ---: | ---: |
| Vitest | 16.601 | 14.006 |
| node:test | 10.839 | 8.168 |
| Jest | 22.778 | 24.522 |
| pytest | 34.937 | 24.320 |
| Docker node:test | 18.683 | 10.173 |
| Docker pytest | 19.452 | 13.589 |
| Mid-write crash recovery | 18.567 | 11.978 |
| Edit after five idle minutes | 3.953 | 4.078 |
| Stop | 0.216 | 0.223 |

Every candidate maximum is below twice its corresponding base maximum. All 40 tested crash recoveries delivered news, all twelve post-rest edits completed correctly, and every stop exited 0.

## Wake-ups, CPU and rest

Kernel `sched_wakeup` histograms counted only owner threads, with **zero dropped events**. Counters were sampled every two seconds; the spans shown lie inside the respective phases. CPU counters cover the full phases. Daemon CPU includes reaped-child CPU, not still-running runner-host CPU. Voluntary context-switch counts were retained separately and were not substituted for kernel wake-ups.

| Metric | Base | Candidate |
| --- | ---: | ---: |
| Active owner kernel wake-ups / sampled seconds | 271,107 / 490.434 | 232,694 / 421.015 |
| Active owner CPU seconds | 76.412 | 59.418 |
| Active daemon CPU seconds | 266.14 | 208.36 |
| Five idle minutes: owner kernel wake-ups / sampled seconds | 3,062 / 299.526 | 2,988 / 299.526 |
| Five idle minutes: owner CPU seconds | 1.939 | 1.856 |
| Five idle minutes: daemon CPU seconds | 7.63 | 8.35 |
| Idle 121–300 s: owner kernel wake-ups / sampled seconds | 1,827 / 176.814 | 1,756 / 176.814 |
| Idle 121–300 s: owner CPU seconds | 0.883 | 0.789 |
| Idle 121–300 s: daemon CPU seconds | 2.55 | 2.40 |

At passive samples 121, 180 and 300 seconds, both releases had all six owners quiet, zero runner hosts and no pending/running work. Writer depth, owner failures and cleanup failures were zero at every idle sample. Each owner then woke on an edit. No sticky-ring loop, shared-writer ping-pong, hang or new crash was observed. Raw active counts cover different elapsed times and are not a claim of a lower wake-up rate.

## Invariant conclusions from code and experiments

- **Publish before ring:** native `Answer::send`, wire `Pending::reply`, producer confirmation and writer completion publish their answer/state before ringing. The writer also rings after a caught failure. Channel synchronization and the bell's sequentially consistent flag/fence ordering preserve visibility on ARM.
- **Mark asleep before checking:** the sleeper marks itself asleep, fences, checks the rung bit and mailbox, then polls. A producer either leaves a visible rung bit or writes to the already-marked sleeper's descriptor. Required A forces the last-check/poll boundary. Draining the descriptor and consuming the bit precede the next owner step, which observes the publication.
- **Other wake sources retain their bounds:** requests, waiting hooks and stop knock the mailbox; edits wake the native watch at rest. JS termination rings after terminal state is published; native termination has an end descriptor. Busy paths retain the at-most-25 ms timer, narrowed to 5 ms for pending durable writes/refreshes. Cuts and engine deadlines therefore retain their fallback. Remote lanes and run events do not ring; routed/open work prevents long rest. Rest remains bounded by the minimum of one second, engine/retry deadlines and the 120-second host close.
- **No retained-ring cycle:** the rung bit is consumed and queued bytes drained; shared-writer callbacks hold weak owner references. The measured active and idle CPU/wake counts, six-owner rest and bounded stops support the absence of a busy loop.

Remote-machine lanes and deliberate thread panics were inspected in source and covered by available exact-head tests; the independent live fault workload exercised local/native and Docker execution. A and B are both complete. Frozen keys, schemas and wire messages are unchanged. The evidence archive accompanying this review contains the probes, raw observations, analysis and CI logs.
