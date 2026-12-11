# Status states contract (spec 032 D10, row 032-13)

`states.jsonl` pins the sections of `status --json` that TypeScript's `snapshot()` (`src/core/status/snapshot.ts`) derives from a worktree's states, keys, runs, retries and published rows. TypeScript generates it; `status-states.test.ts` fails when it drifts. Rust's `squeal-states` crate (`rust/crates/squeal-states`) reads every line and must give the same output (`tests/golden.rs`).

Regenerate after a deliberate change to one of these sections, in that change's own commit:

```sh
pnpm exec tsx test/contracts/status-states/generate.ts --write
```

Then, from `rust/`: `cargo test -p squeal-states`.

## A line

```json
{"kind":"states","name":"<case>","input":{...},"output":{...}}
```

`kind` is always `states`; the Rust test fails on any other. `output` is one object, a key per section, in `snapshot()`'s order; a section `snapshot()` spreads in only sometimes is absent when it would be. `input` holds:

| Field | What it is | Who reads it in Rust |
|---|---|---|
| `worktreeId`, `root`, `now` | the worktree read, the root asked for, the read's moment | `Inputs` |
| `daemon` | the daemon view `statusView` gives (`DaemonLiveness`), row 032-12's | `DaemonView` |
| `load` | `{ oneMinute, cpus }`, the host load `once(hostLoadNow)` would read | `HostLoad` |
| `pidNamespace` | the PID namespace `readHolds` judges holders in | used by the probes |
| `fingerprint` | `{ tempRoots, vt }`: how stored fingerprints are read again | `FingerprintRules` |
| `gone` | pids `harnessGone` finds gone | `Probes::harness_gone` |
| `pidsRunning` | holder pids `pidRuns` finds running (only with `slowSlot`) | `Probes::pid_runs` |
| `slowSlotPermits` | `{ permits, held }`: the slow slot's permits `heldPermits` gave (only with `slowSlot`) | `Probes::slow_slot_permits` |
| `policies` | per worktree root, the policy facts `facts.ts` records (its header comment lists them) | the cross-check: Rust's computed facts must equal them |
| `rootFiles` | per worktree root, the files the facts are computed from (`../policy-facts/root-files.ts`): `squeal.config.json`, `package.json` and names starting with `vite`; `null` for a root that does not exist | `PolicyFacts::read` over the root rebuilt, as `PolicyView` |
| `rows` | every row of the case's `store.sqlite`, as `test/contracts/store/rows.jsonl` types them, without `decoded` | loaded into a fresh store made from `test/contracts/store/schema.sql` |

## How a case is made

Each case (`cases.ts` and the `*-cases.ts` files it collects) builds a scratch repository and store with the real repositories and writers (`openStore`, `putMany`, `recordFailureProducers`, `recordFailureKeys`, `writeRetries`, `addCommandHold`, `writeFocused`, `takePermit`, `publishSlowActivity`, ...). `sections.ts` then runs the same functions `snapshot()` runs, in one read transaction, with the inputs above in place of what `snapshot()` reads from the host. While a case runs:

- `Date.now()` returns `NOW` (2026-10-09T12:00:00Z), so rows the repositories stamp are fixed;
- `XDG_RUNTIME_DIR` and `XDG_CONFIG_HOME` are the case's own empty directories, so the slow slot's directory and the user's config are the case's;
- the two random write markers in `meta` are set to `00000000000000ff` before the dump.

The line is then pinned: the main worktree's root reads `/fixture/main` and its id `1111111111111111`; a case's other worktrees read `/fixture/<name>` and the id the case names. The generator fails if a temporary path is left. Each table's rows are then put in the order of their pinned text, since the dump orders them by value and a scratch worktree id is random. Two runs give the same bytes.

## Sections

