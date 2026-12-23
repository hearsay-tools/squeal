# R6 idle decision during withdrawal (032-406)

**Verdict: committed loss of exact idle scope is proven on a reachable path.**
A real Revision withdrawal that commits `(NULL,NULL)` before Inventory lets
a fresh idle wait trim an owed `Key(K)`, and lets an EndTurn save `{}` or
`Key(NULL)`. Both commit. When K returns unchanged and its failure lands,
no idle wake comes. 404's `(NULL,queued)` does not prevent it. Stable
0.1.812 has the same trim rule but never commits that intermediate NULL on
an ordinary edit.

Examined: `77c3342ab2c63ec2f657da970c289bacff7fa15a`, the 404 overlay of
`d16a96d889` (its `KEYS` statement only), stable `squeal--v0.1.812`
(`adaecd7552`). Committed `plugins/claude-code/dist`,
`pnpm install --frozen-lockfile` (pnpm 12.15.0), Rust 1.100.1. One
disposable large Boat sandbox (`bx_q5gresvt`, 8 vCPU, BogoMIPS 8583.8),
12:52Z to 13:15Z on 2026-12-21, deleted. Each run set an isolated HOME,
XDG dirs and TMPDIR, canonical `SQUEAL_NODE` with its directory first on
`PATH`. Pairings: 26.13.0 primary with 22.19.0 peer, and the reverse. The
probe is the patch under [probes/idle-cut](probes/idle-cut/README.md). No
product, test, schema or settings change. No CI, benchmark or live state.

## Questions answered

| Question | Answer | Tag |
| --- | --- | --- |
| Committed loss of exact idle scope? | Yes, live wait and EndTurn, reachable with a valid config (F2, F3). | verified by experiment |
| Real withdrawal held after Revision COMMIT, across both Inspects | Two holds: a broken config (Inspects equal, every hook read refuses) and the natural Revision-to-Inventory gap (60 to 340 ms). | verified by experiment |
| Torn guard vs stable Pending | A withdrawal between read and submit is refused `Conflict`, no effect. A stable NULL across the fresh wait's whole read commits the trim. | verified by experiment |
| History admission, absent hint | Real guarded `history_idle` at a stopped root's withdrawn row commits the trim. The absent selector writes nothing. | verified by experiment (synthetic rows); read in source code |
| Plain, continued, Fast, prior debt, untold | Plain and continued ends lose; Fast refuses in the window; prior debt is trimmed; untold news is saved as `Key(NULL)` and lost. | verified by experiment |
| Scope and delivery after K returns | Scope stays trimmed. No idle wake. The next ordinary plain end owes K again. | verified by experiment |
| Mixed K2, genuine unmade NULL | Not cleanly produced. The trim rule treats NULL and K2 alike by source. | not determined, because (F6) |
| Injected vs reachable | Both lose. Injection keeps the engine at K; the reachable cut withdraws both. | verified by experiment |
| Stable 0.1.812 | Same trim rule. NULL keys only for unkeyable files and restart predecessor rows. | read in source code |
| 404 (parent ask) | Keeps `(NULL,queued)` only where durable `pending` was set; the trim still happens. | verified by experiment |

## F1. Holding the cut

**Broken config.** Writing `{` to `squeal.config.json` commits Revision 2,
withdraws every key to `(NULL,NULL)` and stops discovery. Inspect reports
`ready=false refining=true` with the flight back to `Queued`, and two
Inspects 200 ms apart compare equal (`Evidence: PartialEq`). Every hook
read is then refused `Unavailable`: the read loads policy from disk
(`context/external.rs:160`). So the poll, plain and continued EndTurns and
Claude Stop all refuse. Owed `Key(K)` survives. After the config is restored,
K returns and a re-armed wait wakes once (`r1`, both pairings). **No
committed loss here, but the fence is incidental to the broken file.** An
EndTurn refused there writes no idle at all (`r3`): later waits had no
scope. That is lost capture by refusal, not a committed trim.

**Natural gap.** A `.gitignore` comment or a new test file is a Revision
that `pending_withdrawal` cannot narrow, so `journal/batch.rs:58,80`
withdraws the whole root. The row stays `(NULL,NULL)` until Inventory:
60 to 200 ms with 3,000 extra files, 288 to 339 ms with 20,000 (`r4`).

