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

- **Typed views, not raw values.** The renderers take small views (`views.rs`, `retry_views.rs`) decoded once from the snapshot's `squeal_json` values. A field of the wrong type, `null` where TypeScript's type is optional but not nullable, a text outside an enum's TypeScript domain (every enum the views read, `SlotHolder.kind` and the daemon's `state` included) or `false` where TypeScript's type is the literal `true` (`self`, `pausesOnly`, `noEarlierPass`) fails the decode (`decode.rs`, `tests/decode.rs`); a missing optional field is `None`. Why: each helper branches on several optional fields, and TypeScript's types already name them; one decoder per shape is where a wrong type is caught, so the texts need no fallback per field. Row 032-19 follows this: a renderer decodes its section's view, then formats. Views hold only the fields their texts read, so `TierHeader` is a subset of `StatusHeader`.
- **Values keep their JavaScript type.** Text is `JsString` in and out; numbers are `f64` and print through `squeal_json::number` (`String(n)`), so `null` revisions print `null` and `NaN` prints `NaN` where TypeScript's template would. `Math.round`, `Math.max`, `Math.min` follow JavaScript at `NaN` and `-0` (`js.rs`); `toFixed` rounds ties up on the double's exact value (`js::to_fixed`).
- **The zone** is `squeal-zone`'s (review Wave 3 B3, N1): `Zone`, `Offset`, `UTC`, `Local` and `time_value` are re-exported from `zone.rs`, which keeps only the clock texts. `Local` resolves `TZ` as ICU does for Node, POSIX rules included, and reads the host's TZif files (`squeal-zone/NOTES.md`). A clock text reads the zone only for a valid date. `tests/zone.rs` compares the texts with Node in child processes under the six named zones of the brief, the review's POSIX rules, `:Europe/Warsaw`, `EST5EDT`, `posix/` and `right/Europe/Warsaw`, `UTC0`, `GMT+5` and unset, at 16 instants: all agree. It needs `node` on `PATH` (or `SQUEAL_NODE`).
- **`standing_groups.rs`'s `time_text`** moved onto `squeal_text::zone::time_text` with `Local` (agreed with the coordinator, a new `squeal-text` dependency of `squeal-states`). `group_id_in(s, zone)` takes the zone; `group_id(s)` is it with `Local`. Before, Rust grouped in UTC, which splits two standings TypeScript shows in one line across a fall-back change and joins two it splits. Its test replays the golden's `groupId` cases in Warsaw time and shows UTC grouping them the other way.
- **`capitalized`** maps an ASCII first unit only. Every caller passes a text that starts with `Squeal`, `Stop` or a lower-case ASCII word; JavaScript's full `toUpperCase` of a non-ASCII first character is not reachable.
- **`cap` and `list_paths` take `max` as `f64`** (review Wave 3 N2, row 032-21): JavaScript's `max` is any number. `text.length <= max` and `paths.length > max` compare doubles (false for `NaN`), the cut is `slice` with ECMA-262's coercion (`words::slice_end`: `NaN` is 0, a fraction truncates toward zero, a negative end counts from the end, all clamped), and `listPaths`' count is `paths.length - max` printed by `String(n)`. So `cap("abcdef", NaN)` is `"..."` and `listPaths(["a","b","c"], 1.5)` is `"a and 1.5 more"`, as in TypeScript. The golden covers `NaN`, fractions, `-0`, negatives within and past the start, the infinities and a number past 2^53; 11 of those cases fail on the earlier `usize` port.
- **Unreachable fallbacks are ported as JavaScript would print them**, never as a panic: `filesText` and `afterText` of an empty list, `outcomeText("pending")`. No caller reaches them (the line says why at each).

## Branches and their golden cases

Every branch of the ported functions has a golden case, by name in `text.jsonl`, except where noted.