| Output key | TypeScript | Rust |
|---|---|---|
| `header` | `headerWith` (`src/core/state/header.ts`) with `headerPartOf`, as `snapshot()` calls it | `header.rs`, `lanes.rs`, `commit.rs`, `remote.rs` |
| `holds` | `readHolds` (`src/core/status/holds.ts`) | `holds.rs` |
| `knownFailures` | `withTestFileFrames` (`src/core/delivery/attribution.ts`) over `withRecorded` (`src/core/retry/recorded.ts`); `testFileFrame` (`src/core/status/test-frame.ts`) | `failures.rs`, `results.rs`, `frame.rs`, `retries.rs` |
| `knownFailureCounts` | `knownFailureCounts` (`src/core/status/checks.ts`) | `counts.rs` |
| `inherited` | `inheritedSources` (`snapshot.ts`) | `counts.rs` |
| `breakdown` | `breakdown` (`snapshot.ts`) | `counts.rs` |
| `checkpoint` | `openCheckpoint` (`snapshot.ts`) | `checkpoint.rs` |
| `pendingRetries` | `pendingRetriesOf` (`src/core/retry/pending.ts`) | `pending.rs`, `retries.rs` |
| `runsOpen` | `openRuns(...).length` while the daemon is alive | `lib.rs` |
| `outstanding` | `outstandingOf` (`src/core/status/outstanding.ts`) over `standingsOf` (`standing.ts`, `standing-facts.ts`, `standing-groups.ts`, `standing-yields.ts`), `unknownReasons` (`unknown-files.ts`), `claimantOf` (`open-runs.ts`), `retriedRuns`, `overrunOf`, `unboundNotRun` (`remote-status.ts`), `retryWaitOf` (`src/core/retry/waits.ts`), `publishedBatches`, `publishedWaits`, `publishedPoolWaits`, the yield row, `claimBoundMs`, `runnerPartBoundMs`, `storedNotRun`, `fileAnswer` | `outstanding.rs`, `standing.rs`, `pending_file.rs`, `standing_facts.rs`, `standing_groups.rs`, `unknown.rs`, `not_run.rs`, `claims.rs`, `published.rs`, `yield_row.rs`, `waits.rs`, `group_lane.rs`, `js.rs`, `remote.rs` |
| `pendingTestFiles` | `pendingTestFilesOf` over `pendingPhasesOf` (`snapshot.ts`) | `counts.rs` |
| `slowSlot` | `slowSlotOf` (`src/core/status/slot-holders.ts`) | `slot.rs` |
| `focused` | `readStatusFocused` (`src/core/status/focused.ts`) | `focused.rs` |

`snapshot()` exports `openCheckpoint`, `inheritedSources`, `openFiles` and `breakdown` for `sections.ts`; nothing else in `src/` changed.

## Cases

