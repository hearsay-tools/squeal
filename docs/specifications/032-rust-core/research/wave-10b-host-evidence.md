# 032-313: Stop envelope, Pi receipts and OpenCode wakes

Measured 2026-12-16 on a disposable Linux x64 boat.dev VM (4 vCPU, AMD EPYC),
Rust 1.100.1, frozen pnpm dependencies. `26/22` means Node 26.13.0 producer,
22.19.0 peer; `22/26` reverses them. The real hosts used the peer to run the
driver. OpenCode itself runs its bundled runtime. No account or external model.

**Result:** Codex now emits the same 8,000-unit policy decision and spends
one hold at width 155,000. Claude has no cut and still cannot transport an
oversized uncut reply. The writer and the host agree on the tested race cuts,
not on eventual model delivery. **Four of six** final zero-wait release samples
missed the Stop budget. The budget has not changed.

## Native Stop

### Real policy, active and inactive

TS 0.1.812: temporary targeted Vitest cases using `test/harness/helpers.ts`
`squealRepo`, the actual Claude, Codex and Antigravity `run*Hook` functions,
command `squeal`, `waitMs:0`, `maxHolds:1`. Register by a silent PASS Stop,
apply PASS again, insert `test/0.test.ts` at revision 2, key `k2`, pending
null, group `w` repeated N times, `at:stop`. Observe the next Stop, abandon
its handoff, repeat. Rust: `history::limits` uses the real native process,
clone socket, node:test and `y.test.mjs` at revision 1. Group names only
allow ASCII word characters and hyphens. Vary paths or payloads for Unicode.

Each cell gives **reason UTF-16 units / compact stdout bytes / holds**.
Both `stop_hook_active` values (Antigravity `continuationActive`) gave these
same results, both Node orders. Rust checks the whole byte string, not just
length. The two fixture paths and changed-file labels account for five units
of Claude text. X = Codex, A = Antigravity Fast, whose waiting entry owns
required checks. Empty stdout here means exit 0 with no diagnostic.

| N | Claude TS | Claude Rust | X both | A both |
| ---: | ---: | ---: | ---: | ---: |
| 8000 | 56661 / 56700 / 1 | 56656 / 56695 / 1 | 8000 / 8034 / 1 | 0 / 0 / 0 |
| 8001 | 56668 / 56707 / 1 | 56663 / 56702 / 1 | 8000 / 8034 / 1 | 0 / 0 / 0 |
| 9550 | 67511 / 67550 / 1 | 67506 / 67545 / 1 | 8000 / 8034 / 1 | 0 / 0 / 0 |
| 9551 | 67518 / 67557 / 1 | 67513 / 67552 / 1 | 8000 / 8034 / 1 | 0 / 0 / 0 |
| 10000 | 70661 / 70700 / 1 | 70656 / 70695 / 1 | 8000 / 8034 / 1 | 0 / 0 / 0 |
| 10001 | 70668 / 70707 / 1 | 70663 / 70702 / 1 | 8000 / 8034 / 1 | 0 / 0 / 0 |
| 155000 | 1085661 / 1085700 / 1 | 0 / 0 / 0 | 8000 / 8034 / 1 | 0 / 0 / 0 |

No pending TS receipt; abandon did not undo a hold. Repeats had zero bytes
and unchanged counts. Rust repeats the ordinary Stop. Active Codex can stay
idle even after spending one. A refused Claude Stop may leave the consumer
in turn, but never spends the refused hold. These are adapters, not installed
Claude, Codex or Antigravity UIs.

### Exact policy reply edge

Additional temporary probes used `test/0<P>.test.ts` (TS, both Nodes) and
`yxxxxx<P>.test.mjs` (Rust, `history::limits` release 26/22, replacing the
second file in setup, assertion and expected reason). `P` is literal below.
Encode the uncut reason as compact `{hook:[1,"answer",generation,null,["block",reason]]}`
with a 33-character generation. TS has no such transport; the byte column
is its measured Rust-equivalent envelope. Each cell covers both active flags.

