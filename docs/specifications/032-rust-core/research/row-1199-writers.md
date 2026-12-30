# 032-1199: Main writes between two inventories

`writer::Job` starts as `Unknown`. `NoObservations` preserves only the
shared-input chain. Both drop the verified file set of every worktree on a
write (`test_news/cache.rs`, `Epoch::successor`). `Effect::no_result` keeps
that set, not the cached message, consumer guard or `Durable` evidence.
The next ledger write still checks the connection, schema, shared stamp
and the exact key subset. An outside writer still breaks the chain.

Audit of production call sites under `rust/crates/squeal-daemon/src` at
`d496168dc6`. Cadence is what can trigger a write, not a measured frequency.
Only Main jobs count. Follow `declared` to the last wrapper: e.g. the slot
writer in `registration/drive/host_slots.rs` says `NoObservations` but
`host_wait.rs` ends **both** tick and stop with `settlement()`. Pool wait
refreshes every 10 s while visible. Neither refresh nor slot changes drop
verified files. Code, lint, coverage and surface jobs use other stores.

| Status only, now `no_result` | When | Write set |
| --- | --- | --- |
| `registration/analysis/commit/store.rs` | Commit report, including an update | `commit-reports:<id>`; a fresh snapshot reads this for display |
| `registration/drive/runner_notes.rs` | Per batch of runner remarks, including at stop | `notes.<id>` only, like `notes::add` |
| `journal/linked.rs` | Recovery of a linked-package notice | Clears a topic from `notes.<id>` |
| `registration/shared/take.rs` via `notes::remote` | Set or clear an incompatible import notice | `shared-refused:<id>` alone, not the import itself |

Earlier: registration touches **one** worktree. Machine, pool and summary
notes can accompany each remote group and touch no result. Unrecognized
metadata remains unknown. There is no general `meta` exemption.

| Still broad, including jobs that write no result row | Trigger and reason |
| --- | --- |
| `registration/drive/retries.rs` | Claim, gate, retire a retry; may recheck after 100 ms. Retry evidence is read by `test_news/evidence.rs`. |
| `registration/drive/checkpoint/{store,owed}.rs` | Open, finish, hand off or consume a checkpoint. Includes warmup evidence and restart selection proofs, not just status. |
| `registration/remote/store.rs` | Place or expire a held command. `command-hold:` is a registration witness (`context/confirmation.rs`). |
| `journal/mod.rs` `owe_look`, `hook_presence/legacy.rs` | Engine displacement and stop marker repair. Both gate freshness or presence. |
| `settlement/{turn,bundle}.rs` | Prompt, wait, Stop, leave or turn advance. Can end private evidence. Seen and view-only already have narrower effects. |
| `lifecycle/{departure,sides}.rs` | Session/agent end, expiry or first Stop. Removes private evidence or runs a caller's admission/cleanup. |
| `receipts/{mod,reports}.rs` | Per-hook synchronize, beside (parallel subagent calls), submit. Accept caller-supplied transactions, not a fixed write set. |
| `registration/shared/take.rs` | Begin, batches and finish of an import. Changes shared inputs, results or import provenance. |
| `journal/owed.rs`, `registration/drive/{claims,failed}.rs` | Handover, clearing running claims or runner failure. Can change pending keys and reclassify states. |
| `results/{legacy,upgrade}.rs` | Startup migrations. Copy or invalidate results. |

Private three-worktree Vitest trace before these changes: four edits each
learned one ignored build output. Three in-place rebuilds alternated with
three commits, each also finding one changed listing. All six unnumbered
passes withdrew all 40 keys. The commit report alone broke verification
before two of the rebuilds. No idle seven-second recurrence was established
in that local fixture. No inference about its frequency on remote runners.
