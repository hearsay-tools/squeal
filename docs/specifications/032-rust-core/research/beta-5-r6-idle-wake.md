# R6 idle wake after stop and explicit start (032-390)

Researcher, 2026-12-21, at `59c247f7f9`. The question: under stable
`squeal--v0.1.812`, with no daemon validating, can EndTurn keep files that
get a result after `squeal start`? Does an already idle consumer then get the
news without a prompt? This file records stable behaviour only. Rust owners
check Rust separately.

Setup:

- Source: `git archive squeal--v0.1.812 src`. Paths below are relative to
  that tree's `src/`.
- Probe: the committed `squeal--v0.1.812` `plugins/claude-code` bundle
  (`dist/*.mjs`, `dist/cli/squeal.mjs`). It ran on one disposable Boat
  `default` sandbox (4 vCPU, BogoMIPS 8583.82) with Node 26.13.0 from
  nodejs.org, for about 9 minutes. The sandbox was deleted afterwards.
- Each case used a fresh `/tmp/r6idle-<case>` directory with `HOME`,
  `TMPDIR`, `XDG_RUNTIME_DIR` and the XDG dirs inside it. The fixture was a
  git repository with a `nodeTest` project `app`, `x.test.mjs` and
  `y.test.mjs`, both passing, and the default policy (`lookup-only`,
  `stop.waitMs` 0).
- A throwaway Python driver (not committed) acted as the harness. Every hook
  was its child, so registrations recorded a live harness process. It piped
  Claude Code JSON into `node dist/<event>.mjs` with
  `CLAUDE_CODE_SESSION_ATTENDED=1`, and ran `waiter.mjs` in the background
  as `asyncRewake` does. It read `store.sqlite` read-only between steps. It
  used no `hooks/run` wrapper and no `stop-slow.mjs`.
- No live state, provider, CI, benchmark or tracked file other than this one
  was touched.

## Answer

Yes. A file pending at EndTurn stays owed through `squeal stop` (ordinary or
`--until-start`), whether the stop comes before EndTurn or after the waiter
arms. After `squeal start`, the waiter that is already armed wakes the idle
agent with the result. No prompt is needed. It woke 6.4 to 7.6 s after
`squeal start`, which is the 6 s test plus startup. Two things end this:

- The file's key changes before its result lands, for example an edit made
  while stopped. The waiter then trims the file and stays silent. The next
  prompt delivers the result.
- The waiter is gone. It times out 3540 s after arming and is not re-armed
  until the next Stop or prompt.

Nothing depends on which daemon produced the result. No generation token
gates idle delivery.

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | Can EndTurn with no daemon keep files that get a result after start? | Yes. EndTurn reads the store only. A `queued` row at its key is owed | experiment (B2) + source |
| 2 | Does the idle consumer get news without a prompt? | Yes, from the waiter already armed, 6.4 to 7.6 s after `squeal start` | experiment (A1, A2, B2) |
| 3 | Which files are owed | Pending in the store at EndTurn (queued, running, or a pending state) plus undelivered entries, each at its key then. Not: files added or edited later, stale non-pending files, a key that moved | experiment + source |
| 4 | Stop before EndTurn vs after the wait arms | Both wake. Before: the first Stop speaks the stop notice and the turn goes on. The next silent Stop ends it with the file owed | experiment |
| 5 | Waiter lock | One waiter per consumer. A later Stop's waiter loses the lock and exits 0. The earlier waiter reads the new turn row live | experiment + source |
| 6 | Consumer expiry | A stop or start never unregisters. Only a running daemon expires consumers, store-wide. An armed waiter's lock blocks the 10 min rule, not the 12 h rule | source |
| 7 | Generation ownership | None. Owed files are tied to their test-file key, not to a daemon | source |
| 8 | Minimal reproduction and negative control | Cases A1/B2 (positive), C and D (negative) below | experiment |

## Findings

**Q1, Q3: what EndTurn keeps** (read in source code, confirmed by
experiment). `endTurn` (`core/delivery/turn.ts:180`) writes the idle turn
row: every file with a pending state, every keyed `test_file_keys` row with
`pending` not null, and every undelivered entry, each with its current key.
`delivery.endTurn` (`core/delivery/delivery.ts:520`) runs in one store
transaction and needs no daemon. With no daemon serving, the hook writes
through its own connection. The waiter delivers an entry only while
`waitedFor` holds (`turn.ts:262`): the file is listed and `atKey`
(`turn.ts:209`) still sees its recorded key. `trimmed` (`turn.ts:281`) drops
a file once it is no longer pending or has moved key.

