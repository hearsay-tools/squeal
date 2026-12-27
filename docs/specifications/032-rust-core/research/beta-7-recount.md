# 032-480: why the staged recount outlives its stores

**Recommendation (inferred):** bound distinct file contents in the coverage
case only. Keep 128 paths, two connections, both reads on every turn, all
assertions and the five-second deadline. The observed failure starts before
the switch. The closed database is a consequence in the reproduction.

Target throughout: [candidate 5](https://github.com/hearsay-tools/squeal/tree/af03e530a81309ec097472d2398f80ad228f7e0d)
`af03e530a81309ec097472d2398f80ad228f7e0d`, Vitest 5.0.3. See
[462](../tasks/beta-7.md#462-staged-recount-timeout) and
[480](../tasks/beta-7.md#480-recount-and-store-lifetime).

| Question | Finding | Evidence |
| --- | --- | --- |
| Same failure? | Both Node 22.19.0 jobs timed out in the fifth case and reported a rejected count write, not a state mismatch. | Read in source code and saved job output, candidates 3 and 5 |
| What drives the work? | Serial missing blobs determine how many times the observer runs. Paths and measures determine the rows it materializes each time. | Read in source code, verified by experiment |
| Does recording cause it? | It occurs under contention even without recording. No isolated estimate of recording overhead. | Verified by experiment on 22.19.0 and 26.13.0 |
| Which failed first? | In the probe, the test deadline, then teardown, then a read and a write on closed stores. No v2 stage or switch yet. | Verified by experiment on both Nodes |
| What distinguishes the causes? | Change only blob cardinality at fixed path count. Both coverage-order guards still reject induced faults. | Verified by experiment on both Nodes |

## What CI establishes

**Read in saved output and source code.** Both ran `squeal ci record --shard
4/6` around `node scripts/ci-shard.mjs` with `Coverage enabled with squeal`.
The saved job summaries give milliseconds in file order:

| Candidate / run / job | First four cases | `staged.test.ts:157` | File |
| --- | --- | ---: | ---: |
| [3](https://github.com/hearsay-tools/squeal/actions/runs/50903939519/job/157131236788) `529546820a` | 1038, 158, 965, 968 | 5022 | 8155 |
| [5](https://github.com/hearsay-tools/squeal/actions/runs/50940606659/job/157255457401) `af03e530a8` | 1077, 157, 954, 1076 | 5021 | 8287 |

Both stacks lead from `pass.ts:102` through `blobs.ts:92` to `BEGIN IMMEDIATE`
at `src/core/store/connection.ts:51` (`database is not open`). The later
summary is not an event trace. `git diff` between the logged commits is empty
for `test/code`, `src/core/{code,store}`, `vitest.config.ts`, `pnpm-lock.yaml`,
`scripts/ci-shard.mjs`, `.github/workflows/ci.yml`, `ci`, `src/runners/vitest`
and `plugins/claude-code/dist/ci`. The bundled CLI delta enables Yarn in a
remote installer. The staged test's Git blob is `75c83357533ee4110399f756af5708730288ef16`.

## Where the work is

**Read in source code.** `test/code/pass/staged.test.ts:17-94,157-185` writes
`4 × PART_FILES` unique texts. Each of the 128 paths has two complexity
states. Case five adds two coverage measures to each, 512 pending rows.
`src/core/code/pass/blobs.ts:58-113,123-132` groups by hash and language,
awaits open/stat/read/close and count serially per missing blob and writes
one transaction per slice of up to 200. No v2 count is visible until all 128
are ready. `paths.every` short-circuits on the first miss during that wait.

Meanwhile `watched` schedules itself with `setImmediate`. Each turn reads
256 complexity rows. The callback takes another snapshot: 256 complexity
rows again, then **all 768** rows before filtering out complexity. Each list
orders and decodes rows (`src/core/code/store/states.ts:148-159`). That is
**1,280 rows per turn** before removal, not 1,280 per pass. The test also
sorts and retains snapshots. Each synchronous read ends before the next
turn (`connection.ts:76-91`). The fake 10 ms ticks govern part yields, not
Vitest's timer. `pass.ts:102-112` reaches `stage.ts:144-183` only after the
counts. Staging groups paths, not blobs. Quiet judging keeps path, name and
occurrence as identity (`judge.ts:55-89`).

## Focused reproduction

**Verified by experiment.** One disposable four-vCPU Boat, isolated HOME,
XDG and temp. Extracted the staged sources, required test helpers, config,
workspace/lock and bundled recorder with `git archive` into a scratch Git
fixture, not the full checkout or shard. `pnpm install --frozen-lockfile`
(pnpm 12.15.0). Ran these commands on each Node, using a fresh output path:

```sh
pnpm exec vitest run test/code/pass/staged.test.ts --reporter=verbose
./ci/bin/squeal ci record --shard 4/6 --out "$out" -- \
  pnpm exec vitest run test/code/pass/staged.test.ts --reporter=verbose
```

Contention was induced: pin the command and one competing CPU loop to the
same logical CPU via `sched_setaffinity`, stop the loop at command exit.
No database lock, injected delay or timer change. Uninstrumented whole-file
results below give case five's duration and the file verdict:

| Input and condition | Node 22.19.0 | Node 26.13.0 |
| --- | ---: | ---: |
| Original, idle, plain | 1437 ms, 5/5 | 2346 ms, 5/5 |
| Original, idle, recorded | 3396 ms, 5/5 | 2222 ms, 5/5 |
| Original, contended, recorded | 5035 ms, 4/5 | 5037 ms, 4/5 |
| Four blobs in case five, contended, recorded | 579 ms, 5/5 | 377 ms, 5/5 |

Both red runs reported the same unhandled rejection at `blobs.ts:92`.
Every recorded whole-file run produced coverage for 1/1 files, even red.
The smaller `-t 'removes a renamed'` reproduction on unmodified Node 22
also failed at 5043 ms. Filtered runs reported 0/1 coverage even on success;
use the whole file to check recording.

### Event order, not reporter order

**Verified by experiment.** In a separate filtered disposable test, timestamped
Vitest's test signal abort, both closes, reads and writes with `performance.now()`
from test entry. Wrapped calls rethrew errors. Counted v2 calls, completed
observation pairs and rows returned by `hook.states.list`. No added store
reads. Contended times in ms:

| Node / mode | Pairs / v2 calls at abort | Abort | Hook closed | Writer closed | Read threw | Write threw |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 22 recorded | 548 / 109 | 5004.3 | 5008.7 | 5033.7 | 5060.1 | 5110.8 |
| 26 recorded | 433 / 86 | 5009.7 | 5017.1 | 5032.8 | 5058.4 | 5121.1 |
| 22 plain | 453 / 90 | 5023.5 | 5031.4 | 5057.5 | 5075.3 | 5089.4 |
| 26 plain | 483 / 96 | 5021.4 | 5030.7 | 5044.2 | 5055.2 | 5065.7 |

**Read in source code, verified by experiment.** Vitest 5.0.3
`dist/chunks/run.BTlFXlnv.js:3253-3307,3870-3902` rejects the timed wrapper
and runs `afterEach` without joining the still-running body.
`test/code/helpers.ts:11-14,28,41` drains in reverse: hook, writer, scratch.
The next read throws before `watched` reaches `await recount` at line 93.
The outstanding slice then tries to write. Its `.finally` sets `over` but
the returned promise rejects without its waiter. In the first trace 701,440
rows had already been read, 613 ms in the first reads and 3,154 ms in the
callbacks. Neither reader saw the switch: no v2 staging call had run.

## Smallest discriminating control

**Verified by experiment.** In the disposable test only, give `counted`
a `blobs = FILES` default, use `${f % blobs}` in both body suffixes and
call `counted(4)` only at line 158. Uninstrumented control SHA-256:
`970ec88f910576964d279b6b489680e8e383d712061d63c1f8caa02b677e471c`.
No assertion or polling change. Traced idle Node 22 recorded 646 turns and
826,368 rows originally. With four blobs under contention both Nodes took
26 turns and 32,768 rows. Four real 32-path stage calls spanned turns 22
and 23. Turn 24 still saw OLD and 512 coverage rows, then removal committed.
Turn 25 saw OLD and 256, then adoption committed. Turn 26 saw NEW and 256.
The recount settled before both closes.

Two test-only faults on each Node checked the retained proof. Moving removal
into the adoption transaction failed the required OLD-without-`g` observation.
Merely omitting early removal also loses that window: adoption itself deletes
all measures of removed IDs (`states.ts:321-326`). Reinserting `g` coverage
inside adoption and deleting it after observation failed the NEW-with-`g`
guard even with correct final coverage. Keep the final exact surviving `f`
`crap` and `uncovered` multiset, OLD/NEW comparisons and the other four cases.

**Inferred limits.** This reduces distinct misses only where the question is
coverage ordering. It does not guarantee completion under arbitrary load or
make teardown safe for every interrupted test. Do not mask a rejection or
relax the deadline. CI's precise interleaving and load remain unknown. The
probe reproduces both symptoms without a product race, not a waiver or a
passing candidate. Require fresh exact-candidate CI.