| N | P | Uncut bytes | Claude TS | Claude Rust |
| ---: | --- | ---: | ---: | ---: |
| 149690 | `"x` | 1048576 | 1048493 / 1048533 / 1 | 1048493 / 1048533 / 1 |
| 149690 | `"xx` | 1048577 | 1048494 / 1048534 / 1 | 0 / 0 / 0 |
| 149689 | `💡xxxxxx` | 1048576 | 1048492 / 1048533 / 1 | 1048492 / 1048533 / 1 |
| 149689 | `💡xxxxxxx` | 1048577 | 1048493 / 1048534 / 1 | 0 / 0 / 0 |

In all four cases, X both `8000 / 8034 / 1`, A both `0 / 0 / 0`.
The **private hook payload** maximum is 1,048,576 bytes, distinct from the
outer socket transport's 2 MiB limit, the 1 MiB policy input and the 1 MiB
serialized seed. Even a stdout below 1 MiB does not imply Claude fits. No
truncation, chunking or limit increase. A registered unrepresentable Claude
block returns `TooLarge` before counting. First admission maps that failure
to refusal with no consumer, view or side-prior changes. Slow checks its
fallback before takeover. This difference from TS is explicit, not D15.

### Held shell decision and seed

A separate 96-case TS replay used a temporary export of `replay` from
`test/contracts/hooks-shell/oracle.ts` with the runtime label set to 0.1.812.
Feed `{block: text}`, held, same command and flags. This isolates the actual
shell and write/commit path from policy construction. Repeat a quote (Q) or
lamp (L), fill the remainder with `x`. First six rows target UTF-16 units;
last two target envelope bytes including a 33-character report, overhead
106 for block or 109 for continue. Q costs 2 bytes/1 unit, L 4 bytes/2 units.
TS committed every scripted write. The Rust shell test pins the same bytes
except unrepresentable Claude. Values are **Q / L**, both active flags.

| Target | Block envelope bytes | Continue envelope bytes | Claude stdout | X stdout | A stdout |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 8000 | 16106 / 16106 | 16109 / 16109 | 16032 / 16032 | 16032 / 16032 | 16035 / 16035 |
| 8001 | 16108 / 16107 | 16111 / 16110 | 16034 / 16033 | 15970 / 15970 | 16037 / 16036 |
| 9550 | 19206 / 19206 | 19209 / 19209 | 19132 / 19132 | 15970 / 15970 | 19135 / 19135 |
| 9551 | 19208 / 19207 | 19211 / 19210 | 19134 / 19133 | 15970 / 15970 | 19137 / 19136 |
| 10000 | 20106 / 20106 | 20109 / 20109 | 20032 / 20032 | 15970 / 15970 | 20035 / 20035 |
| 10001 | 20108 / 20107 | 20111 / 20110 | 20034 / 20033 | 15970 / 15970 | 19966 / 19970 |
| 1048576 B | 1048576 / 1048576 | 1048576 / 1048576 | 1048502 / 1048502 | 15970 / 15970 | 19966 / 19970 |
| 1048577 B | 1048577 / 1048577 | 1048577 / 1048577 | TS 1048503 / 1048503, Rust refused | 15970 / 15970 | 19966 / 19970 |

At the last two targets raw block units were 524235 / 524236 and
524236 / 524237; raw continue units 524234 / 524235 and 524234 / 524234.
Claude retains all units; X retains at most 8000 and A 10000 here. A splits
a lamp at the cut, so its lone high surrogate becomes a JSON escape.

Rust `recorded_stop/tail.rs` changes the summary of the very same known
state. Measure the saved value as a BLOB in a savepoint, roll back and
pad the remaining 1,046,899 bytes. There is no TS private seed to compare.