By file class:

- **In flight at stop.** `squeal stop` cancels the tier and records the
  unfinished file `queued` at the same key. Observed in A1, A2 and B:
  `running` became `queued`, key `c3ba5c2e…` unchanged. A new daemon also
  turns any leftover `running` into `queued` (`core/store/repos/test-files.ts:127-131`).
  Files whose module ended before the cancel keep their results, per the
  scheduler (`core/scheduler/tiers.ts:473-475`, source only, not probed).
- **Queued or pending in the store.** These are owed at EndTurn. At start,
  `bootstrap.ts:293-299` queues every handed `pending` row whose lookup
  misses, even under `lookup-only`. So the owed file runs at the same key
  (A1, A2, B2).
- **Cancelled, then left unkeyed or blocked.** `requeueFile` returns early
  and leaves `pending` null (`core/scheduler/record-tier.ts:153-178`). The
  waiter trims the file. Source only, not probed.
- **Already owed (undelivered at EndTurn).** These are listed in the turn
  row. A Stop that has news to tell speaks instead of ending the turn
  (`harness/shared/stop.ts:215-230`), so they reach the waiter only through
  a later, silent Stop.
- **Edited while stopped.** Not observed until a daemon runs. At start, the
  `start` revision re-keys the file, `atKey` fails, and the waiter trims it.
  Case D: x moved from `c3ba5c2e…` to `4305bf5e…` at revision 2 and ran
  FAIL. The turn row went to `testFiles: []`, there was no wake in 30 s, and
  the next UserPromptSubmit delivered the FAIL.
- **Added while stopped.** Not listed (`newTestFiles` was false). In D,
  `z.test.mjs` was keyed at revision 2 with `pending` null. It was not run
  under `lookup-only` and not told.
- **Stale and not pending at EndTurn.** Not owed. Only a prompt or a tool
  boundary tells a later change.

**Q2, Q4: idle wake** (verified by experiment). Every case started with
SessionStart, a first scan that keyed both files, then UserPromptSubmit,
which arms the waiter that holds the lock. Then the agent edits x into a
6 s failing test and a PostToolBatch hook runs. x was `running` at
revision 1 in every case.

| Case | Sequence after x runs | Result |
|---|---|---|
| A1 | silent Stop (EndTurn owes x), `stop --until-start`, 12 s, `squeal start` | silent while stopped. Wake 7.6 s after start: `FAIL [app] x.test.mjs > edit` |
| A2 | as A1 with ordinary `squeal stop` | silent while stopped. Wake 7.1 s after start |
| B | `stop --until-start`, then Stop | that Stop speaks "the daemon is stopped until `squeal start` … queued 1 test file". The turn stays `in-turn`. No wake in 40 s after start: the driver sent no second Stop |
| B2 | as B, then a second silent Stop (EndTurn owes x, `queued`) | silent while stopped. Wake 6.4 s after start |
| C (negative) | as A1, no `squeal start` | no wake in 40 s. x still `queued`, turn row still owes x, consumer kept |
| D (negative) | as A2, then x edited and z added with no hook, `squeal start` | no wake in 30 s. The FAIL came at the next prompt |

B is a driver artifact, not a loss. Under Claude Code, Stop news is
context that keeps the turn going (`harness/claude-code/hooks/stop.ts:6-27`),
so a later Stop follows. B2 is that sequence.

**Q5: waiter lock** (verified by experiment, read in source code). One lock
per consumer (`core/waiter-lock/waiter-lock.ts`). Each Stop arms a new
waiter, and in every case it lost the lock and exited 0 at once. The
earlier waiter kept polling and delivered, because it reads the turn row on
each poll (`harness/shared/waiter.ts:44`; `delivery.ts:442` polls every
250 ms). Neither `squeal stop` nor `squeal start` touches waiter locks or
consumers. On a fresh repository, the SessionStart waiter exited at once
because the store did not exist yet (`withContext` returns null). The
UserPromptSubmit waiter covered that.

