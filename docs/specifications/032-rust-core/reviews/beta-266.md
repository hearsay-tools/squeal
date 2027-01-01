PASS 042cc93be8878074695c64b251ac18cdcd730684

# Combined review, beta.266

No proven new blocker, should-fix or nit in the combined source under 032 D15.
94 timed edit pairs reached the right verdict, 20 idle edits moved the right
key and 30 expected test transitions arrived once each. One memory comparison
went up (section 6). No release clearance: two checks on the stamped candidate
failed in the CI snapshot below.

Base `d5f31c584628b466e44b1bda07494de41148ab0f` (beta.265 before stamping).
`GIT_NO_REPLACE_OBJECTS=1 git rev-parse HEAD` gave the SHA on the first line, `git status --short` empty.
`squeal checks` reported the default tests, 0 test files at registration, no Rust coverage.
The checkout came installed with `pnpm install --frozen-lockfile`. No local build or suite.
The coordinator owns release CI, the fresh clone, large used store and busy measurement.

## Invariants checked across rows

- 1312, 1325, 1326: `Watch::update` asks for a full pass before either `grow` or
  `attach`. `look_for` can skip the opening look in Discover, not the closing one.
  It invalidates keying when it skips. `PendingPass::found_nothing` only changes
  the pause, not withdrawal. `Told::guards` must cover the whole parent chain;
  `stood` must read through the last event and reject lost coverage or movement
  before the new rules are installed. Otherwise a directory swap can give Git
  and the keyer two different trees.
- 1332, 1268, 1331: an added recursive view needs both the folder name and the
  recursive flag. `History::since` needs every step through the target stamp.
  A missing step, a forgetting marker or a step at least 4 MiB requires a full
  read. `Walks::holds` answers about a stored graph, not the current key. Reusing
  a peer's list still requires its bound writer's key in `main.test_file_keys`.
  `Last` must keep a due time and the waiting files until a successful take.
- 1318, 1329, 1337: a created folder needs evidence of creation at that path.
  A failed outside lookup cannot excuse a module in the tree. `Doubt` may
  admit failures only, never a pass or a stored result under an uncertain key.
- 1314: counts may outlive a generation because they belong to the blob.
  `Code::run` must settle the last write before publication, including on an
  error. Judgements still require a current generation.
- 1323: on a failed connection, close the shared connection before making
  the next try possible. The old thread must not clear the new try's flag.
  Count the tail of each try for shutdown.

## 1. Random hunt

Linux run 53078479021 (`fc85cc2088`, the shared job with the test-only orders,
machine interruptions and catch-up steps from the beta.265 probe). `cargo test
--locked -p squeal-daemon --features dev-harness --lib --no-run`, then
`hunt hunt::random_steps --exact --ignored --nocapture`. Read the raw logs:
16 `HUNT CLEAN` lines and 16 `1 passed; 0 failed`, no red seed. 384 steps,
96 of each order, 777 cold engines, 17,942 results compared, 384 sibling session
cycles. 143 deliberately unsettled steps, 289 completed settlements.

| Seeds | Place | Catch-up steps |
| --- | --- | ---: |
| 81 to 84 | local | 0 |
| 85 to 88 | loopback | 0 |
| 89 to 92 | local | 4 |
| 93 to 96 | loopback | 6 |

All eight loopback seeds logged a connection reset and a refusal, each with a
`BACK ... settled true` after reopening. This exercises the engine after a
restart, not an uninterrupted transport reconnect. The random steps included
19 imports and 23 withdrawals. No shadow, config or lockfile steps.

## Build and verification

Run 53078568191 (`17dd004138`, two exact checkouts): `cargo build --release
--locked -p squeal-cli`, `Finished release` in 4m04s on source and 4m37s on
base. Additional copies for timed edits (`-phase`) and for counting rows
(`-rows`, link wrapper on `sqlite3_step`). On source with all timing hooks
removed: `pnpm install --frozen-lockfile`, `pnpm run lint` (5,684 files,
22 warnings and two infos), `pnpm run typecheck`, `pnpm run build` exited 0.
`git status --short` and `git diff --exit-code --stat` empty. The later
probes use each version's own runner host bundle.

