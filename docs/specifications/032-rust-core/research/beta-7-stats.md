# 032-472: five peers observing one clone

**Keep the Rust stress result failed and publication on hold.** The first
proven failure is a required clone observation, not a failed test or a
lost wt4 engine. A documented refusal reproduces the error. The failed
run did not retain enough evidence to identify its particular reply.

| Question | Finding at `4cee5957666c2bfbbbd032e31bc1d684412871ca` (beta.7) |
| --- | --- |
| What failed? | **Verified by experiment** (435 artifacts): wt4's settle loop could not establish live Stats after a CLI return, before any session. |
| Can healthy registrations produce this? | **Verified by experiment** (focused controls below): yes. Five simultaneous observations can get `Busy`. The staged client rejects that valid refusal at line 116. |
| Was this exact call refused? | **Not determined**: no request timing, greeting, frame, transport outcome or failing call's CLI result survived. **Inferred**: contention is the strongest reproduced explanation, not a recovered wire verdict. |
| Who owns the mismatch? | **Read in source code**: the listener promises four slots, not five. **Inferred**: the benchmark bridge owns how it observes overload. No daemon change or waiver follows from this evidence. |

## What the failed run proves

**Verified by experiment, 435.** [Preserved run](https://github.com/hearsay-tools/squeal/tree/356d1d0b4068785e20f692072b7fbe90b880592a/bench/results/2026-12-21-ts-4cee5957666c-vs-rust-4cee5957666c-default-AMD-EPYC):
`INCOMPLETE.md`, `meta.json`, `scorecard.md`, the first Rust stress leg's
log, `cell.json` and `samples.json`. Six starts exited 0. Only wt0 was
ready (500 current). Each peer had already saved an exit-0 status with
zero files. At `preStop` all six registrations were active, with no owner
or cleanup failures. The same daemon PID and start ticks appeared in all
996 nonempty samples. Six serial stops returned 0 and three integrity
checks passed. This is evidence against replacement, not continuous
observation of every connection. No peer baseline or session verdict.

**Read in source code and inferred, 4cee595766.** `bench/paired-start.mjs:60-83,123-158`
launches five independent settles after the last start. Index 4 is wt4,
not the fourth socket or proof of dispatch order. `bench/bridge.mjs:30-79`
awaits `status --json`, then clone Stats, then parses stdout. wt4 therefore
had an earlier successful Stats check, but its failed poll need not have
exited 0. The error at
`clone-socket.mjs:116` precedes the bridge's owner and registration checks.
`preStop` is a new pinned observation. `Promise.all` rejection does not
cancel the other settle loops, so they can overlap cleanup.

The last start returned at +100706.96 ms. The last **store** poll began at
+104277.03, not a socket timestamp. The final sample at +106246.50 less
1866.77 ms of serial stops bounds failure before +104379.74
(`bench/paired-cell.mjs:32-61,155-163`, `bench/lib.mjs:7-26`). At most
3672.78 ms for **all** peer work, including wt4's prior success and 1 s
sleep. This excludes ordinary 5 s client and 300 s settle expiry. It does
not exclude a clock jump, shorter server limits, EOF or rejection.

## Where a refusal can occur

**Read in source code, 4cee595766.** Paths below are under `rust/crates/`.

- `squeal-daemon/src/socket/{NOTES.md:99-105,desk.rs:109-223}`: 2 s to
  receive, at most 500 ms to write a worker reply. Four unfinished jobs
  shared by Stats and file status, no queue. A fifth can receive
  `[1,server,false,0]` (`Busy`, `socket/message/response.rs:10-27`) before
  request decoding, or lose the connection. A slot is reclaimed on a
  later dispatch when the thread has finished, not when the client reads
  the reply. A post-write job can still count.
- `squeal-daemon/src/service/{mod.rs:109-126,154-156,236,registry.rs:132-137,226-246}`:
  Stats snapshots the registry, trace, last observations, writers and
  capacity. Missing last observation can be null. Pending inventory is
  not a refusal. Non-ready or stopping service can yield `Unavailable`;
  frame size or shape can yield `TooLarge`. Deadline, decode, thread or
  I/O failure can close without a reply. None is established here.
- `squeal-cli/src/{status.rs:51-71,status_wait/mod.rs:50-59,status_wait/live.rs:46-68}`:
  even pathless CLI status tries Stats for registration during a 750 ms
  optional heartbeat probe before Checkpoint. Store availability can
  still give exit 0. One bridge read can overlap four peers' internal
  reads. Serializing only bridge reads cannot guarantee admission.

**Read in source code, drift.** `bench/boat-run.sh:137` stages
`rust/shims/client/socket.mjs`. No diff in the relevant harness or shim
from `569a301256` to the failed commit. `git diff 4cee595766 23e138a1d6 --
bench rust/shims/client rust/crates/squeal-daemon/src rust/crates/squeal-cli/src/{status.rs,status_wait}`
was empty. No candidate 5 verdict implied.

## Focused controls, not another benchmark

**Verified by experiment, 4cee595766.** One disposable four-vCPU Linux x64
Boat, isolated HOME/XDG/temp per Node. `bench/archive-rust.sh` source and
runner-host bundle digests matched `meta.json`. Rust 1.100.1,
`cargo build --release --locked -j 2 -p squeal-cli --bin squeal` returned
`0.2.0-beta.7` on `--version`. Rebuilt binary digest `2f752d90c315…`, not
the recorded `ba9dc89f8427…`. Unchanged bridge and staged shim. No added
CPU load, checkpoint, edits or benchmark sessions.

One `node:test` file, one Git root and five linked peers. Start serially,
pin the owner, check all six registrations. For ten groups issue five real
concurrent peer `driver.status` calls. Repeat with the `invoke` fixture
holding completed CLI returns until all five are in, releasing together.
All CLI exits 0 with parseable JSON. Separately use the same shim's
`exchange` with pinned endpoint and server, tag 7, null, normal 5 s
budgets, 20 groups per width with 10 ms gaps. Count every response.

| Observation | Node 26.13.0 | Node 22.19.0 |
| --- | ---: | ---: |
| Normal completion, bridge successes | 50/50 | 50/50 |
| Aligned completions, line 116 errors | 9/50 (1 wt4) | 8/50 (3 wt4) |
| Four concurrent exchanges, valid Stats | 80/80 | 80/80 |
| Five concurrent exchanges, exact `Busy` | 18/100 | 19/100 |
| Five serial exchanges per group, valid Stats | 100/100 | 100/100 |

Every refusal arrived within 2 ms. All other exchange replies were valid
with the same owner and six active pins. Final Stats showed six ready;
six stops succeeded per Node. No fixture socket remained. Boat deletion
confirmed. The aligned and classified calls were separate experiments.

**Verified by experiment, same shim and Nodes.** With the stock
`rust/shims/client/fixture.mjs` private socket, a valid reply succeeded.
Exact Busy, Unavailable, EOF, invalid JSON, wrong reply server and missing
writers each produced line 116 within 1 ms rounded. A mismatched greeting
pin did too, with zero requests sent. Silence took 5000/5001 ms. The
single error text cannot distinguish these (`socket.mjs:57-117,143-205`).

## Smallest check and decision

**Inferred, both commits.** First pin the distinction in the existing
socket fixture and `test/bench/bridge.test.ts`: after a successful pinned
read, release five CLI completions together. Give one observer an exact
Busy, then fresh valid Stats. The current client fails on the first frame. Count CLI invocations and observations,
assert the original expiry and verify every registration, including a
changed sibling as a negative case. Do not rely on thread timing.

If authorized, prefer one additional **read-only settle observation** only
for a canonical `[1,alreadyPinnedServer,false,0]` from a matching ready
connection. Record the refusal separately. Keep the same endpoint, clone,
version, server and registration pins, original wall and monotonic deadlines
and remaining settle limit. Never restart `stats()`'s five seconds. Only
fresh validated evidence counts. A second Busy, expired budget, bootstrap,
other refusal, missing or malformed response, pin mismatch or owner error
must not trigger another attempt. Test these and cleanup after rejection.
No replay of CLI, hooks, votes or workload. Keep direct snapshots strict.

A single Stats read after a group barrier reduces traffic but ties fast
peers to the slowest, changes polling cadence and loses intervening checks.
A Busy-only extra read retains independent polls but costs a connection
and can still fail. Neither recovers the missing frame. Keep the red
scorecard. [Decision 45436](../tasks/beta-7.md#decision-on-the-typescript-stress-baseline)
covers only TypeScript. A new measured gate needs separate authorization.
