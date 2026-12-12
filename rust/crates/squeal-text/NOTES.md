# squeal-text notes (spec 032, row 032-17)

The text helpers the status renderers call, ported from five TypeScript files, with the clock texts in an injected zone. Golden: `test/contracts/status-text/` (its README lists each kind, its function and its cases).

## Scope: each export a status renderer calls, with its callers

| TypeScript | Called by (`src/core/status/`) | Rust |
| --- | --- | --- |
| `plural` | checks, code-status, commit-lines, failures, focused, format-status, format-why, holds, import-lines, next-step-text, node-mismatch, outstanding-text, phase-files, slot-holders, status-detail, unknown-files | `words::plural` |
| `testFileText` | commit-lines, focused, outstanding-text, phase-files, unknown-files | `words::test_file_text` |
| `cap` | failures, unknown-files | `words::cap` |
| `timeText` | focused, holds, next-step, outstanding-text, standing-groups, tier-text | `zone::time_text` |
| `utcTimeText` | feed-late | `zone::utc_time_text` |
| `durationText` | slot-holders, status-detail, tier-text | `words::duration_text`, `duration_text_by` |
| `shellWord` | next-step, next-step-text | `words::shell_word` |
| `listPaths`, `PATHS_NAMED` | ignored-config | `words::list_paths`, `PATHS_NAMED` |
| `excludedProjectsText`, `excludedFilesText` | format-status | `words::*` |
| `formatCheck` | failures, focused, format-status, format-why, replaced-failures, why | `check::format_check` |
| `parseCheck` | why | `check::parse_check` |
| `slowTierText`, `slowAffectedText` | format-status | `slow::*` |
| `groupTierLines` | format-status | `group::group_tier_lines` |
| `recordedText`, `RECORDED_UNKNOWN_TEXT` | format-status, format-why | `retry::*` |
| `ranWhereText` | format-why | `retry::ran_where_text` |
| `loadPerCpuText` | failures, format-why-replaced | `retry::load_per_cpu_text` |
| `loadText` | next-step | `retry::load_text` |
| `holdText`, `waitsText` | outstanding-text | `retry::*` |

Also ported, because the above call them: `clockText`, `slotWaitText`, `sharedWaitText`, `pendingText`, `currentText`, `slowWaitText`, `holdsText`, `slowRunsWhen`, `capitalized` (`slow-text.ts`); `groupTierText`, `requestedOf`, `followedGroupsText`, `groupWhenText`, `groupRunText` (`group-text.ts`); `agoText`, `outcomeText`, `retryText`, `recordedWhereText`, `retryStateText`, `busyLoad` (`retry/text.ts`). The non-text functions `retry/text.ts` calls are pure and one line each, so they are ported here too: `loadAllows` (`retry/load.ts`), `loadRetryDue` and `LOAD_RETRY_WAIT_MS` (`retry/gate.ts`), and the constant `NO_EARLIER_PASS_TEXT` (`state/flaky.ts`).

Not ported, because no status renderer calls them: `capitalize`, `pathsReason` (`text.ts`); `retryStartText`, `loadRetryWhenText`, `loadRetryNoteText`, `IN_TURN_TEXT` (`retry/text.ts`, for `squeal retry` and the daemon).

## Decisions

