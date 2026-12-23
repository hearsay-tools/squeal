# R6 told-start evidence (032-387)

Researcher, 2026-12-21. Source only, at `da5c2d687b`, compared with
`squeal--v0.1.812` (`ace84ed8f3`). No build, test, probe, Boat, settings,
live state, provider or CI. The 379 reproduction was not repeated. Every
finding is **read in source code** unless tagged otherwise. Recommendations
are **inferred**.

The question: [379](beta-5-r6-stop-warning.md) found a real held-stop
warning hidden for up to 10 s by told-start grace. Rust never supplies the
evidence that ends that grace early. Which durable fact can end the grace,
and only after the told start was actually observed? The constraints are
0.1.357 B1, 011 C9, 032 D3 and D15, and
[the challenge](../reviews/beta-5-r6-stop-early.md).

## Answer

Use a **private witness, written by the engine owner at its first published
observation**. That is the moment a live hook would first call the root
alive. Store it as a Rust-private `dev.` meta row in the live `store.sqlite`.
The history reader reads it and gives it to `with_told_start` only. It
never feeds `since`, `Fresh`, the stop decision or JSON. A start that fails
or is retired before it is first observed writes no witness and keeps grace.
Two decisions are needed (below).

| # | Question | Answer |
|---|---|---|
| 1 | What does 0.1.812 accept as "start ended"? | A heartbeat at or after `startingSince`. TS writes the first heartbeat at registration, before policy load and before the scheduler runs. That is earlier than any Rust observation |
| 2 | Can an existing owner advance the told slot on observed liveness? | No. A hook-side advance needs a hook between SessionStart and the stop, which the 374/379 schedule does not have. A daemon-side slot write bypasses receipt and vote ownership |
| 3 | A private fact at retirement | Sound, but a killed clone loses it. A first-publication write by the same owner covers more and is otherwise the same |
| 4 | An authenticated stop-side fact | Rejected. It covers only stops that unregister an Active engine. A second stop replaces it. It also mixes start evidence into stop policy |
| 5 | The TS heartbeat columns | Rejected for this row. They change `Fresh`, can void an ordinary mark, change public `since` and claim recency, and are read by mixed TS. Exact parity needs a periodic heartbeat publisher, which is a separate lifecycle row |
| 6 | Existing durable facts | `registered_at`, the stop mark time and Active inventory are ruled out (challenge 1). `revisions.created_at` is sound but incomplete: a quiet restart writes no revision |
| 7 | Smallest safe design | A `dev.` witness row at first publication, read only for told grace. Owners, tests and decisions are below |

## Findings

**Q1. What TS accepts.** `withToldStart` keeps the live view when
`live.since >= startingSince` (`src/core/presence/views.ts:139-152`).
`since` is `lastHeartbeat(row)` (`presence/heartbeat.ts:76-79`).
`Daemon.start` opens the socket desk, then `#register` commits
`recordRegistration`, which sets `heartbeatAt: now()`
(`daemon/daemon.ts:513-528`, `presence/events.ts:69-100`). Only after that
do `loadPolicy`, `#capacity`, `#startTimers` and `#run` (scheduler and
baseline) run (`daemon.ts:531-548`). A failure there goes to `#startFailed`,
and its heartbeat stays in the row (`worktrees.ts:131-147` keeps it with
`COALESCE`). In TS, then, a start that fails after registration still ends
told grace.

The Rust step that matches TS registration is `ledger::register` in
`Journal::start` (`journal/mod.rs:82-91`). It commits before the snapshot
load, `WorktreeEngine::start`, `sync_shared` (`:92-130`), `configure` and
`Analysis::start` (`registration/mod.rs:192-197`). The first observation is
published at the end of the first loop pass (`registration/drive.rs:150-151`).
Until then `Engine::presence` answers "starting" with `StartMark::Start`
(`service/hooks/lifecycle.rs:12-23`).

Outcomes by schedule:

| Schedule | 0.1.812 | Rust, evidence = registration | Rust, evidence = first observation (recommended) |
|---|---|---|---|
| Observed, then stop inside 10 s | grace ends, stop told | ends | ends |
| Registered, fails before the first observation, then stop | ends (B1 still holds: the start is over) | ends | **kept** for the rest of 10 s, then stopped |
| Registered, stop retires it before the first observation | ends | ends | **kept**, then stopped |
| Fails before registration | kept | kept | kept |
| Observed, clone killed before retirement, then stop on Absent | ends | ends | ends (the witness committed at first publication) |

Using registration matches TS, but it is the fact the challenge rejected:
an Active handle with no observation must keep grace. Using the first
observation differs from TS in rows 2 and 3 only. In those rows Rust says
"starting" for at most the rest of the 10 s window, where TS already says
stopped. That direction shows more uncertainty, never false freshness. It
needs a D15 note. It is **decision 2**. How often Rust has a gap between
registration and the first observation was not measured.

