# R6 early challenge: idle scope at withdrawal (032-405)

Source inspection at `b714250c8c0b79c45c08c4b8c0e15208467ee3ee`,
2026-12-21. **Early design challenge only. No candidate verdict or approval.**
The final reviewer must remain independent.

Verification performed:

```text
export GIT_NO_REPLACE_OBJECTS=1
git rev-parse HEAD
b714250c8c0b79c45c08c4b8c0e15208467ee3ee
git status --short
(empty before writing this report)
```

Read the R6 common rules and rows 394/398/404/405, [395](beta-5-r6-handover-early.md),
[401](../research/beta-5-r6-withdrawal.md), 032 D3/D15 and its amendment log,
011 C9, and the sources below. Stable means `git show squeal--v0.1.812:<path>`.
No product edits, installs, experiments, tests, live-store access, CI access
or benchmark. Runtime occurrence and frequency are **unverified**. This
report does not review the other workers' uncommitted implementations.

## F1. The actual guards narrow 401's lost-delivery claim

**Proven by source.** 401 F4 left its live guard untraced. A NULL observed
inside a stable Pending or History observation differs from a withdrawal
that tears an observation. Neither a read error nor a changed guard is a
committed trim.

| Route | Evidence and final fence | Consequence at withdrawal |
| --- | --- | --- |
| Fresh | `hook_read/owner/projection.rs:59` loads `durable::load`; `owner/durable.rs:69` compares every durable row's identity, key and revision to fresh Evidence. `context/proof.rs:39` and `test_news/proof.rs:186` also require matching keys. The outside confirmation and writer guard compare again. | Old fresh K cannot project durable NULL as K. Withdrawal between read and submission invalidates the guard. A genuine fresh unkeyed publication can still project NULL. |
| Pending live idle | `hook_read/mod.rs:260` inspects, then reads historical tests/status in one Main snapshot. `guard.rs:156` inspects again and compares the entire Evidence. The writer checks deadline, live handle, pin and Stop/test-news guards. | Protects movement during the attempt, but does not require the durable key to equal the inspection's file key. Stable NULL at both observations can pass. |
| Claimed live wake | `idle/wake.rs:10` chooses History while busy, Fresh otherwise; it replans under reservation and rechecks. | A wake suggested before withdrawal can disappear. The live path abandons that offer and defers; it deliberately does not commit this History read's trim. |
| Guarded history-only | `idle/history.rs:67,91` rechecks admission, probes History, wins cancellation before effects, and uses the guard in `Trim`. A candidate wake gets a second claimed read; a witnessed rekey there can trim. | Stable recorded NULL can trim K. Root absence and a stable history epoch are not proof that NULL was an Inventory decision. |
| Absent-service selection | `consumers/idle.rs:30` validates the original turn/generation, reads one bounded history snapshot, and returns Continue or Break. | **No effect.** Break asks for guarded admission and reobservation. A NULL hint cannot by itself lose debt. |

The key mismatch check in `stop_facts/files.rs:166` is explicitly
fresh-only. Pending uses the durable key (`:147`) and ORs the engine's
queued/running phase into queue facts (`:176`); it never obtains a verified
key from Inspect. `registration/evidence.rs:292,309` makes `fresh=false`
and `keyed=false` for an Inspect even if the engine is ready.

The immediate guard is substantial: `stop_facts/guard.rs:156` checks test
news, slots, edit proof, adjusted registration and header. Test news hashes
inventory and `states-marker.`/ledger inputs (`test_news/rows.rs:20`,
`test_news/proof.rs:249`). Settlement checks the exact prior idle scope and
permits only a subset for Trim (`settlement/turn.rs:345`). These fences
reject changed observations; they do not supply a reason for a NULL that
already existed when the observation began.

Existing controls, read but not run: `tests/hook_read/mod.rs::fresh_failure_and_withdrawal`,
`tests/service/idle/cuts.rs::completion_between_trim_read_and_write_invalidates_the_guard_and_wakes_next_poll`,
and `tests/service/idle/selection.rs::rekey_requests_immediate_trim_but_only_the_guarded_read_can_trim`.
They cover torn reads and hint/effect separation, not a held withdrawal window.