| Pad | Exact pad units | Seed bytes | Result after adding one ASCII byte |
| --- | ---: | ---: | --- |
| Q | 523450 | 1048576 | InvalidQuery, no seed row |
| L | 523451 | 1048576 | InvalidQuery, no seed row |

Exact saves retained registration debt and zero holds. No partial seed.
The original PASS view survived. The recorded 530000-unit tail with lamps
also reached the bounded Codex display; negative vote left PASS, true paid
FAIL once, next read quiet.

### Transport and payment

Before the fix, the registered inactive Codex service test at 155000 failed
with `TooLarge` and zero holds. Fast first, Fast registered and Slow now
call `shell::stop_for_wire` after assembling the decision. Above 174720 units
(the worst-case six bytes per unit with 256 bytes reserved), it projects
Codex Block and Antigravity Continue with the host's own cut, including
line retreat and trailing primer. Normal codec admission still applies.
A projected answer must fit the display limit, so the shell cannot clip
it again. If JS negative slice would itself exceed the limit, leave the
original for one shell cut or reject it at encoding.

| Rust check | Before acceptance | After |
| --- | --- | --- |
| Fast policy only, lost stdout | 1 hold, no vote | quiet, still 1 |
| Fast policy + revision 2 FAIL, broken pipe | PASS, 0 holds | same display offered, FAIL and 1 hold on acceptance |
| Fast service combined, width 210000 | negative vote: 0 FAIL rows, 0 holds | true: 1 FAIL row, 1 hold |
| First registration, width 210000 | complete known fingerprint paid before output | no receipt, 1 hold |
| Slow fallback, width 155000 | X 8000, A 10000, each took 1 hold | Claude refused, idle retained, 0 holds |
| Slow optional news | negative vote keeps decided hold | news offered again, accept then quiet |

The 155000 native debug process once returned empty after 2.011 s at the
existing two-second deadline. That first assertion poisoned the other 13
fixtures. The full process edge therefore runs in release; debug still
checks the service edge and the six smaller widths. No deadline was raised.

## Pi 1.0.4 RPC

`pi/{rpc,extension}.mjs` runs the installed CLI in RPC mode with offline
agent directory, private HOME and TMPDIR, no context files, skills or project
approval. The extension points `openai-completions` at `scripted-1` on
loopback. RPC `new_session` invalidates the first API. Install the shim
with the new context. For both `nextTurn` and `followUp`, use either the
captured old `sendMessage` or the new one. The async case injects a throwing
`content` getter *inside* the real `sendCustomMessage` call. Writer reads
are after verdict ACK, not merely after a model request. The latter raced
the renewal verdict in an initial probe.

Each row reproduced in both orders. `g` is the accepted generation. H =
registration text, F = `PASS -> FAIL` present in model request history.

| API | Start / wake votes and ACKs | Handed into run / wait | After start | After wake | RPC send errors | Requests 1, 2 |
| --- | --- | --- | --- | --- | ---: | --- |
| Stale | false / false | null / null | header owed | PASS rev 0, idle file retained | 0 | H, HF |
| Fresh | true / true | g / null | clear | FAIL rev 1 paid | 0 | H, HF |
| Fresh, async fault | true / true | g / null | clear | FAIL rev 1 paid | 2 | neither, neither |

Stale threw `This extension ctx is stale after session replacement or reload`
twice before return. The first run renewed and accepted the header. After
the refused wake an explicit prompt collected the failure. Only fresh
success triggered request 2 automatically. Async returned normally twice,
then Pi reported `extension_error` with `event:send_message` and `probe content`.
The extra prompt did not replay the paid news. All three final views were
FAIL. A positive receipt does not prove display or recovery after a lost ACK.

## OpenCode 1.18.35 serve

`opencode/{serve,plugin}.mjs` uses `test/helpers/opencode.ts::runOpenCode`,
its isolated HOME, TMPDIR, XDG and config, and the same loopback HTTP model.
The plugin binds to the registered clone. Hold the first response until
revision 1 is failing. For race tests the real session abort emits
`MessageAbortedError`, so idle takes EndTurn then Wait. For timing tests
release the response normally. No synthetic daemon replies in either case.

