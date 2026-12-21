# R6: execution-host policy (032-355, decision 15151)

Read [R6 common rules](beta-5-r6.md), 032 D15/D16, 011 C10, 021 D18,
030 D5 and [the design input](../research/beta-5-r6-host.md). The oracle
is TypeScript `squeal--v0.1.812`. Preserve the three CPU source cases,
including fair shares but no CPU gate with no tree source. This wave
provides the calculation and file operations separately, not production
enablement. Keep the scheduler dependency-free. The daemon will convert
file records to policy inputs. Both layers must preserve id, want, grant,
since, slow, least, project cap, optional cores and optional background.
Do not use the wall clock for clone expiry or monotonic time for marks.

Test first, show red and green, focused checks, fmt and Clippy on disposable
Boat after reading the notes. Isolate HOME, XDG and slot directories. No
live state, push, full suite, settings, TS or dependency edits. Request
wider ownership first. Send interface and constraints early. Commit locally.
Parent owns exact CI, independent review, paired `@scheduler` and `@hooks`
and live remote verification on the integrated candidate.

## 032-359. Host policy

Use /worker. Own `squeal-scheduler/src/capacity/host/`, its declaration
only in `capacity/mod.rs`, and `tests/capacity_host.rs` and its directory.
Start at `src/core/capacity/{pool,share,cores,background}.ts`. Port the
pure admission calculation over injected marks, demand, clocks and CPU
observations. Return the grant to seek, reserved slots for seniors, floor,
refusal, and bookkeeping needed after actual take or partial refusal.
Cover quiet demand, ties, projects, minima, grant shrink, slow priority,
checkpoint vs backlog, no tree vs no host, missing fields, floor rotation
and no starvation. Cross-check deterministic vectors against the tagged
TS functions, including multi-look sequences. Avoid a second estimator
rewrite here. No agent, file access in product, caller or daemon edits.

## 032-360. Permit files and demand marks

Use /worker. Own `squeal-presence/src/host/pool/`, its declaration in
`host/mod.rs`, dedicated pool tests, and only the extraction of `take`
from `squeal-cli/src/hold/permit/mod.rs` if identical. Start there and at
TS `slow/slot.ts`, `capacity/marks.ts`. Keep the actual SQLite connection
as ownership. Provide safe nonwaiting acquisition, exact holder records,
private directory checks, atomic mark publication, fresh peer reads and
cleanup. Preserve exec and runner-host demand, missing values, tmp files,
clock boundaries, busy vs failure and slot order. No scheduler policy.
Test real TS and Rust holders in both directions, kill/release, in-process
readers while a child verifies the lock, conflicting ownership, malformed
and unsafe paths. Use isolated temporary state only. No raw fd opens of
live permits. Report any change needed to CLI behavior first.

## Early challenge: host pool

Use /reviewer, non-verdict only. Own `reviews/beta-5-r6-host-early.md`.
Challenge 359/360 and the future bridge in the design input. Include
mixed processes, multi-root identity, failed or delayed grants, 250 ms
interest vs 2 s look, urgent bypass, queue head versus staged grants,
project caps, shutdown/ack, remote return, stale marks, CPU accounting
and SQLite reader safety. Send smallest actionable cases early. Source
only, no experiments or edits elsewhere. Final review stays independent.
