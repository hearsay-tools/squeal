# R6 withdrawal and validation intent (032-401)

Source only, at `b28ca671e54028117f7272e648e2db56f3568ea2`, 2026-12-21.
Stable comparisons use `git show squeal--v0.1.812:<path>`. 394 work in
progress was **not** read; the `(K,queued) -> (NULL,NULL) -> (K,running)`
observation is the brief's input. No experiment, Boat, build or live read.
Every finding is `read in source code` unless tagged otherwise.

## Answers

| Question | Answer | Tag |
| --- | --- | --- |
| Where is intent lost? | Every key withdrawal clears `pending` with the key, in the Revision transaction | read in source |
| Why at every restart? | The first pass rotates the ledger stamp; with no index the withdrawal is whole-root | read in source |
| Is `(NULL,queued)` a legal intent encoding? | Yes. Stable writes exactly that for predecessor work (011-491) | read in source |
| Does `(NULL,queued)` save the waiter? | No. Trim needs the saved key to match; NULL never matches K | read in source |
| Can a reader tell withdrawal NULL from genuine unkeyed NULL? | Not completely today. Two partial markers exist | read in source |
| Is the window a stable behaviour? | No for keyed starts; stable keys in the handover commit | inferred from source |
| EndTurn inside the window | Owes nothing for a queued file, in both Rust and stable rules | read in source |

## Findings

**F1. The withdrawal erases intent and claims.** `squeal-daemon/src/journal/batch.rs:41`
sets `revoke` for a non-no-op ledger pass or `pending_pass_changed()`
(listing move, watch loss, quiet `force_withdrawal`; `squeal-engine/src/assembly/writer.rs:48-52`).
Lines 68-82 then run `results::invalidate_files` when `pending_withdrawal()`
narrows, else `results::invalidate(tx, id, None)` for the whole root.
`pending_withdrawal` (`writer.rs:56-111`) returns None without a fresh index,
on `restart`, held, tentative, lost, forced, moved, touched or listing-read
impacts, or above a quarter of the inventory. Both paths use `KEYS`
(`results/inventory.rs:10`): `SET key=NULL,pending=NULL`. Peer invalidation
(`Invalidation::project`, called from `journal/shared.rs:42-53`) uses it too.
A live `running` claim is cleared as well. Rust writes `pending='queued'`
nowhere in daemon source (grep at HEAD). `inventory/capture.rs:103,113-118`
writes `pending=None` except for a live exact-key claim. `claims::clear`
(`registration/drive/claims.rs:62-74`) sets retirement's `running` to NULL.

**F2. Every restart withdraws the whole root.** `ledger/NOTES.md`: "The
first pass ... rotates the stamp and deletes `exact`". The engine has no
index before the first Inventory, so `pending_withdrawal` is None and the
first Revision runs `invalidate(.., None)`. That matches the observed
`(K,queued) -> (NULL,NULL)` before Inventory. An unrelated edit takes the
same route whenever narrowing fails.

**F3. Stable already encodes intent as `(NULL,queued)`.** 0.1.812
`scheduler/ledger.ts:195-206,322-342`: rows a predecessor left `queued` or
`running` are written `{key: null, pending: "queued"}` at the predecessor's
**revision**, "no claim, 001-205", "through any number of starts that key
nothing", until the baseline's `handover` (`handover.ts:55-90`) consumes
them. Handover uses `pending` and `revision`, never the old key. TS claim
readers join on `key` (`store/repos/test-files.ts:131-150`), so a NULL row
is never a claim or a sharer. `releaseRunning` (line 127-130) turns
`running` into `queued` at stop. Only `deferredStart` keeps such rows
(`bootstrap.ts:436-446`). An ordinary keyed start hands over inside the
baseline and commits fresh keys (`bootstrap.ts:270-296`). Inferred: stable
commits no NULL-key window on a keyed restart or an edit.

**F4. The waiter trims during the window.** `squeal-hooks/src/stop/idle.rs:85-95`
keeps an owed file only if `(pending_check || queued) && saved.matches(file)`.
`Saved::Key(K)` matches only an observed `Some(Some(K))`. The observed key is
the durable row: live (`stop_facts/files.rs:147`) and history-only
(`consumers/idle.rs:88,155-158`). `WITHDRAW` (`results/inventory.rs:13-18`)
sets validity to stale or unknown, never `pending`, so `pending_check` is
false. A poll inside the window trims the file. A later K result cannot
wake it. Stable's `trimmed` (`delivery/turn.ts:262-300`) has the same rule
but, per F3, no keyed window to observe. This is a Rust-only loss on any
whole-root withdrawal, not only stop.

**F5. EndTurn inside the window.** `end_turn` (`idle.rs:42-62`) owes a
queued file only with `key.is_some()`; stable `endTurn` (`turn.ts:180-205`)
requires `k.key !== null`. An EndTurn between Revision and Inventory owes
nothing for queued work. The live row's `queued` can come from the engine
phase (`stop_facts/files.rs:176-177`), but the key cannot.