## 2. A first read across a changing watch

Run 53080812145 (`cd5ad61e8e`) and the supplement 53081406635 (`59e483358f`).
A real Vitest test armed the edit after its first read. The timed binaries made
it at `learn_from` just before merging the evidence, 100 ms later, or inside
`Watch::update` just before the rule change. In the fourth case a Git wrapper
made it after `check-ignore` computed its answer but before it returned. One
worktree, two, then two with the kernel returning ENOSPC for every watch in
the test process (confirmed by the watch-limit warning). Four changes:

- add a name in an ignored folder a test lists;
- change bytes in a file several levels below the excluded root;
- create exactly the missing name the test asked for;
- replace the parent of the listed folder with a tree containing a new entry.

The first run was red: eight pairs had no edit timestamp on **either** side.
Listing a folder alone need not cause a rule change. The supplement read a
second exact input to force that change and repeated all ten folder pairs at
that point. The logs show the original read, then a read of the edited state
and a current failure in every fired pair (72 plus 10). No extra edit or
request. No pass sampled in those pairs. Time from edit to observed failure
165 to 515 ms on base, 168 to 511 ms on source. Largest paired increase 108 ms.
The 25 ms sampling loop cannot exclude a shorter transient. This probes the
rule change, not the exact instant of the kernel subscription.

A further 12 pairs put the edit on source **inside** `Watch::grow`, after
`old.more` succeeded, against the rule change on base. One and two trees,
no limit. Run 53082966940 (`1633a85a49`) covered the file and directory,
then the probe reused a fixture path and failed at setup. Run 53083229565
(`cb778d9c29`) isolated missing and swap. All twelve tests reread the edited
state and failed, 172 to 340 ms on source. Largest increase 115 ms.

## 3. An idle reader in a three-commit repository

Run 53081438963 (`a033960758`). Three worktrees at three commits. The idle
reader listed `data/` flat. A peer then listed it recursively and asked for
`only-here` (present only in the idle tree). In two arms it also asked for
2,650 long missing paths in the same run. Observed data grew from 145 bytes
to 172 or 4,504,062. The recursive record named `data/` in every arm.
Repeated both sizes with `export` and `ci publish` of an earlier result.
`why --json` showed `imported` at the original reader key in both CI arms.

Added a nested entry, rewrote `only-here`, and in the large arms created a
name at the end of the long list. Repeated after stop and restart. All 20
edits ran the idle reader once each. Its key changed each time, the control's
never did. `why` showed `own`, `pass`, `current`. After each sequence, stopped
all three and started from an empty store on the same trees, teacher first.
Eight of eight matches for both keys and the reader's `why` exit, outcome,
validity and summary. Not comparing timestamps, history or run ids.

## 4. Failure and recovery through a real hook

Run 53081873538 (`b7737d03b9`), real Vitest locally and via loopback, each
with and without an extra ignored screenshot directory read before writing.
Vitest had a project temp folder. The test caught a failed dynamic import
of a new malformed module outside the project. On failure it made three
random folders under ignored output (sync, callback and promise), wrote
and read back a file in each. Four edits broke, repaired, broke and repaired
it. Then changed and repaired a foreign file under a lookalike random folder
and added a name in that folder. Each edit ran the test in the expected place.

Four `PostToolBatch` calls after each edit: exactly one test line for it,
`FAIL PASS FAIL PASS FAIL PASS FAIL` in all four arms. The transition rows
agree. No pass for a broken revision. The prior pass still appeared at the
instant of writing, before the daemon observed the edit, not as a recovery.
The two local jobs were red only on the extra assertion of a current stored
failure. All eight local failures said `not a saved result`; `status --full`
put them under `Earlier failures` (known 1333). All eight loopback failures
were current. Passing runs did not write the screenshots (1324).

Run 53082966940 also added a new foreign **subdirectory** and its first
entry under the lookalike path. The test read the parent listing, not the
new entry. One `PASS -> FAIL` at revision 1 in each of local and loopback.

## 5. Takeover and return