The optional client factory wraps the real prepared answer or acknowledged
vote. A real user message cancels the waiter before the gated return. The
first row's attempted negative vote sees an already aborted signal (`miss`),
not an acknowledged negative verdict. In the two echo cases the SDK really
posts the text. Substitute the SDK's HTTP 400 response to `parts:null` for
the success at the shim boundary. Gate either rejection on the exact echo,
or processing of the exact echo on rejection. Refusal alone sends only the
invalid body. These are fault injections, not a claim that valid prompts
spontaneously return 400.

| Order | Wait vote / ACK | Writer at gate | Server prompt report | Exact echo | Added synthetic FAIL parts, chats 1/2/3 | Provider FAIL counts 1/2/3 |
| --- | --- | --- | --- | --- | --- | --- |
| Message before acceptance | false / miss | PASS 0 | yes | no | 0/1/0 | 0/1/0 |
| Message after positive verdict | true / true | FAIL 1 | no | no | 0/1/0 | 0/1/0 |
| Echo then rejection | true / true | FAIL 1 final | no | yes | 0/0/0 | 0/1/0 |
| Rejection then echo | true / true | FAIL 1 final | no | yes | 0/0/0 | 0/1/0 |
| Refusal without echo | true / true | FAIL 1 final | no | no | 0/1/0 | 0/1/0 |

Counts are in the last message of each planned request, not old history or
title requests. Final snapshots in all five cases: same pin, FAIL revision 1,
no registration debt. Both orders passed in debug and release. A separate
shim test covers replacement generations. No claim about arbitrary disposal.

## Release Stop timing

Three interleaved pairs per order, each a fresh server. `waitMs=0` gives
500 ms, `1500` gives 2000 ms. Values below are **cumulative ms** from first
`session.idle` entry by `performance.now()` in the plugin. Lookup ends at
Stop prepare entry (includes cached session identification). Answer includes
socket work; verdict is the positive ACK; SDK is `promptAsync` return; idle
is callback completion. The plugin also logs abort and the provider records
requests. These measurements include probe overhead. An integer wall clock
and the monotonic timer both bound the client. A `miss` can precede 500.000.
A fallback Wait is gated until after the snapshot, not allowed to mask debt.

| Pair | Wait | Lookup | Answer or miss | Verdict | SDK | Idle | Provider F | Writer / outcome |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| 26/22 | 0 | 2.015 | 447.338 | 454.007 | 465.793 | 465.922 | 1 | FAIL paid |
| 26/22 | 1500 | 2.488 | 486.435 | 490.954 | 502.832 | 502.957 | 1 | FAIL paid |
| 26/22 | 0 | 2.263 | 499.788 miss | n/a | n/a | 503.871 | 0 | PASS, F owed |
| 26/22 | 1500 | 2.572 | 464.509 | 470.165 | 481.670 | 481.763 | 1 | FAIL paid |
| 26/22 | 0 | 2.718 | 454.743 | 460.180 | 473.825 | 473.930 | 1 | FAIL paid |
| 26/22 | 1500 | 1.687 | 420.564 | 424.744 | 433.411 | 433.487 | 1 | FAIL paid |
| 22/26 | 0 | 2.985 | 501.374 miss | n/a | n/a | 502.151 | 0 | PASS, F owed |
| 22/26 | 1500 | 2.359 | 461.117 | 466.244 | 476.269 | 476.370 | 1 | FAIL paid |
| 22/26 | 0 | 2.385 | 500.977 miss | n/a | n/a | 501.763 | 0 | PASS, F owed |
| 22/26 | 1500 | 2.586 | 484.383 | 490.421 | 501.839 | 502.625 | 1 | FAIL paid |
| 22/26 | 0 | 1.986 | 485.713 | 492.197 | 507.242 | 507.171 | 0 | FAIL paid, SDK abort 507.056 |
| 22/26 | 1500 | 4.595 | 760.572 | 778.119 | 826.306 | 826.515 | 1 | FAIL paid |