**Q6: consumer expiry** (read in source code). Only a running daemon calls
`expireConsumers` (`core/daemon/lifecycle.ts:325-330`). It runs on the
daemon's first check, then every 60 s, and covers every worktree of the
repository. With no daemon in the repository, nothing expires. After
`squeal start`, the new daemon expires right away:

- **The 12 h rule** (`CONSUMER_EXPIRY_MS`) ignores the lock. A waiter's
  empty poll is not "heard from".
- **The 10 min rule** (`WAITERLESS_EXPIRY_MS`) skips a consumer whose lock
  a waiter holds (`core/delivery/expiry.ts:47-81`). A waiter that times out
  touches the consumer on its way out (`waiter.ts:52`), so the 10 minutes
  start then.

So a start more than 3540 s after the waiter armed finds no waiter. If more
than 10 minutes have also passed since that timeout, the new daemon expires
the consumer and its turn row. The next prompt registers again.

**Q7: generation ownership** (read in source code). The waiter lock path
hashes worktree, session and agent only. The turn row holds files, keys,
revision and `handoff`, with no daemon identity. The `registered` row's
`scanned` stamp feeds attribution only. A result written by any daemon at
the owed key is delivered. Only a key change, or the file leaving pending,
silences it.

**Pi and OpenCode** (read in source code, not probed). Both call the same
`waitIdle`, with `IDLE_WAIT_MS` 3,540,000 (`harness/pi/run.ts:94`,
`harness/opencode/bridge-turn.ts:103`). Neither reads the stop mark in the
waiter or in its own EndTurn path. Pi arms at each `agent_settled`
(`harness/pi/extension.ts`) and wakes with
`sendMessage(…, { triggerTurn: true })` (`extension.ts:175`). OpenCode arms
after `session.idle` and wakes with `promptAsync` (`harness/opencode/turns.ts`).
Each re-arms up to `WAKE_REARMS` 3 times, only when a wait ended early. The
OpenCode waiter runs in a detached bridge process. Pi's runs in a worker
thread. Both outlive a stop.

## Recommendation for Squeal

Parity for this case means an idle wake, not delayed delivery at the next
prompt. Stable wakes an idle agent once an owed file's result lands after an
explicit start, for both stop kinds and both orders, with no prompt. The
smallest discriminating checks, through shipping hooks:

1. **Positive:** A1 (held stop after the wait arms) and B2 (held stop
   before EndTurn). Each must wake once, with the FAIL, after
   `squeal start`, and say nothing before it.
2. **Negative, no start:** C. No wake, the owed row kept, the consumer kept.
3. **Negative, key moved:** D. No idle wake, and delivery at the next
   prompt.

Decision 16784 makes Rust run more misses at restart: z in D would run. It
does not change which files are owed. Decision 20370 lets a stopped hook
start a history-only process. That process must not take, expire or
trim the owed turn state differently from 0.1.812. Expiry stays a running
validator's job, after `squeal start`.

## Open questions

- Not probed: results that finished before the cancel; a cancelled file
  left unkeyed or blocked; expiry after a 3540 s waiter timeout; the Pi and
  OpenCode hosts. These are source-only answers above.
- Not determined: whether Pi's host fires `input` or `before_agent_start`
  for a `triggerTurn` follow-up. That is outside `src/`.

## Sources

- `squeal--v0.1.812` (`adaecd7552`), `src/core/delivery/turn.ts`,
  `delivery.ts`, `expiry.ts`, `src/harness/shared/waiter.ts`, `stop.ts`,
  `src/harness/claude-code/hooks/{waiter,stop}.ts`,
  `src/harness/pi/{run,extension}.ts`,
  `src/harness/opencode/{bridge-turn,turns}.ts`,
  `src/core/scheduler/{bootstrap,record-tier,tiers}.ts`,
  `src/core/store/repos/test-files.ts`, `src/core/daemon/lifecycle.ts`.
- 011 C9, 032 D15 (decisions 16784 and 20370), `status.md` 2026-12-21.
- Probe: the committed `plugins/claude-code` bundle at `squeal--v0.1.812`
  on one deleted Boat `default` sandbox. Driver and raw log kept in task
  scratch, not committed.