**Q2. Advancing the told slot.** On a live hook with the root alive and a
prior `{startingSince}`, `already_told` returns true, so `live_change`
writes nothing (`squeal-hooks/src/header/changes.rs:37-65,97-117`). TS also
keeps `{startingSince}` (379 Q1). Three things rule out an advance:

- A hook-side silent patch needs a hook in the live phase. 374 has none.
- It would change consumer slot bytes that mixed TS reads.
- A daemon-side write from the engine to every consumer slot would bypass
  delivery ownership. The exact prior-mark patches and votes belong to
  delivery (`stop_facts/NOTES.md` step 3: "110 owns delivery, admission and
  the exact prior-mark patches"). A receipt in flight with
  `{startingSince}` as its prior would then lose its compare.

**Q3. A private fact at retirement.** `registry::retire` joins the engine
thread through `handle.retire` and replies with `failed` and `cleanupFailed`
only after `Owner::run` ends (`service/registry.rs:334-361`,
`registration/mod.rs:181-226`). `Owner::run` fences the Main writer in
`j.retire()` (`journal/mod.rs:289-295`). The CLI writes the stop mark only
after `native::stop` returns (`squeal-cli/src/lifecycle/stop.rs:52-62`,
`native.rs:486-495`). So any write the engine submits before that fence is
committed before the mark exists. A reader that sees the mark also sees
the witness.

What a retirement-only write misses: a clone killed (cgroup, OOM, SIGKILL)
after it was observed. The grace is then kept, which is today's delay. It
also misses `Draining` and `Quarantined` retirements, where the fence is
not proven. Writing at first publication keeps the same ordering, because
the later fence covers it, and adds the killed case. It costs one meta
upsert per engine start.

**Q4. A stop-side fact.** The stop could carry an observation time in the
Unregister reply and write it into the private `stop-<digest>.json`. But:

- `native::stop` returns `false` on Absent and writes no attribution
  (challenge 1). An engine that already retired by idle or session end
  gives nothing.
- A second, competing stop replaces the file by rename
  (`hook_presence/NOTES.md`, "Marks"). Carrying the fact forward needs a
  read-modify step under the flock.
- The shadow `daemon-stopped:<id>` row is read by TS and must not carry
  the fact.
- It changes the private Unregister reply. An older daemon gives no field.

It covers fewer cases than Q3 and couples start evidence to stop policy.

**Q5. TS heartbeat columns.** Each effect:

- `legacy.rs:52-61`: a socket plus a recent beat makes the root `Fresh`,
  which blocks launch, and `history.rs:120-125` refuses history.
- `hook_presence/mod.rs:89-96`: a beat newer than an ordinary mark opens
  it.
- `history.rs:126-128`: the beat becomes public `Down.since`, printed as
  "no daemon has validated since ..." (`header/daemon.rs:21-25`,
  `detail/block.rs:309-312`) and JSON `since` (`squeal-presence/src/view.rs:122-124`).
- TS reads the same columns: `lastHeartbeat`, `ps/work.ts:317`, and claim
  recency (`store/repos/test-files.ts:162`, with an interval).

A beat written only at the first observation would make `since` read "the
first observation", which is wrong. A correct `since` needs periodic writes,
which is the separate heartbeat publisher the challenge (section 2) defers.
One upside is worth recording for that row: a socket-less
`daemon_heartbeat_at` alone would also end grace for mixed TS hooks.

**Q6. Existing facts.**

- `registered_at` is rewritten at every `ledger::register`
  (`ledger/mod.rs:25-29`), before any observation.
- The `dev.ledger.<id>.stamp` rotates on the first pass but holds no time
  (`ledger/NOTES.md:36-43`).
- `revisions.created_at` is written only when the engine commits a revision
  (`ledger/revision.rs:113`), so it is after an observation. A no-op first
  pass writes none, so it cannot cover a quiet restart.

## Recommendation

**Writer.** The engine owner (`registration/drive.rs`, the first
`self.mail.publish` per incarnation). Capture the epoch at publication.
Submit one Main writer job keyed by the root id. It must not block the loop
on anything but its own submission. A rejected or ambiguous job writes no
witness: log it once and never replay. That loses only the early end of
grace. `j.retire()`'s existing fence orders it before any Unregister reply.
History slots, bind, Ping, stopped notices and idle cleanup never write it.
A start that fails or is retired before its first publication writes nothing.

**Encoding.** One row per worktree, overwritten by each incarnation's first
publication: `dev.ledger.<worktree id>.observed` =
`{"v":1,"registration":<incarnation>,"registered":<ms>,"observed":<ms>}`,
at most 4096 bytes. There is no schema, `user_version`, key-feeding family
or protocol change, so D3 is untouched. Never use the `observed.` prefix:
it is a key-feeding family (`frozen-store-and-keys.md` 1). Rust-private
`dev.` rows already ship in this store (`dev.ledger.<id>.stamp`,
`dev.consumer-*`). TS and Rust readers tolerate unknown meta keys. It is
still a new stored row that TS never writes, so it is **decision 1**.

**Reader.** In `hook_presence/legacy.rs`, read the row in the same snapshot
as the beat and the shadow mark. Keep it outside `State`, so that the
`LegacyChange` and `MainGuard` compares, the stop decision and `Fresh` do
not change. Treat a malformed row as absent for grace and report it on the
debug channel. Do not fail the history read. Pass `observed` to a
non-serialized `Down` field. In `Header::with_told_start`
(`changes.rs:69-85`), change one condition: grace ends when `since` **or**
`observed` is at or after `startingSince`. Grace length, the `Start` mark
rule, `already_told`, acknowledgement and eligibility do not change.

**Failure schedule.**

| Case | Result |
|---|---|
| No hook between SessionStart and the stop | ends, because the daemon wrote it |
| Failed start, Active with no observation, stop before the first observation | kept |
| Receipt in flight | slots untouched. A projection before the commit stays silent, and the next hook tells the stop |
| Competing stop | the witness is independent of mark files |
| Sibling | keyed by worktree id; a history-only clone writes none |
| Stale epoch or old clone | `observed < startingSince` is ignored |
| Replacement whose successor fails | the predecessor's *first* observation is before the told start, so kept |
| Equal milliseconds | `>=`, as TS. Reachable only for a concurrent start. Clock rollback stays the same residual as TS |
| Settings | changed settings start a new incarnation; opt-out has no engine |
| Crash before the commit | kept. After the commit: ends |
| Mixed TS hooks | unchanged, still the 10 s delay |
| Older Rust | no witness, so today's behaviour |

**Owners.** Two disjoint rows, or one row with two files:

- `squeal-daemon/src/registration/drive.rs` with a small writer helper in
  `ledger/`.
- `squeal-daemon/src/hook_presence/{legacy,history}.rs`, `squeal-presence`
  `Down`, and `squeal-hooks/src/header/changes.rs`.

**Tests.** All unverified, still to write:

1. Header unit: `observed >= start` ends grace, `observed < start` keeps it,
   and the JSON has no new field.
2. Presence: a witness newer than an ordinary mark does not open it, and
   `since` stays null.
3. Engine faults (existing `faults::Cut`): there is no witness at a failure
   in `Journal::start`, `configure` or `Analysis::start`, or before
   `Cut::Published`. There is exactly one witness after the first
   publication. It is committed before the Unregister reply.
4. Shipping regression (379): SessionStart spawns, first publication,
   `stop --until-start`, then a prompt about 2 s after SessionStart. The
   until-start header is told once. Repeat for ordinary stop and an owed
   failure. Controls: a never-observed start, then a stop, keeps grace; a
   replacement with a failing successor keeps grace; a sibling's witness
   does not count; the next prompt is silent.

**Decisions for the human.**

1. May Rust add this private `dev.` meta row to the live store?
2. Is the TS difference in Q1 rows 2 and 3 accepted? There Rust keeps "a
   daemon is starting" until 10 s for a start that ended before its first
   observation. The alternative is the registration fact, which the
   challenge rejects.

## Open questions

- How often Rust has a gap between registration and the first observation,
  and how long it is, at the 374 fixture and at scale. Not measured.
- Codex and Antigravity take the same Rust path. Not traced separately.
- Whether a later heartbeat-publisher row should replace this witness.

## Sources

- Rust `da5c2d687b`, under `rust/crates/`:
  - `squeal-daemon/src/hook_presence/{legacy.rs,mod.rs,history.rs,display.rs,NOTES.md}`
  - `squeal-daemon/src/service/{registry.rs,mod.rs,hooks/lifecycle.rs}`
  - `squeal-daemon/src/registration/{mod.rs,drive.rs,handle.rs}`
  - `squeal-daemon/src/journal/mod.rs`
  - `squeal-daemon/src/ledger/{mod.rs,revision.rs,NOTES.md}`
  - `squeal-daemon/src/context/{delivery.rs,mod.rs}`
  - `squeal-daemon/src/stop_facts/NOTES.md`
  - `squeal-hooks/src/header/{changes.rs,daemon.rs}`
  - `squeal-presence/src/view.rs`
  - `squeal-text/src/detail/block.rs`
  - `squeal-cli/src/lifecycle/{stop.rs,native.rs}`
- `squeal--v0.1.812`:
  - `src/core/presence/{views.ts,heartbeat.ts,events.ts}`
  - `src/core/daemon/daemon.ts`
  - `src/core/store/repos/{worktrees.ts,test-files.ts}`
  - `src/core/ps/work.ts`
- 011 C9 and its 0.1.357 B1 amendment; `011-core/reviews/0.1.357.md` B1;
  032 D3, D15; [379](beta-5-r6-stop-warning.md);
  [the challenge](../reviews/beta-5-r6-stop-early.md);
  [frozen store](frozen-store-and-keys.md) 1.