Earlier pilot on the same VM before adding explicit SDK abort recording:

| Pair | Wait | Lookup | Answer | Verdict | SDK | Idle | Provider F | Writer / outcome |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| 26/22 | 0 | 2.617 | 482.786 | 488.676 | 500.301 | 500.194 | 1 | FAIL paid, SDK after idle |
| 26/22 | 1500 | 2.449 | 463.983 | 470.363 | 485.756 | 485.877 | 1 | FAIL paid |
| 26/22 | 0 | 2.345 | 403.923 | 408.262 | 418.640 | 418.730 | 1 | FAIL paid |
| 26/22 | 1500 | 2.169 | 402.413 | 406.714 | 414.591 | 414.915 | 1 | FAIL paid |
| 26/22 | 0 | 2.155 | 440.434 | 445.060 | 456.721 | 456.833 | 1 | FAIL paid |
| 26/22 | 1500 | 2.161 | 422.090 | 426.982 | 438.765 | 438.866 | 1 | FAIL paid |

Final zero-wait: 2/6 timely, 3/6 missed before the vote and left the
failure owed, 1/6 paid just before SDK timeout. In that last case the SDK
returned success after abort; there was no second planned request by the
observation cut. This does not prove it could never arrive. The earlier
pilot also had one late SDK return but did observe the model request.
Final 1500: 6/6 timely, all six paid with a model request. A timing test
pass means measurements were collected, not that every deadline was met.

An exploratory pending-producer debug run missed Stop at 501.234 ms (zero)
and 2002.157 ms (1500); no vote or provider continuation was seen and no
post-miss writer snapshot was taken. A release pending-producer control at
zero returned the silent answer at 453.551 ms and parked a real Wait, then
passed the before-acceptance case. These are not completed-producer samples.

**Slice 10c-2: confirm and profile zero-wait on quiet boat.dev.** This was
already a dedicated VM with serial runs, not the shared development host.
The misses are real here. Repeat on the integrated candidate and distinguish
untold server debt from a paid but late SDK continuation. Do not extend 500 ms.

## Reproduction and verification

Use the locked pnpm install and the two absolute Node pins in both orders
with the producer first on PATH. From `rust/` with `~/.cargo/bin/cargo`,
`--locked -j 2`, daemon `-p squeal-daemon --features daemon-allocator`:

- `build --release --bin squeal-dev`. No benchmark or full Vitest suite.
- `SQUEAL_REAL_HOSTS=1` on `test --test hook_process -- --ignored history::limits:: pi:: opencode:: --test-threads=1 --nocapture`: 14 passed per order. Use separate filters, not a literal pipe. The Rust-only job without pnpm runs the socket fixtures without installed hosts.
- Same environment with `test --release --test hook_process` and the same libtest flags, selecting `active_and_inactive_required` and `idle_wake_echo_and_cancellation` separately: 1 passed each per order. The latter prints the timing rows.
- `test -p squeal-hooks`: 1 unit and 122 integration passed. Daemon `test --lib`: 267 passed, 127 ignored. `test --test hooks_and_settlement`: 261 passed, 15 ignored. `test --lib -- --ignored fast::live::envelope:: slow::live::over --test-threads=1`: 15 passed. Counts per order.
- `node --test --test-concurrency=1 shims/pi/*.test.mjs shims/opencode/*.test.mjs`: 62 passed per Node. `cargo fmt --check` and scoped Clippy with `--all-targets -- -D warnings` clean.
- Temporary TS probes: 42 policy tests plus 3 shell loops (96 cases), then 24 exact-edge policy tests per Node. `cmp` identical between Nodes. No TS or package changes. The extra path substitutions and seed-length diagnostics were probe-only, not a new binary.

## Quiet boat.dev --release confirmation (1ef4927412)