| Case | What it holds |
|---|---|
| `empty-worktree` | no worktree row, no daemon |
| `seed-all-pass` | the slow-tier seed with every check passing |
| `seed-no-policy-down` | no policy, a daemon down since a moment; stale, unknown and skipped states |
| `pending-phases` | queued and running files and checks, a file with no phase |
| `checkpoint-in-progress` | a `run --all` checkpoint with its progress row |
| `failures-with-frames` | an own failure with its producing run, load, retry and a test-file frame; one inherited from another worktree, its result stored without a fingerprint, with its remote and a flaky note at its key; one with no producer; a failed global setup |
| `pending-retries` | requests at current keys (one with a claim and closed load gates, one with no result), one ended, one at an old key; an open run of a requested file |
| `holds` | the live daemon's merge hold; command holds with an expired bound, a gone process, no process; local and remote placement |
| `focused` | a running focused run that applies, one at an old key, one whose key has a stored result; outcome counts that read and that do not |
| `slow-slot` | the slow tier waiting for the slot; permits held by another worktree's daemon (live, its slow tier running), a stale own record, and a file that is no lock |
| `outstanding-stopping` | a stopping live daemon: one `no-daemon` group with `stopping.since` |
| `outstanding-listing` | the daemon has not listed the test files |
| `outstanding-unlisted-queued` | files held by the revision's runner part: a promoted one whose run yields, one with the run it waits for and its `ended` count, one keyed after the listing; a running pair with yields and a replaced last yield |
| `outstanding-unlisted-line` | the revision's own `unlisted` line with no file; stale fail and skip; never run with the baseline not lookup-only |
| `outstanding-on-hold` | queued files under a merge hold |
| `outstanding-remote-unbound` | a stack bound to no pool (nested parentheses in its reason); never run while the remote is dormant |
| `outstanding-unknown-causes` | `no-install`, `setup-failed`, `runner` with `notRun` (recorded and from a legacy sentence), the no-key reason, `timed-out` with load, `no-result` (from a summary, ran and nothing recorded, no reason kept), an unknown-files entry at an old key |
| `outstanding-claims` | files whose key another worktree's live daemon runs (the claim's bound from `runner.timeoutMs`); a claimed key with a stored result stays queued |
| `outstanding-running` | running groups merged by `widest`, `yieldsSince`, a batch, an overrun, a pool wait, a slow file kept for its project's global setup |
| `outstanding-queued-behind` | queued behind a tier with its last yield; a promoted file with the tier's yield and its batch |
| `outstanding-queued-quiet` | a quiet wait, catch-up over backlog; a promoted file never waits for quiet |
| `outstanding-queued-pool` | an ended quiet wait ignored, then the pool's refusal |
| `outstanding-retry-waits` | a retry this worktree queued, waiting for running, a tier and the fast lane; one another worktree queued |
| `outstanding-group-retry` | a configured group's lane running, a slow file's retry waiting for load, a file with no run unknown; the group's own queued file left out |
| `text-lone-surrogate-reasons` | unknown files recorded with `recordUnknownFiles` whose reasons hold lone surrogates: a legacy not-run sentence whose captures cut around them, two `runner` reasons apart only in `\udbff` against U+FFFD (two groups), a `no-result` reason |
| `commit-failed-report` | the newest commit report (`writeCommitReports`) failed: `Commit <short>: no report (...)` |
| `commit-failed-lone-surrogate` | a failed report whose text holds lone surrogates and a pair |
| `commit-counted-lint` | a counted report with two lint tools, one complete and one with unlisted, running and not-determined files; running and unknown test files |
| `commit-lint-not-run` | no tool checked a file: `lint not run (...)` with a lone surrogate in the reason |
| `commit-not-determined` | not-determined test files by unstaged change, untracked file and git's silence, with the files kept for `status --full` |
| `numbers-fractional-quiet` | a configured group's `quietMs` 2.5 and the slow group's `slow.quietMs` 1234.5 |
| `numbers-stop-wait` | a group at `stop` and the slow suite required, `stop.slowWaitMs` 4.5, `stop.maxHolds` 1e20 and `runner.timeoutMs` 1e20 (the unlisted revision's `callBoundMs`) |

## Text and numbers as JavaScript holds them

A stored row is JSON, and `JSON.parse` gives JavaScript strings, which may hold a lone surrogate (`"\ud800"`). Free text read from a row stays a `JsString` through reading, joining and output: an unknown file's reason, the not-run sentence and its captures, a commit report's commit, failure text, lint tool names and lint reason, a focused check's name, and a standing group's identity. The legacy not-run patterns run over a copy with each lone surrogate as U+FFFD, which every class in them treats as it treats a lone surrogate, and each capture is cut from the original string. Object keys and file paths read as Rust strings are only looked up by well-formed names, so one holding a lone surrogate is left out rather than read as U+FFFD, which could equal another. A permit directory is passed to the probes as Node's file system encodes it, UTF-8 with U+FFFD. Ids and git heads stay Rust strings.

Policy numbers are the JavaScript numbers the validators in `src/core/daemon/policy.ts` accept, carried as `f64` and printed as ECMAScript number text: `quietMs`, `slow.quietMs` and `stop.slowWaitMs` (so `stopWaitMs` and its bound) take any finite number of at least 0 (`atLeastZero`); `stop.maxHolds`, `slow.maxParallel` and `runner.timeoutMs` any whole number above 0 (`positiveInteger`, `Number.isInteger`), past `i64` too. The bounds built from the run timeout (`claimBoundMs`, `runnerPartBoundMs`) add in `f64` as JavaScript does.

## What `outstanding` leaves unread, and three choices

`outstandingOf` never reads a file's `end` (`endOf`), its `verdict`, or the claimant's run inside `claimantOf`, so the Rust port leaves them out. No case reaches `retried: true` (a file it would mark has a pending retry, whose standing wins) or a `slow` group (a slow file is left out unless it runs with a global setup), nor a retry waiting for the slow slot or the slow tier's running file. Choices the TypeScript does not settle for Rust:

- `timeText` in a group's id: TypeScript prints the host's local time, Rust UTC. An id only decides which standings share a group and never reaches the output; the two differ only across a change of the zone's offset between two times.
- A root the inputs hold no policy of reads as a policy with no config file: baseline lookup-only, `runner.timeoutMs` 600000, trigger `continuous`, every project Vitest's, every file in `tests`. No case reaches it; row 032-08 reads the real policy.
- `isBatch`'s `files?.length` is read for an array, a string, or an object with a numeric `length`, the shapes a stored row can hold.

## Left to row 032-08

What `snapshot()` reads outside the store is an input here; row 032-08 supplies it in the real command:

- the policy facts: row 032-15 computes them (`squeal_states::PolicyFacts`, `test/contracts/policy-facts/`), and the Rust test computes each root's from its `rootFiles`; 032-08 reads each worktree root's policy in the real command;
- the daemon view (row 032-12) and `pidNamespace()`;
- the host load (`hostLoad`: `os.loadavg()`, `availableParallelism()`), read at most once;
- the probes: `harnessGone` (`/proc/<pid>/stat`), `pidRuns` (`kill(pid, 0)`), `heldPermits` (the permit files' locks) and the slow slot's directory (`capacity.groupSlotScope` from the user's config, `XDG_RUNTIME_DIR`);
- the fingerprint rules: TypeScript reads its process's temp roots and its Node's terminal-control pattern; no case's message holds a temp path or a control sequence, so neither changes an output here, and the declared `{ tempRoots: ["/tmp"], vt: "node24.21" }` stands in. Which pattern a Rust daemon uses is the open question spec 032 records after Wave 1;
- `Date.now()` as `now`.