- `text.ts`: `plural` 1 and not; `cap` kept and cut (a negative `slice` end below max 3; `NaN`, fractional, negative and infinite `max`); `durationText` under a minute, whole minutes, minutes and seconds, `round` and `floor`; `shellWord` bare and quoted; `listPaths` within and past `max` (and `max` `NaN`, fractional, `-0`, negative, infinite); `excludedProjectsText` names, patterns, both, one or several of each; `excludedFilesText` none, one, several, past three.
- `check-name.ts`: `formatCheck` each kind with and without a project and a setup without a path; `parseCheck` empty, a project prefix taken and not taken (no space, nothing after, a second `]`), setup, file-level with and without the suffix, a test.
- `slow-text.ts`: `slotWaitText` each why; `slotHeld` no slot, all live others, one self, one stale, partly held, no permits; `waitingFor` each wait, a held slot, a slot with and without why; `pendingText` no activity, waiting (late and not), running one and several, no earlier run, pending equal to and above the paths, an empty `paths`; `currentText` one revision, a range, `null`; `slowTierText` no tier, none listed, each part, all current, more current than listed; `stopText` Stop waits, none not run, none pending, both; `holdsText` none, 0, 1, 1.5, 2, -1, NaN; `slowAffectedText` none, zero, unnamed, named in part, named all (one, two, three), an empty list. `filesText` of one path is not reachable (it is called with two or more); `listed` of none is not reachable (no names means no `named` text).
- `group-text.ts`: `groupTierLines` with and without `only`, late; `groupTierText` closed, each part; `groupPendingText` running or waiting, held with requests, the rest waiting for a commit or a run, `pendingOutside` naming all or not; `groupWords` each wait, slot with and without why; `afterText` one and several; `groupDoes` each of its four runs, with Stop; `requestedDoes` each of its four forms, all and some requested; `groupWhenText` each moment, with and without a quiet bound and `after`; `groupRunText` running, waiting, not run, requested, one file.
- `retry/text.ts`: `loadText` one CPU, several, not known; `waitsText` environment, load not known, below the CPUs, no gate, a gate never closed, due, under the bound with files apart and together; `holdText` each wait kind; `groupHoldText` no lane at commit, manual and another moment, running, waiting for each; `recordedText` with and without a retry, fresh or not; `recordedWhereText` here, another root, another id, no time, a remote, a container; `outcomeText` each outcome; `agoText` each unit and its edges, the future; `busyLoad` null, under one, one, NaN; `loadRetryText` not busy, busy, after the fresh lead.

## Work lines (row 032-19)

The lines of text `status` about work in progress and what to do next, in `src/work/`, and the daemon texts both renderers share, in `src/daemon.rs`. Golden: `test/contracts/status-work/` (500 cases; its README lists each kind). `tests/work_golden.rs` replays it, `tests/work_decode.rs` checks the views' strictness, `tests/daemon.rs` the daemon texts.

### Scope: what `formatStatus` calls, and what that calls

| TypeScript | Rust |
| --- | --- |
| `holdLines`, `holdLine`, `onHoldText`, `unmergedPathsText`, `mergeEndText` (`status/holds.ts`) | `work::holds` |
| `delaysLines`, `delaysText`, `lateOf`, `lateText`, `readWaitText`, `runnersHave`, `unlistedText` with its default `files` (`status/feed-late.ts`) | `work::feed_late` |
| `noResultsText` (`delivery/header.ts`; it calls nothing) | `work::header` |
| `focusedLines`, `focusedOutcomeText`, `noMatchText`, `focusedTally`, `focusedCheckLines`, `textsText` (`status/focused.ts`) | `work::focused` |
| `atText`, `locationText` (`status/test-frame.ts`) | `work::test_frame` |
| `slowSlotLines`, `slotHoldersText` (`status/slot-holders.ts`) | `work::slot_holders` |
| `phaseLines` (`status/phase-files.ts`) | `work::phase_files` |
| `outstandingLines`, `startText`, `lockedText`, `LOCKED_TEXT`, `SPAWNED_TEXT` (`status/outstanding-text.ts`) | `work::outstanding`, `work::outstanding_retry` |
| `nextStep`, `batchText`, `remainderSeconds` (`status/next-step.ts`); `gateText`, `ASKS_AGAIN` (`scheduler/pool-wait.ts`); `outageOf` (`not-run.ts`, as a decoder) | `work::next_step`, `work::next_step_tier`, `work::standing::outage_of` |
| `stepText`, `reasonWords`, `stepCommand`, `fill`, `fromBase`, `PATHS_IN_COMMAND` (`status/next-step-text.ts`) | `work::next_step_text` |
| `laneText`, `runText`, `waitedRunText`, `keptYieldText`, `noKeptYieldText`, `overrunText` (`status/tier-text.ts`); `isSlowLane`, `isGroupLane`, `laneGroup`, the lane prefixes, `YIELD_REMAINDER_MS` | `work::tier_text` |
| Shared with row 032-21: `ageText`, `untilStartText`, `holdAcrossEditsText`, `lateHeartbeatDetail`, `startStoppedText` (`status/status-detail.ts`); `deathText`, `DEATH_CAUSE` (`status/died.ts`); `stoppingState`, `stoppingNext`, `stoppingText`, `shortText` (`status/stopping.ts`); `stopOf` (`presence/views.ts`); `testFileLabel` (`run-log.ts`); `HANDOFF_BOUND_MS` | `daemon` |
| `new Date(t).toISOString()` | `squeal_zone::iso::iso_string` |