**F6. Existing durable evidence is partial.** `dev.ledger.<id>.exact` is
deleted on every stamp rotation and rewritten by Inventory
(`ledger/evidence.rs:65`). A `pending_pass_changed` withdrawal with a no-op
ledger pass does not rotate the stamp, so `exact` can survive a withdrawal.
`dev.inventory.withdrawn.<id>` (`journal/shared.rs:42-77`) is written only by
peer invalidation, cleared by this root's next Inventory, and drives
`check_shared`'s restore (`journal/mod.rs:265-283`). Neither covers every
`KEYS` call. `test_file_keys.revision` does not help: `KEYS` leaves it, and a
genuinely unkeyed file published at the same revision looks identical.

**F7. Late results classify against NULL.** `pending()` orders Revision,
then Inventory, then Results (`writer.rs:36-45`). A result can commit while
keys are withdrawn if no Inventory is staged yet (inferred). The batch's
claim clear needs `key=?` (`batch.rs:157-166`), so it does not match, and
`results::apply` classifies against NULL (`inventory.rs:49-50`). This fence
must stay: no wake and no current until Inventory re-proves K.

## Recommendation

Two separate mechanisms. Neither may make a NULL row current, a claim, or
a wake.

1. **Intent (394).** In `KEYS`, keep intent: `key=NULL,
   pending=CASE WHEN pending IS NULL THEN NULL ELSE 'queued' END`. Do the
   same in `claims::clear`. Never write `(NULL,running)`; TS never does.
   Same transaction as the ledger apply and `WITHDRAW`, so a crash between
   Revision and Inventory keeps it. Seed restored intent (file, revision)
   into the engine at startup with ledger and results in one snapshot.
   Inventory capture writes `queued` for every file the engine still owes,
   at the predecessor's revision until consumed (stable keeps it, F3), and
   never drops intent it has not decided. Decide at the new key: a trusted
   hit discharges it; an eligible miss stays `queued`; delisted, blocked or
   genuinely unkeyed drops it. A result batch does not clear NULL intent;
   the next Inventory or lookup does, so a completed run wins by lookup.
2. **Waiter scope (398, with a writer owner).** Prefer candidate B below,
   the per-file prior-key marker, over a root marker alone (candidate A).
   B is the only one that gives EndTurn a key to record. A NULL key under
   a valid marker is a fourth key state, unknown: hold, neither trim nor
   wake. Without a marker, NULL is inventory-published: trim as now. A
   witnessed K2 still trims permanently, so K -> K2 -> K cannot revive the
   debt.

`(NULL,queued)` alone is intent only. It carries no key, so it cannot keep
a K scope and must not make a waiter wake.

### Candidate A: one root marker

Set one Rust-private meta row in the same transaction as **every** `KEYS`
call (own Revision, narrow files, peer project). Clear it only in the
Inventory transaction that republishes keys on the stable branch
(`batch.rs:111-119`). Read it in the same snapshot as the keys. Do not
reuse `dev.inventory.withdrawn.<id>` without proving that `check_shared`
does not reconcile on its own withdrawals.

### Candidate B: per-file prior-key marker, idle scope only

Set it in the `KEYS` transaction, only for a file whose row had a non-NULL
key **and** positive intent (`pending IS NOT NULL`). Record `(file, K, row
revision)`. Use one `INSERT ... SELECT` from `test_file_keys` on the
`worktree_id` prefix. Insert only if absent, so a second withdrawal keeps
the first proven K and never records NULL. Inventory deletes a file's
marker in its own transaction when it publishes a usable key, delists the
file, or proves it genuinely unkeyed (`key.unmade` non-empty, non-tentative,
`capture.rs:91-95`). A tentative Inventory keeps the marker of an
`unresolved_dormant` file. The marker is read only by the idle trim and
EndTurn. It never feeds status, `current`, lookup, claims, the late-result
classification (F7) or the TS-visible rows.

