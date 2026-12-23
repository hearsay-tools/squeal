# 032-487: candidate 6 early challenge

Require evidence that each fixture reached its intended cut. A green exit
or unchanged test count cannot establish that.

Static analysis only. **Read in source code** refers to staged
[`2587570c8b8593aeef95bbfce1f80432d9046dcc`](https://github.com/hearsay-tools/squeal/tree/2587570c8b8593aeef95bbfce1f80432d9046dcc).
Rust test paths below start at `rust/crates/squeal-cli/tests/`.
**Inferred** cases challenge the proposed changes, not a completed patch.
No experiments or review verdict. Inputs via `git show` at `3e4b9e6ad0b5a90f5c9417e5a2b4142fb2c2f709`:
[032 D2/D9/D15](../spec.md), [amendments](../status.md), [beta.6](../tasks/beta-6.md),
[candidate 6](../tasks/beta-7.md#candidate-6-checks) and [review 5](../reviews/beta-7-r5.md).

| Question | Smallest counterexample (inferred, staged baseline) |
| --- | --- |
| 484: did the cut move? | Delay CLI launch 301 ms after relay creation. The first refresh can miss the entire injection window and still settle. |
| 484: was the pass late? | A negative read spans the deadline. Its return time is not the time of its snapshot. |
| 485: only rollback gains coverage? | Resolving Parcel from the bundle enables five other TS comparisons even with no packer. |
| 485: was inventory preserved? | Replace one engine under the same PID and path. Even an identical printed list misses its changed token. |
| 486: can a Busy be retried? | The same refusal bytes on an unpinned first call do not qualify. A concurrent success can pin a sibling while a second read is outstanding. |

## 484. Observe the actual proof and the actual key

**Read in source code.** `status_wait/relay.rs:93–123,196–296` starts the
clock before spawn, records movement before forwarding, and logs a reply
before an unchecked write. `status_wait/movement.rs:29–37,82–113` selects the proof by
pass arrival, not reply time. The 600 ms refresh delay does not put its
arrival inside `0..300`. The last fresh pair alone proves no earlier flip.

**Inferred.** Keep the listener nonblocking. Challenge inherited nonblocking
mode on the accepted socket before restoring blocking mode and cloning.
A greeting-only ping ends normally; a partial header is not a ping. Retain
the first failed stage, including forwarding, and bound shutdown if one
side never sends. In all six cases require real Stats and pass traffic with
successful replies. For movement, show the proof's `pending` actually
changed and the reply was forwarded. Require that moved pair before a
fresh settling pair, or movement through the last proof in the all-moving
control. Keep the 70 ms delay, call caps and timeout negatives. A relay
failure is not evidence that the CLI accepted a stale cut.

**Read in source code.** `status_wait/{pace.rs:19–65,99–139,boundary.rs:49–99}`
allows a 30 s gate escape and counts all passes. [477](beta-7-macos-status.md)
reports body entry after primer exit. The CLI starts its own clock and can
retain a previous cut until timeout (`rust/crates/squeal-cli/src/status_wait/mod.rs:89–103,293–332`).

**Inferred.** Keep the 100 ms primer. Witness this nonce's body before direct
spawn, actual release at the 1950 ms target and successful consumption
outside the watched root. Escape is not consumption. Pin the running
`test_file_keys` worktree/project/path/key; check `checks` and `results` for
that test and key and pending clearance, not just revision or count
(`test/contracts/store/schema.sql:24,176,249`). Preserve key changes as
evidence. Use fresh short read-only snapshots through child exit. Bound
publication by last negative **start** and first positive **finish**.
Errors give no bound. Negative at 2490–2510 ms, positive by 2520 ms leaves
2500 ms ambiguous even on one clock. A negative begun past the actual
deadline supports late publication. An early positive with a full pass left
and timeout warrants pacing investigation; exit and `waitedMs` cannot date
the final selection. Keep the 2500 ms settled/pass, child under 3 s and
late-result control regardless of diagnosis.

## 485. Check the resolution site and the refusal separately

**Read in source code.** `.github/workflows/rust.yml` defaults to `rust/`.
`update/mod.rs:13–35,145–147` clears the environment and gates the packer
on checkout `node_modules/.bin/tsx`. In contrast, `status_at/mod.rs:13–48`
checks Parcel resolution from `plugins/claude-code/dist/cli` on macOS.
Five calls to `compare_live` gain TS legs: `status_at/live.rs:104,223,320`,
`status_at/live/regressions.rs:191` and `status_at/live/provenance.rs:14`. These are not the
18 guarded update bodies counted by [478](beta-7-macos-update.md).

**Inferred.** Require Node and working Python PTY. From the actual bundle
directory verify the isolated frozen production link, locked watcher and
Darwin binding 2.6.0 (`pnpm-lock.yaml:929,3337–3345`), import, subscribe
and unsubscribe. Resolution alone cannot prove the binding loads.
Keep scripts off, root modules and tsx absent before Cargo, and the link
live throughout. Report the five comparisons on real macOS, not a skip
or Linux substitute. No D2 permission, cache or dependency expansion.

**Read in source code.** `update/removed.rs:83–100,215–225,233–301` strips
PID, conflates wrapper and child exits and checks only symlink existence.
`rust/crates/squeal-cli/src/update/{mod.rs:19–30,172–185,active.rs:39–60,334–344,stop.rs:28–32}`
compares more than it prints. The prompt ends in a space, not a newline.

**Inferred.** Keep terminal stdin. Drain child stderr through the prompt,
start `third`, prove four listed entries became five on the original owner,
then answer. Require wrapper success, child 1, exact `squeal update: daemon
inventory changed; check again` after the prompt and EOF, not a drain
timeout. Preserve 60/90/5 s bounds and reap on error. Compare labels,
including the removed path, plus passive server, phase and registration
identities across confirmation. Compare launcher bytes and actual link
target. Keep unreadable-root refusal, replacement bytes, WAL checks and
restored TS pass. Stop TS even on a failed status; `Clone::drop` targets
native only.

## 486. One refusal, not another poll

**Read in source code.** `rust/shims/client/socket.mjs:55–117,143–205`
collapses refusals and missing replies in `stats`; `exchange` checks compact
bytes and Ready, and can bootstrap tag 7. The desk can send Busy **before**
decoding expiry (`rust/crates/squeal-daemon/src/socket/{desk.rs:159–194,message.rs:118–128}`).
[472](beta-7-stats.md) reproduced contention, not either missing frame.

**Inferred.** After bootstrap, align five Rust settle CLI returns. One Busy
then success means five CLI calls and six observer requests, excluding setup
and CLI-internal traffic.
Record each Busy in the cell before proceeding, even on failure, including a
second Busy. Only the first, already pinned, exact `[1,pinnedServer,false,0]` qualifies. Reject `0.0`
bytes, extra fields, other refusals, wrong Ready or reply, EOF, `UNSENT`
and timeout. No replay on bootstrap, join, preflight, session or pre-stop.
No grouping polls, replaying work or changing TS cadence.

**Read in source code.** `bench/bridge.mjs:30–79` starts registrations at
null, uses `find` and accepts absent error counters. `bench/paired-start.mjs:60–83,123–164`
can return success before checking time. `bench/paired-cell.mjs:155–180,213–225`
uses elapsed cell time, starts cleanup on rejection and writes `cell.json`
in `finally`.

**Inferred.** Hold A's retry while B first pins sibling R. Return R′ to A,
or both R and R′. Require exactly one active row per started root against
live pins after await, unchanged owner, present trace, host PID array and zero
failure counters (not missing fields). Keep the `liveEndpoint` path, clone, version
and server fixed across both `exchange` calls. A CLI
starting at 299999 ms and returning at 300001 leaves no observation budget.
Charge CLI and import to the 300 s settlement. Cap wall and monotonic
five-second deadlines by remaining
duration, not the cell timestamp. Keep integer wall expiry unchanged and
reject late success. Fail B while A waits: no orphan poll during cleanup or
lost refusal. Test the flat `bench/*.mjs` copy with `clone-socket.mjs` and
no adjacent checkout (`bench/boat-run.sh:132–139`), not just injected Stats
in `test/bench/bridge.test.ts`. Matching source SHAs alone do not identify
the harness copied from disk.

**Open (inferred).** Neither failed Rust stress leg can be reclassified.
Darwin behavior and any missed direct read remain undetermined. [479](beta-7-floor-lint.md)
records a separate shared provider failure on Node 22.19.0 with ESLint
9.39.1. A verified managed 9.39.5 finding and recovery cannot erase it or
justify changing the loader or v6 identity. No beta.6 waiver carries over.