Run 53082231867 (`29133e9146`). With no edits, the beta.265 store had one
run of 200 test files both before and six seconds after starting the new
daemon. All current, zero queued. Then for each writer (beta.265 and the
bundle from tag `squeal--v0.1.812`): broke 3, 4 and 5, saw the gate in a
1.8 s test, edited 20 more inputs, stopped with work open and broke 6 while
stopped. On takeover `status` initially said all 200 not current and listing
incomplete. Then 200 current with failures 3 to 6. Repaired 3 and broke 7,
stopped and returned to beta.265: 200 current with failures 4 to 7. Four
named waits exited 1, `settled`, four failed tests each. `failures` included
all four names each time. No wrong current verdict sampled. All stops exited
0. The stable takeover did run files (200 file selections at seed, 407 in
total by the first settlement, against 228 for the beta.265 writer).

## 6. Cost in two worktrees

Run 53082449494 (`80006f1202`). Three Linux pairs. Started the second tree
once the first had results for 200 Vitest test files. Coverage and complexity
off. Alternated trees for ten source edits and three new test files, 2.4 s
apart, then five seconds quiet. Each arm ran exactly the thirteen expected
files once each in thirteen runs, ended at 202 and 201 current files, made
101 Git calls (43 status, 30 check-ignore, 17 ls-files, 11 rev-parse) and
wrote 5,238 rows per the writer's committed changes.

| Pair, first side | Rows read, base / source | CPU s, base / source | Peak RssAnon KiB, base / source |
| --- | ---: | ---: | ---: |
| 1, base | 34,593 / 34,518 | 1.01 / 1.02 | 19,784 / 19,676 |
| 2, source | 34,593 / 34,518 | 0.91 / 0.92 | 20,024 / 19,704 |
| 3, base | 34,750 / 34,518 | 0.95 / 0.95 | 19,764 / 19,860 |

Read means a row returned by `sqlite3_step`, not every visited row. Whole
process delta from `/proc/PID/stat` fields 14 to 17, including waited-for
children, not a sum over threads. Sampled `RssAnon` every 10 ms over the edit
window. The median and largest peak were lower on source, not every pair:
pair 3 was 96 KiB higher. Median CPU unchanged. These measurements do not
establish a speedup or a bound on memory at startup.

## Checks outside these probes

- `squeal status --json` on this report at `48e8d74731`: no verdict, remote
  dormant, tests not listed. Review-only changes. No local validation requested.
- Stamped candidate `5b3da3f6b427d0b28f6779820acf7e30aec53bc6`, not the
  reviewed commit. `gh run list` and `gh run view --log-failed` snapshot:
  private material 53078783617 and release bundles 53078783608 passed.
  Rust 53078783654 still running. CI 53078783619 failed on Node 22:
  `test/daemon/shared-store.test.ts:138`, `prune 3 not met in 120000 ms`.
  Parity 53078783649 failed at `squeal-daemon/tests/service/boundary/growth.rs:126`:
  `fixture barrier timed out` waiting to see `ready == false` during peer
  growth with an open run. The test never reached the assertion on delivery.
  The idle case here does not settle that failure. No attribution to a new
  combined regression from those timeouts. CI diagnosis belongs to the coordinator.
- Read the individual review records last on `origin/main` at `b4e8ae826b`.
  The later records for 1312, 1318, 1323, 1325, 1329 and 1331 address the
  earlier blockers. The 1337 failure there was on `4df7f2fb35`, before
  `55c53b150d` in this source. No separate 1328 or 1336 review file there.
  This is not a verdict on those separate review assignments.

## Handoff and limits

Keep the final look after enlarging the watch, the history continuity check
before reusing peer keys and the distinction between an unsaved failure and a
current stored result. For 1333, exercise the local arm of 53081873538:
require the one hook failure and the one repair as well as an honest status.
Do not treat the absence of a stored pass in a writing test as a recovery.

Not tested here: other operating systems, a physically remote machine,
kernel queue overflow, sustained disk or memory pressure, crash recovery,
the long CI retry window, every edit timing, or simultaneous old and new
daemons. No independent full suite or scorecard. The busy four-worktree
measurement, fresh clone and live-size store checks are separate gates.
