# Golden status text helpers (spec 032, row 032-17)

`text.jsonl` holds what the TypeScript text helpers every status renderer calls give for fixed inputs. `rust/crates/squeal-text` must reproduce every `output`: `cargo test -p squeal-text` reads it (`tests/golden.rs`), except the `groupId` lines, which `squeal-states` replays (`src/standing_groups.rs`, its `tests` module). `status-text.test.ts` regenerates the file and fails on any difference. After a deliberate change, rewrite it:

```sh
pnpm exec tsx test/contracts/status-text/generate.ts --write
```

Line 1 is the header, `{"contract":"status-text","kinds"}`. Every other line is `{"kind","name","input","zone"?,"output"}`. The Rust tests fail on a kind they do not know.

## Inputs

- Each `input` holds the function's arguments by name, as plain JSON in the snapshot's shapes (`StatusHeader`, `GroupTierState`, `RecordedFacts`, `RetryWait`, `CheckId`). A header holds only the fields the texts read.
- Strings keep lone surrogates, written `\udXXX` as `JSON.stringify` writes them; the Rust test decodes them as `squeal_json::JsString`.
- Numbers JSON has no form for, `NaN`, `Infinity`, `-Infinity` and `-0`, are written `{"$num":"NaN"}` (`case.ts`, `stringify`). The Rust test reads them back as those doubles, so `toFixed`, `Math.round` and `String(n)` are covered at their edges.
- `zone`, on a case whose text may read a local clock: `{"tz","offsets"}`. The case ran with `process.env.TZ` set to `tz`; `offsets` holds `[t, offset]` for each instant under a key `since`, `at`, `estimatedEnd` or `yieldsAt` in the input, `t` the date's time value (`TimeClip`), `offset` local time minus UTC in milliseconds as the local getters gave it. The Rust test answers the zone from that list and fails on any other instant; a case without `zone` fails on any clock read. So `cargo test` needs no process-wide `TZ`.
- Node applies a `TZ` change only on a main thread, so the drift test runs the generator as a child process, and the generator fails where a `TZ` change does not reach `Date`.

## Kinds

| Kind | TypeScript function | Rust | Cases |
| --- | --- | --- | --- |
| `plural` | `plural` (`src/core/text.ts`) | `words::plural` | 8: 0, 1, 2, a half, -1, -0, 1e21, NaN |
| `testFileText` | `testFileText` | `words::test_file_text` | 4: default project, a project, non-ASCII, lone surrogates |
| `cap` | `cap` | `words::cap` | 18: shorter, exact, cut, cut inside a surrogate pair, max below 3, max 0, lone surrogates, non-ASCII; review Wave 3 N2: max `NaN`, fractions (one whose end truncates to `-0`), `-0`, negatives, the infinities, past 2^53 |
| `durationText` | `durationText`, `Math.round` and `Math.floor` | `words::duration_text`, `duration_text_by` | 16: seconds, halves, minute edges, the floor bound, negative, a rounded `-0`, huge, NaN, Infinity |
| `shellWord` | `shellWord` | `words::shell_word` | 8: safe, space, quote, empty, every safe sign, `$`, non-ASCII, a lone surrogate |
| `listPaths` | `listPaths` | `words::list_paths` | 14: none, one, five, six, a smaller max; review Wave 3 N2: max `NaN`, a fraction, `-0`, 0, negatives within and past the start, a negative fraction, the infinities |
| `excludedProjectsText` | `excludedProjectsText` | `words::excluded_projects_text` | 8: none, names, patterns, both, quotes and surrogates |
| `excludedFilesText` | `excludedFilesText` | `words::excluded_files_text` | 7: none (`undefined`), one to five globs, non-ASCII |
| `timeText`, `clockText` | `timeText` (`text.ts`), `clockText` (`state/slow-text.ts`) | `zone::time_text`, `zone::clock_text` | 60 each: 15 instants in UTC, Europe/Warsaw, Asia/Kolkata, America/St_Johns (both 2026 Warsaw changes, the epoch, fractions, local mean time in 1900, the range's ends, past it, NaN, Infinity) |
| `utcTimeText` | `utcTimeText` | `zone::utc_time_text` | 15: the same instants |
| `formatCheck` | `formatCheck` (`state/check-name.ts`) | `check::format_check` | 7: each kind, with and without a project, a setup without a path, lone surrogates |
| `parseCheck` | `parseCheck` | `check::parse_check` | 16: empty, whitespace, each kind, bracket edges, trimming, `(global setup)` after spaces, lone surrogates |
| `slowTierText` | `slowTierText` (`state/slow-text.ts`) | `slow::slow_tier_text` | 36: every part of the line and every wait (see `NOTES.md`) |
| `slowAffectedText` | `slowAffectedText` | `slow::slow_affected_text` | 9 |
| `groupTierLines` | `groupTierLines` (`state/group-text.ts`) | `group::group_tier_lines` | 25: every moment, held groups and requests, waits, `only` |
| `slotWaitText`, `holdsText`, `followedGroupsText`, `groupWhenText`, `groupRunText`, `requestedOf` | the exported helpers of `slow-text.ts` and `group-text.ts` | `slow::*`, `group::*` | 28 |
| `loadText`, `loadPerCpuText` | `loadText`, `loadPerCpuText` (`retry/text.ts`) | `retry::load_text`, `load_per_cpu_text` | 23 and 21: `toFixed(2)` at halves (0.125, 1.005, 2.675, 9.995), carries (99.999), -0, -0.001, 1e-7, 1e20, 1e21, NaN, the infinities |
| `busyLoad`, `agoText`, `ranWhereText` | the same names | `retry::*` | 6, 12, 3: minute, hour and day edges, the future, NaN, Infinity |
| `waitsText` | `waitsText` | `retry::waits_text` | 11: every branch of the load gate |
| `holdText` | `holdText` | `retry::hold_text` | 25: every wait kind and every group lane, in Warsaw time |
| `recordedText` | `recordedText` | `retry::recorded_text` | 24: here, another worktree, remotes, containers, each retry outcome and reason, busy loads, quoted paths, no earlier pass |
| `constant` | `RECORDED_UNKNOWN_TEXT` | `retry::RECORDED_UNKNOWN_TEXT` | 1 |
| `groupId` | `groupId` (`status/standing-groups.ts`) | `squeal_states::standing_groups::group_id_in` | 12, in Warsaw time: two batch ends and two overrun bounds at 02:30 local across the fall-back change share a line; noon UTC on the days around it gives two lines |

## Left to later rows

- The renderers that call these helpers (`src/core/status/*`) are row 032-19's; `formatStatus` and the CLI are row 032-21's. They wire the production zone (`squeal_text::zone::Local`).
- The production zone against Node is not in this file: `squeal-zone`'s `tests/node.rs` and `squeal-text`'s `tests/zone.rs` start child processes under each `TZ` and compare both live.