EndTurn inside the window: a file with intent and a valid marker is owed as
`Conditional(K)`, not a wildcard. It holds while the row is NULL and the
marker stands. It matches only when an Inventory publishes K again; then
only a K result can wake it. K2, delisting or a proven unkeyed NULL trims
it. A row without a marker (never keyed, or a predecessor's `(NULL,queued)`)
is intent only: owed to 394's validation, never to the waiter at any key.

| Aspect | A: root marker | B: per-file prior K |
| --- | --- | --- |
| EndTurn in window | No K to record; needs open question 1 | Records `Conditional(K)` for proven prior work only |
| Never-keyed intent | Held like any NULL | Not recorded; intent only |
| Narrow withdrawal | Holds every NULL file, also genuine ones not withdrawn | Exact files |
| Dormant start (`capture.rs:91-92`) | Inventory clears it, so a still-unresolved file trims wrongly unless tentative Inventory keeps the root marker | Kept per unresolved file; cleared when keyed |
| Peer re-withdrawal | Set again; harmless | First K kept, insert-if-absent |
| Already-landed untold news in window | Held (trim needs `pending` or `queued`, `idle.rs:88`) | Lost unless the file also had intent; inferred narrow |
| Stale after TS takeover | TS never clears `dev.*`; every NULL file held until a Rust Inventory | Same, per marked file; a TS-published genuine NULL is held, and a later K would wake |
| Write cost | One row per withdrawal | One row per file with keyed intent per withdrawal; every restart for queued files |
| Cleanup cost | One delete per Inventory | Prefix range delete per Inventory, linear in markers |

Hybrid if the parent wants the untold-news case too: B for intent files,
plus A as the "Inventory owed" flag that holds other NULL rows. Cost stays
bounded by queued work plus one row.

Stale-marker guard (both candidates; not determined here). Rust-private
meta cannot see a TS takeover that republishes at the same revision with an
unchanged stamp, and TS never clears `dev.*`. Option: bind the marker to the
Rust registration that wrote it (`ledger::register`) and treat it as void
once a non-Rust owner has written the root's rows. Finding a durable,
D3-free signal for that is open question 5.

## Transaction boundaries and controls

| Commit | Writes | Crash after it must leave |
| --- | --- | --- |
| Revision | ledger, `KEYS` (intent kept), `WITHDRAW`, marker set | `(NULL,queued)`, marker, debt intact |
| Inventory | keys + engine-owed `queued`, marker cleared | `(K,queued)` or `(K2,queued)` or dropped by decision |
| Claim | `(K,queued) -> (K,running)` | as today |
| Result | clear `running` at K, apply | hit at K discharges at next lookup |

Discriminating controls, each paired with a no-withdrawal control:

1. Restart, no edit: read rows after Revision COMMIT and before Inventory.
   Require `(NULL,queued)` and the marker. Then exactly one run after start.
2. Same gate, kill the process, restart twice (one dormant start). Debt
   survives both; one run.
3. Arm a waiter; poll inside the gate. Require no trim and no wake; after
   Inventory at K, one wake on the K result.
4. Withdrawal by an unrelated edit and by a peer's project growth, same as 3.
5. Genuine unmade input published NULL (marker clear): trim. Delisted: trim.
6. Witnessed K -> K2 (poll between Inventories) -> K: trimmed, no wake.
7. Late K result committing inside the window: stale, no wake, no current.
8. EndTurn inside the window: with B, owed `Conditional(K)`; K republished
   then K result wakes once; K2 trims; never-keyed intent is not owed.
9. Mixed TS predecessor reading `(NULL,queued)`: handover, no claim.
10. Stale marker: set it, let a TS owner republish a genuine NULL, then K.
    Require no wake from the old marker once the guard of open question 5
    exists; until then this control documents the gap.
11. Dormant start: unresolved file keeps its B marker through a tentative
    Inventory; a later wake keys K and only then can it match.

## Open questions

1. **EndTurn inside the window: a contract decision.** Options: owe nothing
   (current Rust rule; delivery lost vs stable), owe the file unbound and
   bind it to the first key the next Inventory publishes at the same ledger
   revision (trim if the revision moved), or have EndTurn wait for Inventory.
   An unnumbered environment drift can change the key at the same revision,
   so binding is not exact. Candidate B removes the need for binding when
   a proven prior K exists; it leaves never-keyed intent unowed by design.
2. Whether a private `dev.*` meta key is inside D3's "meta families that feed
   keys". It feeds no key, and `dev.ledger.*` and `dev.inventory.*` already
   exist, so inferred: outside D3. Parent confirms.
3. The marker's writer spans `results/inventory.rs`, `journal/batch.rs` and
   `journal/shared.rs`; the readers are `stop_facts/files.rs`,
   `consumers/idle.rs` and `squeal-hooks/src/stop/idle.rs`. The parent assigns.
4. Not traced: whether the trim guard (`hook_read`) already refuses a trim
   while Inventory is pending in live mode. F4 assumes it does not.
5. A durable signal that a TS owner has rewritten the root's rows since a
   Rust marker was set, without a D3 change. Not determined: TS writes no
   `dev.*` key, and `test_file_keys.revision` can repeat.
6. Candidate B's EndTurn rule changes the idle contract: Rust would owe a
   file that stable's `endTurn` (`turn.ts:189`) would not, because stable
   has no window. That is parity restoration, but the parent records it.

## Sources

- `rust/crates/squeal-daemon/src/journal/{batch.rs,mod.rs,shared.rs}`,
  `results/inventory.rs`, `inventory/{capture.rs,mod.rs}`,
  `registration/drive/claims.rs`, `ledger/{mod.rs,NOTES.md}`,
  `consumers/idle.rs`, `stop_facts/files.rs`, `service/hooks/drive/idle.rs`.
- `rust/crates/squeal-engine/src/assembly/{writer.rs,NOTES.md}`.
- `rust/crates/squeal-hooks/src/stop/idle.rs`.
- 0.1.812: `src/core/scheduler/{ledger.ts,bootstrap.ts,handover.ts}`,
  `src/core/store/repos/test-files.ts`, `src/core/delivery/turn.ts`.
- [395](../reviews/beta-5-r6-handover-early.md), `tasks/beta-5-r6.md` 394/398.
