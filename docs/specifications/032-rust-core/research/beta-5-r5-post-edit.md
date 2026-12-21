# Beta.5 R5: owed news at the post-edit hook, 2026-12-21

Worker @1825.15 under @1825, brief `tasks/beta-5-r5.md` ("Post-edit delivery"). Base `150d0d479c`, `rust/` unchanged since `6f326fb8652b`. `GIT_NO_REPLACE_OBJECTS=1` throughout. No product edit. This note records the proof and why the brief's bounded readiness repair was not made.

## Verdict

The refusal is proven, and so is its cause. A `PostToolBatch` that follows a real edit refuses `Busy` in about 10 ms when a test flight is already running on the same adapter. The edit leaves the engine `Dirty`, and it stays `Dirty` until that flight ends, because the engine does no discovery on a busy adapter. So no fresh confirmed cut exists until the flight ends. A wait inside the 2 s hook budget can rescue only a flight that ends inside that window. The delay is required by the engine and the fresh-cut rule, not by the hook path. Under the brief ("If the delay is required, report evidence instead of editing") no repair was made.

## Proof

Reproduction: `rust/crates/squeal-daemon/tests/service/boundary/post_edit.rs`. It uses the live boundary fixture: real `node:test` files, a real scratch service, real file edits and `Service::dispatch`. Main is told x's `PASS -> FAIL`, then x recovers and settles. The recovery is owed. During the probe, temporary `eprintln!` lines sat at every refusal point on the Fresh path (`registration/drive.rs` dispatch, `drive/refresh.rs` each `refuse_comparison` caller with `#[track_caller]`, `hook_read/owner` `fresh`/`cut`, `boundary/ordinary.rs::news`) and on an engine readiness dump. They were reverted before commit.

| Case | Post-edit hook | Branch (probe) |
|---|---|---|
| No flight, edit y, hook at once | spoke `FAIL -> PASS` in 78–82 ms | Fresh dispatched `ready=true` or `ready=false pending=true running=false`. Not a comparison, so the driver waited for readiness (`registration/drive.rs:286-296`; `refuse_comparison` acts only on comparisons) and replied. |
| Slow z flight executing (edit of z), then edit y, hook at once | `Err(Busy)` in 7–11 ms | `drive.rs:263`: Fresh with `c.running` sets `flight_withdrawals`, so it is a comparison. Then `refresh.rs:66`: `poll_confirm_inputs` saw y on disk, so the comparison was refused. Another start hit `refresh.rs:39-40` (`!c.ready`), `pending=true state=Ready`. `hook_read/owner` `fresh` got `WouldBlock`, which `service/mod.rs:290` maps to `Refusal::Busy`. |
| Same, polls every 200 ms | 15–16 polls `Busy` (one `Unavailable`), then spoke once | `refresh.rs:39-40`, or `:30` (withdrawals moved), with `ready=false running=true executing=true pending=false`. Engine: `state=Dirty`, `deferred=false`, `reconciling=false`, `restart=false`, `held=false`, hosts healthy. Spoke at revision 5 about 3.2 s after the edit, when z's 3 s flight ended. |

Why `Dirty` lasts the whole flight: `squeal-engine/src/assembly/drive.rs:175-179`. For an active flight that is not an owned instance (`f.owned`) and not a Vitest `Batch` tier, `drive` returns before discovery. Only an unowned Vitest batch gets a separate listing ("No discovery on a busy adapter", `:181-196`). Only lanes (`beside:vitest`, `slow:`/`group:`) and routed batches get an owned instance (`run/launch.rs:74-90`). Edit, Turn and local Backlog tiers run on the shared host. In the benchmark, 200-file Backlog tiers and edit tiers ran almost all the time (research `beta-5-r4-stress.md` finding 3).

Votes: in the busy case, the refused hook paid nothing. The owed recovery was offered once, accepted once, and the next hook was silent.

## What a bounded wait could rescue

Committed sessions (both `2026-12-21-...-6f326fb8652b-default-AMD-EPYC*` folders, every `ref`, `wt-3` and `stress` leg). Each case is the first PostToolBatch after an edit's PreToolUse:

- Rust spoke on 0 of 19 post-edit hooks in every session (19 Rust sessions in all: 4 ref, 9 wt-3, 6 stress; 361 immediate hooks, not necessarily owed news). TS spoke on 3 of 19 in ref and wt-3, and on 1 to 3 of 19 in stress.
- When a later poll in the same step spoke, it started 1.2–1.4 s after the post-edit hook in Rust ref and wt-3 (up to 4.7 s), and 1.4–3.9 s in Rust stress. The figures for TS are 1.0–1.2 s (ref) and 2.4–12.8 s (stress). Those polls mostly carry the step's own news, not older owed news.
- The logs do not record flight state, so how long the blocking flight still had to run at each post-edit hook is unknown. The probe proves the mechanism, not the benchmark distribution.

A wait of at most about 1.5 s (the hook must keep time for projection, confirmation and output) would rescue only cases where the blocking flight ends within that window. It would also add up to that wait to every post-edit tool call while any shared-host flight runs, which in the stress cell is nearly every edit. That trade is not proven to help and has a visible agent-latency cost.

## Options outside this row (need a decision)

1. **Bounded hook-side wait** (this row's owner could implement it). After a comparison refusal, release the reservation and writer, keep the original pins, then retry Fresh until `deadline - reserve`. It only helps when a flight ends inside the window. Before landing, it needs a Boat measurement of the rescued fraction against the added hook latency.
2. **Discovery beside a busy Vitest adapter for every tier kind** (engine). Give Edit/Turn/Backlog flights the owned-listing treatment that Batch has. Readiness would then follow the edit's discovery, not the end of the flight. That is an engine/scheduling change, with memory and CPU for a second Vitest instance.
3. **Speak owed news settled before the edit from the last ready publication**, marked as pending (what TS does: `src/core/delivery/delivery.ts` reads stored states). This contradicts the rule at `registration/drive.rs:258-262` ("never a verdict from the last stored result") and needs a spec decision under 032 D15 and 011 C15.

## Limits

- The fixture uses `node:test`, not Vitest. The busy-adapter rule covers both: for Vitest, only `Batch` tiers and owned lanes avoid it.
- Line numbers are on the reverted source. The probe build shifted them by one.
- No Boat run, no benchmark, no CLI or shim run. That a refused hook prints nothing comes from the sessions (`code: 0`, `delivered: false`), not from a shim run here.