## F2. Live wait: proven loss

Owed `Key(K)` on a failing flight, OpenCode, waiter parked (`r4`, all three triggers; base on both pairings, 404 overlay on 26.13.0
primary):

| ms | Durable row | Action | Saved scope |
| --- | --- | --- | --- |
| 44 to 129 | `(K,NULL)` | parked poll refused `Unavailable` | `Key(K)` |
| 81 to 327 | `(NULL,NULL)` | fresh wait armed: `pending(250)` | **none** |
| 150 to 340 | `(K,NULL)` | K returns unchanged | none |
| after | `(K,NULL)`, failure settled | 6 polls `pending(250)` | none, **no wake** |

Control `c0`, same steps without the edit: wake at K. A refused poll kills
its waiter; later polls on that wait id get `Conflict`. The client re-arms a
fresh wait after a miss (`shims/opencode/turns.mjs:116-147`, three re-arms
1 s apart). The fresh wait's first probe is a full Pending observation
(`drive/idle.rs:244`). It sees a stable NULL and `trimmed`
(`squeal-hooks/src/stop/idle.rs:85-94`) drops the file because `Saved::Key(K)`
does not match NULL. The guard passes because nothing moved during that read.

Reachability caveat: the probe re-arms at once. With the real 1 s delay,
this fixture's gap is too short. The hit needs a gap above about 1 s
(a larger repository, slower keying, a loaded host) or a wait first armed
inside it. The schedule is the same code path. Frequency is **not measured**.

## F3. EndTurn inside the gap: proven loss

| Case | Saved by the in-window end | After K returns and the result lands |
| --- | --- | --- |
| `r6` continued, failing flight, file passed before | `owed {}`, `new_test_files: true` | 4 polls pending, **no wake**; control wakes |
| `r5` plain or continued, flight, first-ever outcome | `owed {}`, `new_test_files: true` | wake, but only through the birth bound |
| `r7` plain, `y` untold pass-to-fail, `x` flight | `x` none, `y` **`Key(NULL)`** | first probe trims `y`; 3 polls pending, **no wake**; control wakes |
| `r5` plain, untold only, no flight | ends blocked past the gap; no hit | wake |
| `f1` Claude Stop (Fast), flight | refused `Unavailable` at `(NULL,NULL)` | saved K after return, wake |

`end_turn` (`stop/idle.rs:52`) owes a file for a pending check, a keyed
queue, or plain-end untold news. A NULL row with an engine flight is not
owed. Untold news is saved at its current NULL key. The guarded `Write::End`
replaces the earlier idle, so prior debt goes with it. `r6`'s next ordinary
plain end owes K again: the report can still reach the next boundary. The
loss is the idle wake.

## F4. Torn, injected and history paths

- **Torn (`t1`).** Withdrawal committed between the Pending read and the
  guarded Trim submit: `Err(Conflict)`, idle unchanged. The guard works.
  The loss in F2 is not a torn read.
- **Injected (`i1`).** Only the durable row set to `(NULL,NULL)`; Inspect
  still shows the flight at K. The next poll trims; restoring the row and
  landing the failure gives 6 pending polls, no wake. The Pending read
  never compares the durable key with the engine's (`keyed=false` on
  Inspect), so it cannot tell injection from a real withdrawal.
- **History (`h2`).** Synthetic stopped-root rows (existing journal tests
  show retirement keeps withdrawn keys, `tests/journal/revision.rs:488-497`),
  real guarded `history_idle`. At `(NULL,NULL)` and at `(NULL,queued)` the
  first observation commits `owed {}`. After K and a failure: four
  `continue(250ms)`, no wake. Control wakes on the second observation.
- **Absent hint.** `consumers/idle.rs` (206 lines) only reads under
  `writer::snapshot`; it returns Continue or Break. Not run.

## F5. 404 and explicit `Saved::Key(None)`