## F2. A stable withdrawal window still admits a destructive action

**Proven action path for the stated inputs; end-to-end interleaving unverified.**
`journal/batch.rs:39,68` withdraws on Revision before Inventory.
`results/inventory.rs:10` currently clears key and pending, preserving the
row. 404's proposed `(NULL,queued)` retains validation demand, but K still
does not match NULL. `WITHDRAW` demotes stored checks to stale/unknown.

Small cut: an existing idle turn owes `(file,K)`. Hold discovery or its
Inventory publication after withdrawal commits. No eligible delta exists.
Both Inspects see the same owner/evidence, and the Main row stays NULL
through the final guard. `stop/idle.rs:85` proposes removal because saved K
does not match NULL, even if engine phase or 404 supplies `queued`.
`service/hooks/drive/idle.rs:179,240` rechecks that proposed trim and submits
it at `:213`. The stable facts can pass both checks. A later Inventory at K
cannot restore that scope. Validation may still finish; ordinary delivery
may still owe its report. The loss is the original idle wake opportunity,
not necessarily the stored result or all future delivery.

This is a source-supported schedule, not a measured CLI failure.
`registration/drive.rs:80` handles Inspect before stepping/polling the
engine. It does not force discovery to finish first. A deterministic test
must keep the owner and durable cut stable across **both** Inspects, not
merely inject NULL between read and write, which correctly gets rejected.

History after stop/crash has the same ambiguity if retirement leaves
withdrawn rows before Inventory. The absent selector only requests a
real history observation. Once that observation sees stable NULL, its
existing fences can authorize the trim. Do not repair this by starting
validation or retaining a History slot to keep a stopped clone alive.

## F3. EndTurn is a separate loss, and not every end uses Pending

**Proven by source for the stated facts.** Plain ends choose Pending when
unready/refining/queued/running, History when history-only, and Fresh
otherwise (`service/hooks/drive/idle.rs:33,74`). They recheck, calculate the
scope, then guardedly commit `Write::End` at `:90-100`.

`squeal-hooks/src/stop/idle.rs:42` owes a file for a real pending check, a
**non-NULL keyed** queue, or plain-end undelivered news. With withdrawn
NULL, no stored pending check and no undelivered entry, it records no
file debt. Stable queued engine phases do not restore K. 404's NULL queue
alone does not restore it either (`squeal-states/src/states.rs:107`). The
same-revision End guard can commit an empty scope. This is different from
an End rejected because Inventory advanced during the read.

Do not extend this conclusion to every live Claude Stop. Fast's Pending
mode is its **precheck** only (`fast/observe.rs:39`); its effect path uses
Fresh. Missing-main grace only delays; it does not install debt. Explicit
RecordedStop and ordinary plain/history ends have their own guards. A
proven absent consumer's plain end does nothing by design (`idle.rs:55`).

Two controls prevent an intent-only repair from hiding a delivery bug:

- **Landed untold news:** a plain end can save `Saved::Key(None)` from
  `undelivered` while the durable row is withdrawn. That is an explicit
  NULL scope, not K and not a wildcard. It can select matching historical
  news while NULL and fails to match a later K publication. Test the
  actual stale-report contract; never relabel it as exact K evidence.
  A continued OpenCode end is pending-only and excludes untold-only debt.
- **Already armed, completed but untold:** B's `pending IS NOT NULL`
  writer predicate misses this file. Wake selection precedes trim
  (`stop/idle.rs:183`), but K fails to match NULL first. A result already
  in history can therefore lose its idle selection without any new run
  being owed. Queue preservation cannot cover that case.

## F4. A/B need takeover and publication provenance, not revision equality

**Proven design counterexamples; proposed implementations unverified.**
401's A holds all NULL rows in a marked root, including genuine unkeyed
rows outside a narrow withdrawal. B is narrower, but saves only keyed
positive intent. It misses the untold-only case above. Neither root stamp,
row revision nor `(NULL,queued)` distinguishes an incomplete Rust pass from
a TS-published genuinely unkeyed file at that same revision.

