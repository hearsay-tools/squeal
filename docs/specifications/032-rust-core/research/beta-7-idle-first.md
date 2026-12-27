# Beta.7: silent idle waiter on the same daemon (032-458)

**Hold R3 for the missed wake.** The installed waiter owned the wait and
polled the same engine, but got a refusal instead of news. The test ran.
The next batch delivered the failure once. That does not wake an idle agent.

## Answers, 2026-12-21

| Question | Finding | Evidence |
|---|---|---|
| Does it require SSH, restart or a second waiter? | No. Local `f326b` missed with one A waiter, one registration and no replacement. | verified by experiment, R3 |
| Is first failure excluded? | No. It woke in 9/10 first-failure cases. Prior PASS woke in 3/3. Neither sample establishes a rate or a necessary condition. | verified by experiment, R3 |
| Is this [451](beta-7-waiter.md)? | No. Its two uninterrupted controls woke. Its deferred case lost the daemon. [012 CC2/CC3](../../012-claude-code-adapter/spec.md#cc3-idle-waiter) requires re-arm and a wake for matching idle news. [032 D15](../spec.md#d15-which-differences-matter-2026-12-13) and [decision 40230](../status.md) waive delay only across replacement. | inferred, R3 vs 451 `f5d84456cf` |
| Did 457 cause or cure it? | Not required and not sufficient to prevent it. R2 already missed. `git show 529546820a` changes routed discovery backoff (`squeal-engine/src/assembly/{drive,scan,remote/discover}.rs`), not this local successful listing or the waiter. | read in source code, R2 to R3 |

## Installed comparison (verified by experiment)

Linux x64, one disposable Boat, local runners only. Staged `0.2.0-beta.7`:

| Build, workflow | Commit | Archive SHA-256 |
|---|---|---|
| R3, 50903736497 | `529546820ab91b362ce43aed4ea965ea0bfafab0` | `3538395c7e6c1ea567fc0a86ab52a0858f9257e2133072e6934fa4dcf7b043f9` |
| R2, 50888608426 | `112085c2a870a22ad3c0cdd3cd7d6e85aae6c92b` | `f7fa2721234c9412a54ac98c8bc1456d4e72b44c11e9306df5a2243cf2e0e463` |

Checked supplied checksums, descriptor commit, extracted and installed
binary (R3 `7b18f04e…115e84`), installer against each commit's `install.sh`
(`634db65e…7dfcb3`), `--version` and native Stop paths. Installed over
`git archive squeal--v0.1.812 plugins/claude-code` with a stub `claude`:
`sh staged-install.sh --prerelease --version 0.2.0-beta.7 --release-source "$stage" --yes`.
Fresh HOME, XDG, temp and clone per case. No real Claude session or account.

Throwaway `repro-458.tgz` shared with coordinator, SHA-256
`62463988d96f5e178e0254c56248fca07a4fceeacd4b82934b0cdeadd286df48`.
451 control plus 433's overlapping dispatch (`562bb47d`, `d54058d5`).
Two linked worktrees, independent attended CLI hosts, installed hooks.
Send all entries before awaiting synchronous Stop. Track each waiter request,
not just the latest. No synthetic Stop after wake. Vitest 5.0.3, node:test
and ESLint fixture. In A:

1. After both SessionStarts, `status --wait 60000 src/title.ts` listed
   `test/title.test.ts`, exit 3, no result. For `--prior` only, add a comment,
   send PostToolBatch and wait for PASS first.
2. Gate the test body, replace the empty-title fallback with `return t;`,
   send PostToolBatch after 1 s. Require `status --full` running title,
   silent Stop and stop-slow. Read the store read-only, run `status`, hold
   about 1 to 3 s, sample again. Release without sending another hook.
3. Sample after exit, run the named wait (1, current FAIL), then two Read
   batches. Count title deliveries and inspect `consumer_views`.

| Build / Node | First failure: waiter exit 2 | PASS → FAIL: exit 2 |
|---|---|---|
| R3 / 26.13.0 | 4/5, one silent exit 0 at +422 ms | 2/2 |
| R3 / 22.19.0 | 5/5 | 1/1 |
| R2 / 26.13.0, 22.19.0 | 26 woke +645 ms, 22 silent +356 ms untraced (`f222`) | not run |
| Stable 0.1.812 / 26, 22 | 26 woke +587, +527 ms; 22 +315 ms | 26 +511 ms; 22 +321 ms |

`bash scripts/run 22 f222 r2` and `bash scripts/run 26 fSshort stable --delay 1`
are untraced controls. `--prior` adds the earlier pass. Times from gate release. Each wake named title once, no repeat. Both misses
left the same key owed until the first batch. Separately, a forced R2/26
duplicate lost `flock` with `EAGAIN` and exited silently while the owner
woke +630 ms. That is not the missed wake. Excluded an artificial paused
case whose probe counted a second process holding the store.

## First failed exchange (verified by experiment, R3 / Node 26.13.0)

`bash scripts/t 26 f326b r3 --delay 1` traced only A's Stop waiter
(`strace -D -ff -ttt` on flock/sendto/recvfrom). `python3 scripts/proof.py`
and `python3 scripts/phase.py` gave this sequence:

- A SessionStart waiter exited 0 in 34 ms. B's was pending for its own
  worktree and session. A's Stop waiter won the lock. Engine Admit returned
  Pending (250 ms), then four more Pending replies with rotating tokens.
  Idle revision 1, title alone, `newTestFiles=false`, `pending=running` at
  `b0da25fd886ef3588c90dc77cf2be180a6b7eeffd491870d43d0715435577564`.
- Last Pending about +83 ms. `results.recorded_at` +293 ms for that key.
  Relative to **recorded_at**, Poll +52 ms, `[1,same,false,1]` +114 ms,
  Cancel of last token `[1,same,false,4]` +127 ms. Approximate syscall
  entry times, not SQL commit or exact response times. No Answer or vote.
  Exit 0, both streams empty, lifetime 1,584 ms.
- Same wire incarnation and engine registration. Same sampled daemon PID
  and start ticks, serving ledger, A worktree/session/main, registration
  time and generation. Turn epoch `:1` still idle, contact unchanged,
  `first-seen-fail` current, no title view. First batch alone delivered,
  epoch `:2` in turn, view FAIL. No restart, prompt or key change intervened.
- `bash scripts/t 26 f326t r3` (3 s hold), same key: Poll +69 ms relative
  to recording, Wake +143 ms, positive verdict +155 ms. Exit 2 at +483 ms
  from release. Tracing affects scheduling. Even the 1 s hold woke on
  repeats. This is not a deterministic selector.

## What the refusal proves (read in source code, R3)

Paths under `rust/crates`, daemon paths relative to `squeal-daemon/src`.
`squeal-hooks/src/stop/idle.rs` saves pending keys. `Idle::waited_for`
checks a saved key directly. Firstness matters for newly discovered files,
not this one. `IdleWait::poll` selects before trimming. Stable `ace84ed8f3`
re-reads the store (`src/harness/shared/waiter.ts`, `src/core/delivery/delivery.ts::waitForDelta`).

`service/hooks/drive/idle.rs` probes Pending Facts. A candidate wake must
claim, reread facts and delivery together (history if busy, fresh otherwise),
recheck and offer (`idle/wake.rs`). `socket/{mod,message/response}.rs`:
**1 = Unavailable, 4 = Conflict**, not Busy (0). Changed inspection or Main
evidence can yield 1 (`hook_read/guard.rs`, `service/mod.rs`), as can other
errors. Checkout drop can cancel the token and claim can consume it
(`drive/step.rs`, `receipts/waits.rs`). Conflict does not identify which.
`invocation/{native/controls,exchange}.rs` tries Cancel, returns a miss;
`squeal-hooks/src/shell/mod.rs` exits 0 by default on fault, not a successful
quiet decision. The precise server branch is not determined by this trace.

**Follow-up (inferred, R3):** the coordinator reports that 460 instrumented
another reproduction and found `tests.revalidate` changed on the post-claim
Fresh `Plan::Both` read with the pin still current, before offer. That fits
this wire sequence. It does not prove which check failed in `f326b`.

## Separate early exit and controls (inferred, R3)

433's supplied R2 `r11n` timeline shows exit 0 +306 ms after release,
still idle at +60 s. Its R3 `r11n2` report instead has A SessionStart waiter
out in 24 ms and Stop waiter out in **8 ms**, before both sibling hooks
finished and 3 s before release. Neither SSH case has lock or wire evidence.
The latter cannot be the normal 250 ms second step or 10 s grace expiry.
Process exit order does not establish writer order.

`squeal-cli/src/hook/provider.rs:294` takes the lock once per attempt.
`waiter_lock/NOTES.md`: clone, worktree, session and agent select it, not
generation. B cannot exclude A. A free marker is not a live waiter.
Only proven absence waits for registration. A stamp goes directly to
admission. End retains generation and turn (`consumers/{comparison,epoch}.rs`,
`settlement/turn.rs`). Even before End, empty scope should return Pending.
But `service/hooks/native.rs:189,245,155` checks quiescence at comparison, after drive
and at encode. An overlapping writer can refuse Idle there, at initial park,
internal checkout or defer (`receipts/{mod,waits,submission}.rs`). Slow's
parking exception does not cover Idle. A rotated token may never reach the
caller. Lock loss, setup failure and the exact first refusal remain unproved.

**Deterministic controls:** split gate release from `settled()` in
`squeal-daemon/tests/service/idle/{live,cuts}.rs`. Pause a live Claude Poll
after the claimed read. Move test evidence before recheck without changing
the key or turn. Compare with polling only after settlement. Capture probe,
claim, recheck, offer and refusal separately. Independently bracket first
Wait Admit before, during and after Fast End and Slow writes. Record lock
winner, stamp, first reply and any stranded Idle token. Require one wake
and no batch repeat for the same turn and key, none for a superseding
prompt or moved key. Preserve original deadlines and votes. Do not replay
an uncertain delivery.
