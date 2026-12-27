# Beta.7 R9: Linux Fast entry (032-514)

**Keep [433's failed idle delivery](beta-7-package-r9.md#fail-no-idle-turn-in-fast) open.**
Both new cells woke A exactly once. Only the traced cell established Wait
Pending before Fast Admit. Neither reproduced the original missing idle
turn. The comparison cannot assign a cause or justify a waiver.

## One pair, 2026-12-22 (verified by experiment, R9)

[Decision 67676](../tasks/beta-7.md#514-measure-fast-entry-on-linux).
Installed Linux x64 `0.2.0-beta.7`, `590d00a501afe8b07e31dfb26066639193de36ab`,
[workflow 51070001254](https://github.com/hearsay-tools/squeal/actions/runs/51070001254)
from the coordinator's handoff, not a new CI query. With replacement
objects disabled, `git show`/`cmp`, `sh -n`, `git archive` and
`sha256sum -c` matched [R9's pins](beta-7-package-r9.md#provenance-and-method)
and [R6's four driver archives](beta-7-package-r6.md#provenance-and-controls).
`python3 r6/verify` matched commit fields, archive and binary sizes and
hashes, and all 46 payload paths, modes, sizes and digests against the
R9 manifest. Installed digests also matched, including `bin/squeal`
`716f13e37958`. No product edits. Stable cache for setup only.

After the [setup miss](#setup-miss-before-measurement), the coordinator
authorized one replacement under 63450 (`3244a12e2b`). Minimal then traced,
once each, on that same large Linux Boat (`--no-env --no-snapshots
--no-monitoring`). Node 26.13.0 archive verified. Three fixture users,
loopback OpenSSH only. `sync` after fixture generation before each driver.
Fresh HOME/XDG/temp, clone and linked roots at the same paths, wiped guest
caches. Vitest 5.0.3, node:test, ESLint 9.39.1. Remote planning, command
pool, `whenLost: not-run`, no Stop policy override.

Applied `510/driver.patch` once to original 458. All four outputs matched
`510/timeline.md` before observation changes. Omitted stable version call
and network reset. Ran `scenario-433.py --label fast --no-stable-session
--gated --attended --idle --own-edits --observe 10` with isolated paths.
Same simulated Claude hooks, pre-edit readiness, gated title first failure,
3 s hold after Fast probes and 60 s observation after release. No admission
barrier. Measured dispatch and bracketed `/bin/sh -c` with monotonic host
times. Only the second cell attached `strace 6.8 -f -ttt -yy -s 8192` to
A's host and descendants at 9.320, after listing. Reduced successful
`execve`, `flock`, framed `sendto`/`recvfrom` by socket and returned bytes,
and `exit_group` in memory. No raw frames retained.

| Observation, seconds from each driver start | Minimal | Traced |
|---|---:|---:|
| Service / tick, registrations A / B | `9299f67c` / 12984, `7870dcf9` / `fe1b6f66` | `cc4f51ef` / 23092, `ce532112` / `af0ad308` |
| A startup waiter silent 0 / both roots ready | 3.761 / 7.950 | 4.089 / 9.309 |
| Edit / batch returned without verdict / running Stats | 8.044 / 9.093 / 9.104 | 9.482 / 10.592 / 10.603 |
| Dispatch Fast, Slow, waiter (within 0.1 ms) | 9.10445 | 10.60329 |
| Slow host interval, silent 0 | 9.10496–9.11811 | 10.60407–10.67842 |
| Waiter host interval, exit 2 | 9.10520–13.01700 | 10.60438–14.41884 |
| Fast host interval, silent 0 | 9.45499–9.51662 (62 ms) | 10.95410–11.09547 (141 ms) |
| SQL idle with exact pending key, first / pre-release | 9.518 / 12.547 | 11.097 / 14.129 |
| Gate released / revision 1 FAIL recorded | 12.552 / ~12.873 | 14.132 / ~14.318 |
| Idle key gone by / named wait returned 1 | 72.557 / 72.599 | 74.141 / 74.217 |
| Revision 2 PASS recorded / recovery batch / wait 0 | ~73.166 / 73.718 / 73.745 | ~75.303 / 75.837 / 75.871 |

Both initial watcher calls in each cell exited 1 (no store). Then pinned
Ready and Stats: both registered roots active, observation ready, ten files
and keys each, no results. `status --full` awake on distinct g1/g2,
remote-key, ten unknown each. Baseline `status --wait 60000 src/title.ts`
returned 3, not a pass. Same owner PID/tick, incarnation and registrations
at listing, running, pre-release and before wait within each cell. Consumer
timestamps unchanged through recovery. No observed restart.

All generated locks matched R9 SHA-256 `249867f816b1beab0a0ef9c9a6aacc7c98950e31fba27a259ed45879f6dc8512`.
Dependency prefixes `a18c4bbb` and `74d5a3b3` matched. Both cells matched
SHA-256 of the verified R9 generator's gated test `774dc25ece73` and source
`7593657e26bb` → `bf08a36e4451` → `7593657e26bb` (reconstructed from
fixture and substitutions, not archived R9 disk hashes). Full keys agreed
between cells. Prefixes agreed with R9: A running, idle and FAIL
`ece79eca30e4`, restored `fd211b5f1b84`. B unchanged at revision 0.

A received one first-observed g1 failure on waiter stderr before any
post-edit named wait. The next Read was silent. One FAIL -> PASS before
wait 0, no replay or title verdict to B. Each wake's normal simulated
follow-up Stop rearmed a waiter that returned 0. Both drivers exited 0.
SessionEnd, CLI stops and both `daemon-exit` releases per cell returned 0.
Two completed runs per store, only first-seen-fail and fail-to-pass,
three current pass states, no pending title, no consumers or views,
`quick_check` ok. Both machines detached without leases, no taken markers,
only fixture sshd listeners on guest users. `boat deletion status` completed
15:28:38 Europe/Warsaw.

## What reached the owner? (verified by experiment, traced R9)

Trace times are syscall timestamps, not daemon commit or client validation
times. Wall times relative to launch clock sample, including result times
above. Sampled wall vs monotonic drift under 0.02 ms. First Stop only:

| Role | Shell / wrapper / native exec | Prepare start stamp | Stats send / reply | Admit send / reply |
|---|---|---:|---|---|
| Slow | 10.60572 / 10.60776 / 10.60949 | 10.61104 | 10.65396 / 10.65534 | 10.66782 / 10.67603 silent |
| Waiter | 10.60561 / 10.60769 / 10.60923 | 10.61004 | 10.66003 / 10.66045 | 10.67067 / **10.68119 Pending** |
| Fast | 10.96066 / 10.96295 / 10.96432 | 10.96604 | 10.99494 / 10.99609 | **11.01909** / 11.09352 silent |

Same ready incarnation, Stats tag 7 with both active registrations. L1
acquired by Slow, waiter and Fast at 10.61893, 10.62034 and 10.97686.
Waiter acquired L2 at 10.62759. All three tag 12 admissions pinned the same
A engine, generation and turn 1. Waiter's first poll already returned
Pending at 10.94160. Fast Preflight 11.00536/11.00961 returned launch
ineligible and that stamp. Last observed Fast operation: successful Admit,
no report to vote on. Native exit 0 at 11.09429. Fourteen waiter polls:
13 Pending, then Wake at 14.41050. Positive tag 9 vote 14.41416 confirmed
14.41703 for that report. Batch votes confirmed 10.58988 and 75.83162.
Seventeen receive decode misses from 16.489 on **rearm** (Slow and waiter),
not on first Stop. Rearmed poll and cancel refused 4 (Conflict) after the
repair edit. No complete second-turn wire history claimed.

**Read in source code, R9.** `install.sh:2094–2121` sets 2/3600/3600 s
for Fast/Slow/waiter. Simulated limits 30/3700/3700 s. Only Fast delays
350 ms before the host timer. Under `rust/crates/`, `squeal-cli/src/`
`main.rs:68–85`, `hook/mod.rs:51–83,99–116` start the native budget at
`main`, before the Prepare timestamp: 1800 ms/3600 s/3600 s. Default
waiter wait 3540 s (`squeal-hooks/src/lib.rs:14`). Connect and steps cap
at 2 s (`hook/provider.rs:98–105`, `squeal-daemon/src/invocation/native/mod.rs:58,194`).
`socket/message.rs:131–154` adds truncated remaining milliseconds to a
wall sample. `socket/client.rs:127–163` checks replies after receipt.
`service/hooks/drive/fast/decide.rs:112–145` guards the idle write.

**Inferred, R9.** Fast's traced `main` falls between native exec and the
millisecond start stamp plus rounding, about 10.964–10.967. Deadline about
12.764–12.767, consistent with **12.76504** on all three observed requests.
Slow/waiter Admit expiries 12.65504/12.66004 are step limits, not process
deadlines. Minimal Fast's host bracket only bounds native expiry to about
11.255–11.317 if entered. No minimal exec, lock, Pending, method, vote or
exact deadline evidence. SQL samples establish a saved key, not commit time.

Compared with [510](beta-7-fast-r9.md), tracing coexisted with timely
admission and wake. It did not always prevent them. The 79 ms host-time
difference in one fixed-order pair cannot isolate tracing cost or explain
433's 2044 ms, missing Fast decision and in-turn samples. Watchdog expiry,
refusal, local delay and transport loss in that original case remain
unresolved. No evidence there of loss **after** saving a key. No repair,
repeat or D15 exception follows from this pair.

## Setup miss before measurement

**Verified by experiment, R9.** The first Boat stopped before the baseline
wait, edit, Stop or trace. Times in seconds from driver start. Installer 0,
version `0.2.0-beta.7`. Initial watcher status 1 twice (no store). Both
SessionStart commands and A's startup waiter returned 0. Both guest
acquisitions returned 0. Sampled Vitest and node:test hosts on g1 at
5.580/8.205 and g2 at 6.105/8.730. B warned at about 5.528. Remote key
notes A/B at 8.172/8.675 (wall times relative to driver origin).

- 9.130: pinned Ready and Stats, service `2c81b1d2`, tick 12621. A/B
  `73146d1b`/`1849c0d0` active, registrations `82e7066f`/`574e9210`,
  observation ready, ten files and ten keys each, revision 0 title
  `fd211b5f1b84`. Zero owner or cleanup failures. Both machine records
  awake, leased to the corresponding roots. A single sample, not continuity.
- `status --full` A/B at 9.130/9.140 returned 0 in 9/8 ms, empty stderr.
  Both showed running daemon, ten unknown, command pool, remote planning,
  remote-key Linux x64 Node v26.13.0. Background, edit, slow and group
  for Vitest, node-test, pytest and Jest describe routing, not four runs.
  A g1 `awake`. B g2 `degraded-disk`: **13 ms/sync, limit 10 ms**.
  `onSlowDisk` warned and allowed work. No transport error reported.
- `require_ready` (510-patched `scenario-433.py:510–529`) requires the
  regex `cmd:g([123]): awake` on each root as well as the other fields.
  B failed that assertion. Driver 1. The distinct-destination and empty
  results assertions were not reached. Both leases remained at abort.
  Cleanup `squeal stop` A/B and both `daemon-exit` releases returned 0.
  Detached, no leases or taken markers, only three fixture sshd listeners.
  SQLite `quick_check` ok, zero consumers, runs and results. Boat deletion
  confirmed complete 15:22:25 Europe/Warsaw.

**Read in source code, R9.** `rust/crates/squeal-remote/src/`:
`disk_check.rs:9–35,102–114` displays a rounded median of twenty 4 KiB
syncs. `machine_share/disk.rs:76–96`, `daemon_lane/pool.rs:52–61` and
`summary.rs:72–115` distinguish an allowed but degraded lane summary
from refusal or unreachability. At least one ready lane suffices, not
proof of every lane. The fixture excluded a valid warning state.