Schedule: Rust leaves a marker for K; TS takes over, publishes genuine NULL
at revision r, and stops; Rust history sees the old private marker; later
K returns. An indefinitely trusted marker bridges a genuine NULL decision
and can revive debt that normal trim would have removed. Binding only to
`dev.ledger.*` or a Rust registration does not detect TS, which does not
clear those private rows. Rust `registered_at` is not a unique ownership
token. Stable `daemon.ts:829` explicitly preserves existing registeredAt.

There **is** an existing distinguishing TS fact for a daemon takeover:

- Stable `daemon.ts:274` draws a fresh `randomUUID()` start token and
  `:811-849` records it in the registration transaction, before bootstrap.
- `store/repos/worktrees.ts:76-94` writes `daemon-token:<wt>` with token,
  start time and version. `setDaemon(null)` at `:135` retains that row and
  the last start/version. It survives the successor stopping.
- A marker could capture and compare this existing TS registration identity
  in the same snapshots as keys, including after stop, rather than compare
  only revision or wall clock. Equal clocks with a different token must
  invalidate it. Parse against the recorded start/version; do not treat a
  detached or malformed token as a valid owner. This is a proposed guard,
  not an implemented or tested complete repair.

That fact does **not** prove every publication. One-shot writes, imports
and peer effects need their own treatment. Existing states-marker triggers
cover all writers of `test_file_keys`/`known_states`, even an old writer
(`src/core/store/write-markers.ts:7-32`, frozen schema lines 419-438).
They can invalidate an observation across any write, but do not say
whether the write was Inventory, a claim or a late result. Using that
whole-root marker as a durable validity bound is conservative and may
discard the scope on harmless result or unrelated-file writes. No source
proof here closes those cases without loss.

Do not reuse 393's `serving` timestamp: its contract limits it to told-start
grace, explicitly outside ownership, stop guards and validation evidence.

## Smallest marker-free alternative and its limits

**Plausible bounded alternative, requiring focused proof.** For an already
armed waiter on a still-bound live owner, one successful Pending Facts
observation can decide **to defer ambiguous NULL removals**. It need not
invent a fourth durable key state. Keep the saved K unchanged and return
the existing bounded Pending delay; give NULL no matching, scheduling,
currency or wake authority. Re-select and observe again at the next safe
poll under the same generation, turn, policy and original deadline.

Apply this to the destructive trim decision, not globally to `Saved::matches`
or status. Preserve normal eligible-news-first selection. A stable
non-NULL K2 observed by the guarded decision must still remove K, even if
another file in that same observation is ambiguous NULL. Otherwise a
root-wide deferral can hide a witnessed K2 -> K return. Do not wait for
every file to key before delivering unrelated eligible news.

Pending cannot itself prove a genuinely unkeyed publication: Inspect
deliberately erases `keyed`. A later usable Fresh/published cut can settle
it; a failed Fresh must never be downgraded. If a valid NULL remains while
the engine is busy indefinitely, this alternative can retain debt until
the **original** timeout. That is a bounded semantic difference needing
D15 evidence, not proof of full parity.

This is only the smallest live trim repair. It cannot reconstruct K for a
new EndTurn that first sees NULL, distinguish stopped/crashed history's two
NULL meanings, or restore scope already trimmed. Those require a separate
guarded capture/publication design or a decision. A delayed EndTurn would
need its own bounded continuation before acknowledgement, within its
original budget; it cannot report success and recover the lost key later.
Neither a repeated blind read nor an admission/acceptance retry supplies
the missing fact. Universal NULL deferral changes stable's genuine-unkeyed
rule and is not a complete safe substitute for A/B.

## Discriminating tests for dispatch

Proposed only; none run here. Gate real transaction boundaries, keep a
no-withdrawal control, and inspect persisted idle scope as well as output.

1. **Live stable window versus torn read:** owe K; hold after Revision
   COMMIT before Inventory. Stable Inspects + guarded Poll must retain K
   and never wake at NULL. Pair withdrawal between observation and submit:
   reject the stale guard, no effect. Release Inventory at K, then result:
   one accepted wake; reject/lost output remains owed.
2. **End inside the same window:** plain and continued ends, pending K,
   never-keyed intent, and completed untold K separately. Assert exact saved
   scope, not merely a silent successful exit. Test whether a NULL-saved
   scope selects stale news before K publication; never mistake that for K.