032-321b, 2026-12-17 (Europe/Warsaw). One fresh `--no-env` Linux x64 VM (4 vCPU, AMD EPYC), shallow `1ef4927412488b6daef9646ac1fb92e797e1549a`. Serial runs after `pnpm install --frozen-lockfile` (12.15.0) and `cargo build --release --locked -j 2 -p squeal-daemon --features daemon-allocator --bin squeal-dev` (Rust 1.100.1). Same Cargo flags for `test --test hook_process -- <filter> --ignored --test-threads=1 --nocapture`, `SQUEAL_REAL_HOSTS=1`.

**OpenCode 1.18.35**, `opencode::idle_wake_echo_and_cancellation`, 26/22. Six planned pairs yielded only five complete pairs, so a third batch supplied three more. All reported samples below, in order. Cumulative ms from `session.idle` to Stop prepare, socket answer, positive verdict ACK and `promptAsync` return. A miss time replaces the missing answer or ACK. F counts `PASS -> FAIL` in the continuation at the loopback provider, not a provider timestamp.

| Wait | Lookup | Answer | Verdict | SDK | F | Writer / SDK abort (ms) |
| ---: | ---: | ---: | ---: | ---: | ---: | --- |
| 0 | 2.670 | 441.914 | 446.786 | 459.552 | 1 | paid |
| 1500 | 1.885 | 413.934 | 419.213 | 430.598 | 1 | paid |
| 0 | 2.758 | 489.082 | 494.232 | 510.123 | 0 | paid / 509.998 |
| 1500 | 4.199 | 418.233 | 424.239 | 436.594 | 1 | paid |
| 0 | 4.783 | 496.814 | 502.446 miss | n/a | 0 | owed |
| 1500 | 3.822 | 704.922 | 713.135 | 737.054 | 1 | paid |
| 0 | 4.201 | 485.909 | 492.372 | 509.705 | 0 | paid / 509.487 |
| 1500 | 2.413 | 455.696 | 463.691 | 476.875 | 1 | paid |
| 0 | 3.187 | 501.680 miss | n/a | n/a | 0 | owed |
| 1500 | 5.346 | 589.203 | 598.970 | 621.406 | 1 | paid |
| 0 | 11.584 | 502.783 miss | n/a | n/a | 0 | owed |
| 0 | 2.770 | 461.608 | 469.904 | 501.580 | 0 | paid / 501.375 |
| 1500 | 3.839 | 499.563 | 506.265 | 518.393 | 1 | paid |
| 0 | 30.813 | 502.733 miss | n/a | n/a | 0 | owed |
| 1500 | 3.471 | 803.823 | 822.509 | 874.904 | 1 | paid |
| 0 | 7.881 | 501.879 miss | n/a | n/a | 0 | owed |
| 1500 | 2.886 | 448.581 | 455.599 | 471.580 | 1 | paid |

**`waitMs=0`: 1/9 timely, 8/9 missed the unchanged 500 ms budget.** Four answer misses and one verdict miss left PASS revision 0 with FAIL owed before fallback Wait. Three positive ACKs paid FAIL revision 1 before SDK abort. No continuation was observed by the cut on any miss. This does not establish permanent loss.

**`waitMs=1500`: 8/8 measured timely within 2000 ms**, all paid and observed. One attempt unmeasured: batch 2 failed at `opencode.rs:53` (registration still owed), then `command.rs:126` (command deadline), before its last 1500 row. Cause unknown. Batch results: PASS 90.04 s, FAIL 125.77 s, PASS 88.54 s.

**Native**, `history::limits::active_and_inactive_required_policy_crosses_display_and_wire_limits`: 1 passed, 0 failed per order, `cleanupFailures == 0`. All seven widths together took 116.60 s (26/22) and 114.19 s (22/26). At 155,000 `w`s under the unchanged two-second deadline, both flags gave Codex 8,000 UTF-16 units and one hold, Claude and Antigravity empty output and zero holds.