Not ported, because no status line calls them: the store and process reads (`readHolds`, `readKeyedHolds`, `slowSlotOf`, `slowSlotDirOf`, `pidRuns`, `readFocusedFiles`, `readStatusFocused`, `pendingPhasesOf`, `pendingTestFilesOf`, `testFileFrame`); the delivery and wait texts (`holdVerdictLine`, `holdStartText`, `holdEndedText`, `holdEndText`, `unlistedClause`, `listWaitText`, `deathHookText`); `why`'s (`whyFocusedOf`, `whyFocusedLines`, `focusedCheckIds`, `focusedSecondsText`, `focusedTookText`, `statusFocusedOf`, `focusedCheckOf`).

### Decisions

- **Views.** `work::views::WorkSnapshot` decodes the `StatusSnapshot` fields the lines read once; `standing.rs`, `tier_views.rs` and `focused_views.rs` hold `Standing`, its tier values and the focused runs. Each field TypeScript types as the literal `true` is a `bool` (`false` fails, absent is `false`); `Focused.phase` keeps absent (`None`, a payload before the field) apart from `null` (`Some(None)`, not queued), since `focusedLines` reads them differently. `HeldSlot` holds every `SlotHolder` field; `views::SlotHolders` stays the subset the tier line reads. `views.rs` and `decode.rs` are unchanged.
- **`NotRunReason` is read as `outageOf` reads it**: its kind, a lost remote's `whenLost`, a planning outage's `state`, each of `several`. Other fields are not decoded (no text reads them).
- **Throws.** `toISOString` throws a `RangeError` for a time value out of range, so `nextStep`'s no-daemon reason, the stopping and late-heartbeat texts and `startStoppedText` can throw. Those return `Err(InvalidTime)` and `outstanding_lines` passes it up; the golden records `{"throws": "RangeError: Invalid time value"}`. `daemon_text` reads `startText` only where TypeScript does, so a death with an invalid start time does not throw (golden case "no daemon, died between runs, a start stopped at an invalid time").
- **`fill` is `replaceAll`, `$` patterns included.** A path is a shell word in the command and a command may hold `$&`, `` $` ``, `$'` or `$$`, which `String.prototype.replaceAll` substitutes (`GetSubstitution`): `next_step_text::replace_all` ports it, each placeholder replaced in TypeScript's order.
- **`fromBase` and `posix.relative`.** Node resolves both paths against `process.cwd()`. `base` is `baseOf(root, cwd)`: `""`, an absolute path (kept as is), or a relative path inside the root, normalized, never starting with `..`; the path is a root-relative test file path. Neither climbs above the working directory, so it cancels out and `posix_relative` resolves against `/`. Wave 3c must pass `base` as `baseOf` gives it.
- **`posix::normalize`** is Node's `path.posix.normalize` over text, the one copy for the crates that join paths as TypeScript does (`squeal-status`'s harness lines; `squeal-ps`'s model may call it). `squeal-status`'s `baseOf` calls `posix_relative` (review Wave 3c N1).
- **`toLocaleString("en-US")` in `timesText`** reaches only `Math.round(x) * 10 ** d` with `d >= 0`: a whole number, `-0`, `NaN`, or `∞` (a product past the double range). `tier_text::en_us` writes the double's shortest digits in groups of three; the golden covers 600, 12,000, 1,000, `1.2e22`, `1e308`, a ratio rounding to `∞`, an infinite ratio (`NaN`), `-0`, a negative ratio and `NaN`. A fraction cannot reach it.
- **The zone.** Every clock text takes `&dyn Zone`; Wave 3c passes `squeal_zone::Local`. The ISO texts are UTC and read no zone. The golden's clock cases run in Warsaw around the 2026-10-25 fall-back change, where 02:30 is read twice (`T` and `T2`).
- **The slot's `heldMs`** is measured by the read (`slowSlotOf`), so `slotHoldersText` reads no clock; the case "held since before the fall-back change" shows the age across the change is the read's.
- **`Step` texts are `&'static str`**: every text TypeScript's `nextStep` builds is a literal; only `args` and a shell command come from the snapshot.