3. **Mixed per-file decision:** one owed file NULL, another witnessed K2.
   Remove only the K2 debt; republish both at K. Only the first may recover
   its original debt. Include an unrelated owed result that can wake now.
4. **Stop/crash:** retire after withdrawal, with/without an accepted late
   result, no Inventory; absent hint must mutate nothing. Actual history
   admission recomputes. Both stop kinds, real history expiry and later
   explicit start: no validation while stopped or new waiter deadline.
5. **Result ordering:** late K at NULL is stale/unknown, no current claim
   or K wake; after fresh K publication its trusted result can be consumed.
   Also cover completed untold K with no pending intent, and quiet completion
   which normally trims so a later result cannot wake that finished debt.
6. **Publication shapes:** own full and narrow withdrawal, peer project
   invalidation, rollback/repeat, tentative dormant Inventory, genuine
   unmade NULL, delisting, and one ready file beside an unresolved file.
   Never clear all ambiguity merely because one Inventory transaction ran.
   An oversized/torn read refuses; no prefix can authorize an effect.
7. **Mixed TS takeover at r:** set A/B, register stable TS, publish genuine
   NULL at the same revision, stop TS, then publish K. Test tied start
   clocks with distinct tokens, missing/malformed token, old private stamp
   left intact and no live TS socket. Old marker cannot revive K debt.
8. **One-shot/peer:** a status-wait ask or sibling claim while NULL must
   not acquire K or duplicate recovered work. An accepted one-shot/result
   write between capture and action must invalidate the old read. Preserve
   a valid unrelated file's result and sibling validation. Token equality
   alone cannot certify this publication's provenance.
9. **Original turn:** new prompt, timeout, cancellation, history epoch or
   process replacement at each cut. No old-turn output, repeated vote,
   repeated Prepare after uncertainty, or renewal beyond original news/Seen
   bounds. Keep explicit saved NULL distinct from missing and legacy keys.

## Ownership and contract classification

| Seam | Existing owner and required allocation |
| --- | --- |
| Withdrawal SQL only | 404: `squeal-daemon/src/results/inventory.rs` and focused tests. Keep indexed full/narrow/peer scopes; do not make a NULL queue a claim. |
| Recovery and publication | 394: `registration/drive/claims.rs`, startup journal snapshot/retirement, `inventory/capture.rs`, engine startup helpers. Marker lifetime spanning `journal/batch.rs`, `journal/shared.rs` or ledger requires explicit parent allocation. |
| Waiter routing and budgets | 398: daemon `invocation/native/`, CLI `hook/provider.rs` Wait branch and the agreed additive Wait-only exchange seam. These do not own idle fact semantics. |
| Live/history trim and End facts | Parent must allocate `hook_read/{mod,guard,project}.rs` if exposing observation certainty, `stop_facts/files.rs`, `service/hooks/drive/idle{.rs,/history.rs,/wake.rs}`, `consumers/idle.rs` and their focused tests. A `squeal-hooks/src/stop/idle.rs` API change also needs explicit ownership. |

**D3:** a driver-only deferral and recheck use no new schema, key input,
stored encoding or runner-host wire. A strictly private meta witness used
only for idle scope, never keying, is outside the named key-feeding meta
families by source reading, but still needs a defined writer, cleanup and
mixed-reader contract. A new table/index/trigger is frozen-schema work.
Changing the existing states-marker triggers would also touch D3. Writing
a new object variant into TS's existing string/null idle `keys` is a stored
consumer compatibility change, not harmless private metadata. Private
daemon control is not the frozen runner-host protocol, but its consumers
still need exact agreement; this report authorizes no wire change.

**D15:** preserving genuine queued work is C4/C9 parity. Preserving an
already owed exact-key wake across a Rust-only withdrawal window restores
delivery intent. Extending debt through a proven unkeyed publication,
letting a prior K wake at NULL, or capturing a new unbound scope at EndTurn
changes lifecycle/provenance semantics and needs a decision. Decision
16784 grants no idle-key exception. Decision 20370 permits history access,
not validation or clone retention for the wait. Keep 394/404 validation
proof independent from 398 delivery proof.