- **Typed views, not raw values.** The renderers take small views (`views.rs`, `retry_views.rs`) decoded once from the snapshot's `squeal_json` values. A field of the wrong type, `null` where TypeScript's type is optional but not nullable, or an unknown enum text fails the decode (`decode.rs`); a missing optional field is `None`. Why: each helper branches on several optional fields, and TypeScript's types already name them; one decoder per shape is where a wrong type is caught, so the texts need no fallback per field. Row 032-19 follows this: a renderer decodes its section's view, then formats. Views hold only the fields their texts read, so `TierHeader` is a subset of `StatusHeader`.
- **Values keep their JavaScript type.** Text is `JsString` in and out; numbers are `f64` and print through `squeal_json::number` (`String(n)`), so `null` revisions print `null` and `NaN` prints `NaN` where TypeScript's template would. `Math.round`, `Math.max`, `Math.min` follow JavaScript at `NaN` and `-0` (`js.rs`); `toFixed` rounds ties up on the double's exact value (`js::to_fixed`).
- **The zone.** `zone::Zone` answers an instant's offset; `Local` asks `localtime_r` (after one `tzset`), `Offset` and `UTC` are fixed. A clock text reads the zone only for a valid date. `localtime_r` failing (out of `time_t`'s range) reads UTC; within ±8.64e15 ms it does not fail on glibc. `tests/zone.rs` compares `Local` with Node in child processes under `UTC`, `Europe/Warsaw`, `Asia/Kolkata`, `America/St_Johns`, an unknown name and an empty `TZ` at 16 instants, including both 2026 changes of Warsaw and St. John's, local mean time in 1900 (offsets with seconds) and the range's ends: all agree. An unknown name and an empty `TZ` read UTC in both. It needs `node` on `PATH` (or `SQUEAL_NODE`); GitHub's Ubuntu and macOS images have it.
- **`standing_groups.rs`'s `time_text`** moved onto `squeal_text::zone::time_text` with `Local` (agreed with the coordinator, a new `squeal-text` dependency of `squeal-states`). `group_id_in(s, zone)` takes the zone; `group_id(s)` is it with `Local`. Before, Rust grouped in UTC, which splits two standings TypeScript shows in one line across a fall-back change and joins two it splits. Its test replays the golden's `groupId` cases in Warsaw time and shows UTC grouping them the other way.
- **`capitalized`** maps an ASCII first unit only. Every caller passes a text that starts with `Squeal`, `Stop` or a lower-case ASCII word; JavaScript's full `toUpperCase` of a non-ASCII first character is not reachable.
- **Unreachable fallbacks are ported as JavaScript would print them**, never as a panic: `filesText` and `afterText` of an empty list, `outcomeText("pending")`. No caller reaches them (the line says why at each).

## Branches and their golden cases

Every branch of the ported functions has a golden case, by name in `text.jsonl`, except where noted.

- `text.ts`: `plural` 1 and not; `cap` kept and cut (a negative `slice` end below max 3); `durationText` under a minute, whole minutes, minutes and seconds, `round` and `floor`; `shellWord` bare and quoted; `listPaths` within and past `max`; `excludedProjectsText` names, patterns, both, one or several of each; `excludedFilesText` none, one, several, past three.
- `check-name.ts`: `formatCheck` each kind with and without a project and a setup without a path; `parseCheck` empty, a project prefix taken and not taken (no space, nothing after, a second `]`), setup, file-level with and without the suffix, a test.
- `slow-text.ts`: `slotWaitText` each why; `slotHeld` no slot, all live others, one self, one stale, partly held, no permits; `waitingFor` each wait, a held slot, a slot with and without why; `pendingText` no activity, waiting (late and not), running one and several, no earlier run, pending equal to and above the paths, an empty `paths`; `currentText` one revision, a range, `null`; `slowTierText` no tier, none listed, each part, all current, more current than listed; `stopText` Stop waits, none not run, none pending, both; `holdsText` none, 0, 1, 1.5, 2, -1, NaN; `slowAffectedText` none, zero, unnamed, named in part, named all (one, two, three), an empty list. `filesText` of one path is not reachable (it is called with two or more); `listed` of none is not reachable (no names means no `named` text).
- `group-text.ts`: `groupTierLines` with and without `only`, late; `groupTierText` closed, each part; `groupPendingText` running or waiting, held with requests, the rest waiting for a commit or a run, `pendingOutside` naming all or not; `groupWords` each wait, slot with and without why; `afterText` one and several; `groupDoes` each of its four runs, with Stop; `requestedDoes` each of its four forms, all and some requested; `groupWhenText` each moment, with and without a quiet bound and `after`; `groupRunText` running, waiting, not run, requested, one file.
- `retry/text.ts`: `loadText` one CPU, several, not known; `waitsText` environment, load not known, below the CPUs, no gate, a gate never closed, due, under the bound with files apart and together; `holdText` each wait kind; `groupHoldText` no lane at commit, manual and another moment, running, waiting for each; `recordedText` with and without a retry, fresh or not; `recordedWhereText` here, another root, another id, no time, a remote, a container; `outcomeText` each outcome; `agoText` each unit and its edges, the future; `busyLoad` null, under one, one, NaN; `loadRetryText` not busy, busy, after the fresh lead.