### Branches and their golden cases

- `daemon.rs`: `ageText` below and from two hours, its rounding, `NaN` (`NaN h`); `lateHeartbeatDetail` with and without a time, invalid; `startStoppedText` likewise; `deathText` between runs, one run, past five files, two runs, a run of none; `stoppingState` stopping, handing over, overdue with an age, invalid; `stoppingNext` each of three; `stopOf` none read, alive, down, each stop, a current start. `toISOString`: the epoch, fractions below zero, the range's ends, six-digit years, past the range, `NaN`, `Infinity`.
- `holds.ts`: merge with one, three, five of seven paths and a count below the paths; command with and without a pid; expired (which wins over gone), gone; placed locally, on a remote machine, on remote `m-1`; `endHint` local and remote; in UTC and Warsaw.
- `feed-late.ts`: no delay; a listing pending with no, one, two runners; a listing not pending; a late feed; both; a down daemon is never late.
- `next-step.ts`: every standing kind, named and not (166 cases): each yield kind for a tier and for one file, a remainder of 29.499 s, kept yields and none, overruns, slow and group lanes with and without setup files and yields, pool waits with and without a core count, batches, quiet waits, promotion, every `outageOf` kind including `several` and `not connected`, a busy, equal, below and unknown load, each verdict, lookup-only, `notCurrent`.
- `next-step-text.ts`: each step at 0, 1, 3 and 4 paths; said; quoted paths, `$&` in a path, `{it}` in a path; every `$` pattern; `fromBase` absent, root, absolute, parent, sibling, the path itself, prefixes that are not parents, dots, `..` inside, non-ASCII, lone surrogates.
- `tier-text.ts`: twelve lanes (slow, group, both prefixes empty, a group with colons, a lone surrogate); `runText` one file, none, a tier with and without ended, `NaN` and 0 files; `usualText` each range and its edges; `timesText` as above; each `laneWaits`; no usual time, a usual of 0, negative, `NaN`.
- `slot-holders.ts`: none held; one permit live own, elsewhere running, of another repository with pending only, stale, missing, unreadable; several permits mixed; two holders of one permit; `NaN` pending.
- `outstanding-text.ts`: groups from the field or the daemon (down, never validated, stopping alive and down, listing, listed); `daemonText` alive, until start, until an edit, a late heartbeat with and without a time and while locked, died, a start stopped, a spawn mark, locked, invalid; checkpoint not read and at ages 59.499 s, 59.5 s, 3599.499 s, 3599.5 s, 7199.999 s, 2 h, 2.5 h, the future, `run-all` and baseline, one file; retry running (by wait and by field), elsewhere, held, environment, load not known, allowed, closed and split (a later retry of one file replacing an earlier one), closed with none met, no result; each `wordsOf` form; `base` relative, absolute, `""`; past six groups and `all`.
- `focused.ts`: none applies; running; no match with and without a collected count; counted outcomes; kept checks with more not kept; one check; crashed with a reason; timed out with no checks; discarded; an end not recorded (`null`); phase absent with the file running or not, `null`; five applying (newest first, `and 2 more`); each, full or not; every check line form.
- `phase-files.ts`: none read, no files, running only, queued only, cut lists past both bounds, only omitted; focused runs in flight that move (queued listed and not, phase absent listed and not, running, `null`), not applying, ended, and a later mark of one file.
- `test-frame.ts` `atText`: no frame, a frame with and without a column.

### Wired in Wave 3c (row 032-22, done: `squeal-status/src/text.rs`)