In this fixture an engine flight leaves durable `pending` NULL: the row
reads `(K,NULL)` while Inspect shows `Running`. Rust writes `running` only
for unsent claims (`registration/drive/claims.rs:24`) and clears it with
results (`journal/batch.rs:158`). So 404's `CASE` kept nothing in `r4` to
`r7`; every outcome matched the base. With an injected durable `running`
claim (`h1`), 404 did keep `(NULL,queued)` through the real `.gitignore`
withdrawal. The re-armed probe still trimmed `Key(K)` there, and no wake
followed. `trimmed` keeps a file only if queued **and** at its saved key.
`r7` is the explicit `Key(NULL)` case; it is lost the same way on both.
Not covered: a late result landing at `(NULL,queued)` and its new
pending classification before an EndTurn. The window was too short to
place one. That gap remains.

## F6. Not determined

- **Mixed K2 beside NULL (`m1`).** Re-keying `y` cancelled the shared flight
  and produced a stale-marked wake, so no clean per-file contrast. By
  source both trim: `Saved::matches` (`stop/idle.rs:25`) compares equality
  only. `cuts.rs::actual_rekey_after_trim_...` already pins K2.
- **Genuine unmade NULL.** No unmade key in this fixture
  (`inventory/capture.rs:89`, `createdByRun` inputs). By source a Pending
  read cannot tell it from a withdrawal NULL; `h2` shows the same NULL
  trims on the history route.

## Stable 0.1.812 (read in source code)

`trimmed` keeps `pending.has(f) && atKey(...)` (`src/core/delivery/turn.ts:291`).
`endTurn` owes keyed pending files and untold entries at their current key
(`:180-190`). These are the Rust rules. The difference is the store: stable's
ledger writes `file.key` from keying (`src/core/scheduler/ledger.ts:386-388,839-841`).
It writes NULL only for an unkeyable file or a restart predecessor row
kept `queued` (`keepPredecessorRows`, `:331-334`). An ordinary edit moves K
to K2 without a durable NULL in between. So F2 and F3 come from Rust's
pre-Inventory withdrawal. The restart window is analogous in both (by
source; not run on stable).

## Recommendation

1. Treat this as a Rust regression against stable for edits Rust cannot
   narrow. Owners per 405: `stop_facts/files.rs`, `service/hooks/drive/idle.rs`
   (live, history, End) and `squeal-hooks/src/stop/idle.rs`, allocated by
   the parent. 404 alone does not repair it.
2. The repair must cover **EndTurn** and a **freshly armed wait**, not only a
   parked waiter. 405's marker-free deferral handles the parked live trim.
   It does not stop an in-window End from replacing the scope with `{}` or
   `Key(NULL)` (`r6`, `r7`).
3. Use `r4`, `r6` and `r7` as regressions, with `c0`, `c1`, `t1` as controls.
   The live probes need a real Revision withdrawal. Injection (`i1`) proves
   the decision rule only. A deterministic version needs a test-only hold
   between Revision commit and Inventory. No such seam exists today.
4. Keep the broken-config refusal (F1) out of any proof of safety. It is
   policy loading, not a withdrawal guard.

## Open questions for the human

- Is losing the idle wake acceptable when the next ordinary boundary still
  reports? This decides whether F2 and F3 block R6 or go on the D15 list.
- May an EndTurn defer or keep a prior exact key while rows are withdrawn?
  That changes lifecycle semantics (405 D15 note).

## Sources

- Probe and logs: [probes/idle-cut/README.md](probes/idle-cut/README.md),
  `probes/idle-cut/idle-cut-probe.patch`. Raw output kept only in the
  sandbox, now deleted.
- Rust at `77c3342ab2`: `squeal-hooks/src/stop/idle.rs:25,42-56,73,85-94,190-192`;
  `squeal-daemon/src/service/hooks/drive/idle.rs:81,228-256`;
  `journal/batch.rs:58,74,80,158`; `results/inventory.rs:10-11`;
  `registration/drive/claims.rs:24`; `context/external.rs:160`;
  `consumers/idle.rs`; `rust/shims/opencode/turns.mjs:116-147`.
- 404: `d16a96d889:rust/crates/squeal-daemon/src/results/inventory.rs:10-15`.
- Stable `squeal--v0.1.812`: `src/core/delivery/turn.ts:180-190,209,262,281-291`;
  `src/core/scheduler/ledger.ts:331-334,386-388,839-841`.
- [405](../reviews/beta-5-r6-withdrawal-early.md) F1 to F4.
