# Golden status work lines (spec 032, row 032-19)

`work.jsonl` holds what the TypeScript renderers of text `status`'s work lines give for fixed inputs, and the daemon texts they share with the detail lines. `rust/crates/squeal-text` must reproduce every `output`: `cargo test -p squeal-text` reads it (`tests/work_golden.rs`). `status-work.test.ts` regenerates the file and fails on any difference. After a deliberate change, rewrite it:

```sh
pnpm exec tsx test/contracts/status-work/generate.ts --write
```

Line 1 is the header, `{"contract":"status-work","kinds"}`. Every other line is `{"kind","name","input","zone"?,"output"}`. A function that throws records `{"throws": String(error)}`. The Rust test fails on a kind it does not know.

## Inputs

- Each `input` holds the function's arguments by name, as plain JSON in the snapshot's shapes (`StatusSnapshot` with only the fields the lines read, `Standing`, `StatusHold`, `SlowSlotHolders`, `StatusFocused`). Numbers JSON has no form for are `{"$num":"NaN"}` and the like (`../status-text/case.ts`, `stringify`).
- `zone`, on a case whose text may read a local clock: `{"tz","offsets"}`. The case ran with `process.env.TZ` set to `tz`; `offsets` holds `[t, offset]` for every number of the input, `t` the date's time value and `offset` local time minus UTC in milliseconds as Node's local getters gave it. The Rust test answers the zone from that list and fails on any other instant; a case without `zone` fails on any clock read.
- The clock cases run in Europe/Warsaw around the 2026-10-25 fall-back change: `T` is 02:30 CEST, `T2` is 02:30 CET an hour later (`fixtures.ts`).

## Kinds

| Kind | TypeScript (`src/core/`) | Rust (`squeal_text::`) | Cases |
| --- | --- | --- | --- |
| `toISOString` | `Date.prototype.toISOString` | `squeal_zone::iso::iso_string` | 11 |
| `ageText`, `untilStartText`, `holdAcrossEditsText`, `lateHeartbeatDetail`, `startStoppedText` | `status/status-detail.ts` | `daemon::*` | 12, 1, 1, 3, 3 |
| `deathText`, `constant` (`DEATH_CAUSE`) | `status/died.ts` | `daemon::*` | 5, 1 |
| `stoppingState`, `stoppingNext`, `stoppingText`, `shortText` | `status/stopping.ts` | `daemon::*` | 3, 3, 2, 1 |
| `stopOf` | `presence/views.ts` | `daemon::stop_of` | 6 |
| `nextStep` | `status/next-step.ts` | `work::next_step::next_step` | 166: every standing, named and not |
| `batchText`, `remainderSeconds` | `status/next-step.ts` | `work::next_step::*` | 6, 5 |
| `stepText`, `stepCommand`, `reasonWords`, `fill`, `fromBase` | `status/next-step-text.ts` | `work::next_step_text::*` | 38, 11, 2, 8, 15 |
| `laneText`, `runText`, `waitedRunText`, `keptYieldText`, `noKeptYieldText`, `overrunText` | `status/tier-text.ts` | `work::tier_text::*` | 12, 6, 2, 4, 1, 21 |
| `slotHoldersText`, `slowSlotLines` | `status/slot-holders.ts` | `work::slot_holders::*` | 10, 11 |
| `onHoldText`, `holdLines` | `status/holds.ts` | `work::holds::*` | 9, 13 |
| `startText` | `status/outstanding-text.ts` | `work::outstanding::start_text` | 10 |
| `delaysLines` | `status/feed-late.ts` | `work::feed_late::delays_lines` | 8 |
| `noResultsText` | `delivery/header.ts` | `work::header::no_results_text` | 2 |
| `atText` | `status/test-frame.ts` | `work::test_frame::at_text` | 3 |
| `focusedLines` | `status/focused.ts` | `work::focused::focused_lines` | 34 |
| `phaseLines` | `status/phase-files.ts` | `work::phase_files::phase_lines` | 7 |
| `outstandingLines` | `status/outstanding-text.ts` | `work::outstanding::outstanding_lines` | 44 |

`rust/crates/squeal-text/NOTES.md`, "Work lines", maps each TypeScript branch to these cases.

## Files

- `generate.ts`: the generator; `daemon-cases.ts`, `step-cases.ts`, `standing-cases.ts`, `line-cases.ts`, `outstanding-cases.ts`: the cases by area; `fixtures.ts`: the holds, slots, yields, overruns and batches several kinds share.