- No read: every field `WorkSnapshot` decodes is already in the Rust snapshot (`squeal-states`, `squeal-status`). Row 032-22 decodes the snapshot value once into `WorkSnapshot` and passes `Local`, `now`, the command, `--full` (`OutstandingOptions::all`, `focused_lines`' `full`), `base` (`baseOf(root, cwd)`, from the CLI's cwd) and `locked` (a wait's).
- `formatStatus` itself calls `unlistedText` (`remote-status.ts`, row 032-21's) with `noResultsText(command)`.

## Detail lines (row 032-21)

`detail/` renders the detail and configuration lines of text `status`, equal to TypeScript on `test/contracts/status-detail/` (215 cases; its README lists each kind). Row 032-19's work lines and row 032-22's `formatStatus` order them.

### Scope: each export `formatStatus` calls, and what it calls

| TypeScript | Rust (`detail::`) |
| --- | --- |
| `countedText`, `failureCountText`, `splitByValidity`, `knownFailureCounts`, `earlierFailuresLines`, `notCurrentText`, `partsSuffix` (`checks.ts`), with `countChecks`, `checkPartsText`, `filesText`, `testsText`, `splitPending`, `partsText`, `dormantListed` | `checks::*` |
| `statusRevisionText`, `worktreeLine`, `shortCommit` (`identity.ts`), `revisionText` (`state/revision-commit.ts`) | `identity::*` |
| `fullSuiteText` (`state/header.ts`) | `full_suite::full_suite_text` |
| `remoteLines`, `unlistedText`, `leaseWaitUnlisted`, `DORMANT_*` (`remote-status.ts`), `summaryFacts`' `LEASE_WAIT`; `containerLines` (`container-status.ts`) | `remote::*` |
| `commitLines`, `commitHiddenParts` (`commit-lines.ts`) | `commit::*` |
| `importLines`, `importDefaultLines` (`import-lines.ts`) | `imports::*` |
| `nodeMismatchLines` (`node-mismatch.ts`), `squealMismatchLines` (`squeal-mismatch.ts`) | `shared::*` |
| `codeStatusLines`, `coverageStatusLines` (`code-status.ts`) | `code::*` |
| `lintStatusPart` (`lint-status.ts`) with `lintStatusLines`, `lintingWords`, `cpuWaitWords`, `lintOffLine`, `lintFailedLine`, `firstLine` (`lint/surface/format.ts`) | `lint::*` |
| `ignoredConfigLines` (`ignored-config.ts`), `configProblemsLine` (`config-problems.ts`) with `describeProblems`, `unknownKey` (`daemon/config-file.ts`) | `config::*` |
| `detailLines`, `hiddenParts` (`status-detail.ts`) with `inheritedLine`, `daemonLine`, `notesLines`, `foldedText` | `block::*` |
| `unknownFilesLines`, `unknownFileText` (`unknown-files.ts`), `runtimeFilesLines` (`runtime-files.ts`) | `unknown_files::*`, `runtime::*` |

Not ported: the store and file reads beside them (`remoteOf`, `containersOf`, `codeStatusOf`, `lintStatusOf`, `ignoredConfigOf`, `configProblemsOf`, `sharedOf`, `squealMismatchOf`, `statusIdentity`, `readRevisionCommit`, `unknownTestFilesOf`, `runtimeFilesStatus`): `squeal-status` and `squeal-sections` already read those snapshot fields. The daemon texts `daemonLine` calls (`ageText`, `stoppingText`, `shortText`, `untilStartText`, `holdAcrossEditsText`, `lateHeartbeatDetail`, `startStoppedText`, `deathText`, `DEATH_CAUSE`, `stopOf`) are row 032-19's `daemon.rs`.

### Decisions

- **Views per renderer.** Each module decodes the fields its lines read from the snapshot value (`NotCurrentHeader`, `IdentityView`, `ImportsView`, `CodeStatus`, `LintStatus`, `ConfigView`, `DetailView`, ...), as `views.rs` does; the daemon is 032-19's `Daemon` view. `views.rs` and `decode.rs` are unchanged. Enums are checked at the decode (the remote's `"dormant"`, lane, pin state, `since`, the coverage checks and causes, `withoutCoverage`, a rule's `by`, the CPU wait's cause, `closureMethod`'s one value); `tests/detail_decode.rs` holds the negative cases.
- **Collation is injected.** `foldedText` sorts command lines by `localeCompare`, so `detail_lines` and `hidden_parts` take a `&dyn Collate` (any `Fn(&JsString, &JsString) -> Ordering`). `squeal-text` keeps no ICU dependency; row 032-22 passes `squeal_code::Collation::from_env`. The golden records the signs Node gave (`collation`), as `status-text` records the zone's offsets; code-unit order fails the `notes folded` case (`b tool` before `B tool`).
- **A time out of range is an error.** The lines that print `toISOString` return `InvalidTime`, as TypeScript throws `RangeError`; four golden cases hold the throw.
- **`lease_wait_of`** ports `summaryFacts`' `LEASE_WAIT` here, over code units. `squeal-states/src/remote.rs` calls it for its not-run reasons; row 032-22 dropped its private copy.
- **`own`**, this runtime's version (`squealVersion()`), is an argument of `ignored_config_lines`, read by the caller.
- **`testFileId`** (`project\0path`) keys `runtimeFilesLines`' groups, so two references whose fields differ but whose ids collide through a NUL fold into one, as in TypeScript (a golden case).

### Branches and their golden cases

Every branch below has a case in `detail.jsonl`, by name, except where noted.

- `checks.ts`: `partsSuffix` zero, no file level, a word; `checkPartsText` each part and none; `failureCountText` none, each kind; `earlierFailuresLines` none, pending, stale, `NaN`; `notCurrentText` no counts; not listed: starting, dormant, a lease; listed: none, all current, one, not live (down, no daemon, a late feed), an install, the runner part, dormant with and without a lease; not current by files and tests, with and without phases, on request, tests all current.
- `identity.ts`: `revisionText` no commit, no head, clean, dirty; `statusRevisionText` no commit, a commit, dirty, not known, moved with and without a head; `dirtyText` known with `dirtyObservedAt` set, missing, `null`; moved alive, down, heartbeat late; not known alive, down, late; `shortCommit` none, cut, short, a cut pair.
- `state/header.ts` `fullSuiteText`: at the revision, never, since, a lane after a full one and after none.
- `remote-status.ts`, `container-status.ts`: `remoteLines` none, a line, idle released; `unlistedText` the fallback, a listing failure, dormant without a remote, dormant, a lease wait (with the pattern's edges), not dormant; `containerLines` none, a line.
- `commit-lines.ts`: none, not full, full with none kept, one more; `notDeterminedText` deleted, no paths, one and several paths, more without unanswered, unanswered with and without more, unanswered that `through` does not hold, an empty unanswered list. `andText` of none is reached only by an empty unanswered list, which `silent.length > 0` excludes.
- `import-lines.ts`: `importLines` none, every reason, the environment with and without differences, missing inputs and an empty list; `importDefaultLines` none, no environment difference, `imports[0]`, `newestImport` (alone, behind `imports`, behind an empty list), none named, Node named by the shared line (alone and after a project), only Node, Node without a shared node, a shared node without the import's.
- `node-mismatch.ts`: none, no node, each pin state, pinned equal and not, no `wanted`; `squeal-mismatch.ts` none, default, full.
- `code-status.ts`: off, none counted (and uncountable), a first count (and uncountable), over with each `since`, counting, unknown, a fractional threshold; coverage off, keys without coverage (one, two, empty), no check, each check set (one of each, two, three, a repeated one), every wait and cause, one of each, an empty `notRead`.
- `lint/surface/format.ts`: off with tools, unreadable, counted with every part, no `since`, a first lint not started, CPU waits (ceiling with and without busy, share, queue), linting with stale, not linted below zero and `NaN`, `firstLine` trimming JavaScript whitespace and one full stop. `lintingWords`' `?? { done: 0, total: 0 }` is not reachable: not `counted` needs `linting`.
- `ignored-config.ts`, `config-problems.ts`: none, one, several (grouped by version and daemon), past five keys, daemon rules with and without `addedIn` and `cost`; problems none, one, several, named apart in part and all. `unknownLine`'s `first?.` is not reachable: a group holds a rule.
- `unknown-files.ts`, `runtime-files.ts`: none, all listed, more; ran with samples, no reason, a cut reason, a project; runtime none, applied with no readers, pending with readers and conflicts, one reader named, projects sorted and blank ones left out.
- `status-detail.ts`: the base; inheritance with sources (root and id, a commit and none), imported without inheritance; test files without checks; notes folded (exits of one text, stopped processes by kind and command), `--notes`, a single stopped note kept; every daemon line (alive, two hours, a short handoff, stopping with and without a successor, overdue, until start, until an edit, a stop under a current start, heartbeat late with and without `since`, never ran, starting, start stopped, died during runs and between); invalid times (a note, a folded note, an exit group's first, a down daemon); `Math.min` of `-0` and `+0`; `hiddenParts` the base, every part, one worktree of two sources, several worktrees, an invalid time. `stamped`'s `first === undefined` is not reachable (two or more notes).
