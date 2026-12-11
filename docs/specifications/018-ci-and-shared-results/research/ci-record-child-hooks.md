# ci-record-child-hooks: what makes a recorded run pass and fail as an unrecorded one

Researcher task `bd1775f6`, 2026-12-11, for the Triage row `ci-record-child-hooks` (coordinator ee5e5c6c). Squeal at `83d3dca9ea` (0.1.799 candidate on main 0.1.798), Node 22.19.0, Vitest 5.0.3, in a scratch clone with the committed `plugins/claude-code/dist`. Probes: `probes/ci-record-child-hooks/` (throwaway).

## 1. Verdict

**Approach 3: record every Node process as today, but hide the recording from what the process sees, and stop the evidence hook from closing files the process holds open.** Neither approach as posed is enough, and approach 1 is not sound without leaving files out.

- **Most failures are not about children.** 45 of the 73 files fail because the evidence hook opens and closes a file to hash it. Closing any descriptor drops the process's POSIX locks on that file, including SQLite's. A recorded daemon or test process then loses its store locks (`disk I/O error`, `database disk image is malformed`, daemons that never serve). This happens in the test worker too, not only in children. Lock-safe hashing fixes all 12 of these files measured, with no other change.
- **23 files fail because Squeal reads its own CI hook as the project's preload** (`vitest-ci.cjs imports node:module…`, extra entries in preload lists, other `nodeOptions` in a nested part). This happens in the test worker's own `process.env` as well as in children. Hiding the hooks from `process.env.NODE_OPTIONS` in every recorded process fixes every one measured.
- **Approach 1 loses closure, not only evidence.** With hooks kept out of a child, what the child loads is missing from the part entirely: not in `evidence`, not in `observed`. The export's closure of that test file then lacks those files, so `ci select` (D37) and `ci proof` (D41) can skip a test whose child's input changed. To stay sound, approach 1 must leave every test file that started a Node child out of the export.
- **Approach 2 cannot hide from a non-Node program.** A shell child still sees the hooks in `NODE_OPTIONS`. The local daemon's own recorder does the same today (verified below), so this is a limit Squeal already has, not a new one.

## 2. The approaches

Counts are of the 73 files, by cause group (section 3.2). "Fixed" counts are measured on the files run; the rest are inferred from the same error signature.

| | 1. No hooks in a child a test starts | 2. Record children invisibly | 3. Recommended: 2 + lock-safe hashing + hide the variables |
|---|---|---|---|
| G1, 23: Squeal reads its CI hook as the project's preload | Fixes children only; the in-process cases (for example `collect-prepare`, `code-gate-files-moments`) still need hiding | Fixes all; 7 measured | Fixes all; 7 measured |
| G2, 45: SQLite locks dropped by evidence hashing | Fixes a daemon in a child; an in-process daemon still fails (`busy-writes`, measured) | Fixes none: 3 of 3 daemon files still failed (measured) | Fixes all; 12 measured |
| G3, 3: a test inspects recorders in what it starts | Fixes all 3 (measured) | Fixes `unobserved` only (with exact restore); `ci-inspector-watch` and `observe-fidelity` remain | As 2: 2 remain (Squeal's own recorder tests) |
| G4, 1: the hook's own file write seen by a recorder | Fixed (measured) | Remains | Fixed by writing through captured `fs` (inferred) |
| G5, 1: a wrapped `fs` function's source text | Remains | Remains | Fixed by keeping the wrapped function's text (inferred) |
| Squeal's suite, expected after | about 1 failing file (G5) with hiding and lock-safe hashing added, as measured (A1: 17 of 18); without them the in-process G1 and G2 files remain. And files leave the export (below) | about 49 (G2, G4, G5, 2 of G3) | about 2 (G3's recorder tests), each runnable unrecorded |
| Soundness cost | A child's reads and loads vanish from the part (verified). Its writes are seen only by D30's end hash. D33 cannot help: the paths are not in the closure. Sound only if a part marks "started an unrecorded Node child" and the export leaves that file out | None: every Node process stays recorded | None from hiding. A file the process holds open gets no hash; the read cancels the path (as an unknown read through a descriptor already does), so the file is left out, never certified |
| Savings cost | Every test file that starts a Node child leaves the export. In Squeal, at least 446 of 2,936 test files spawn directly (27% of the time of files over 2 s), and daemon, CLI and e2e files spawn through helpers that grep misses | None | None, beyond files that read a file their own process holds open |
| User project (7 tests, 3.5) | 7 of 7 pass | 5 of 7 pass (prototype; the 2 failures are visible `SQUEAL_*` variables, fixable, and a shell reading `NODE_OPTIONS`, not fixable) | 6 of 7 expected; the shell case fails as under the local daemon |
| Size | `children.cjs`, `observe/spawn.cjs`, hiding anyway, lock fix anyway, a part marker and an export rule in `src/core/ci/`: about 200 lines plus tests | `children.cjs`, the hook entries, `observe/spawn.cjs`: about 80 lines plus tests | About 150 lines in `src/runners/ci-runtime/`, the two hook entries and `observe/spawn.cjs`, plus about 250 lines of tests |

## 3. Evidence

### 3.1 The CI run

`gh run view 48793677443 --log-failed` (read only), ANSI stripped, top-level `FAIL <project> test/…` lines: **73 files**, 15, 8, 13, 10, 14, 13 per Node 22 shard, matching the 018-103 revision. Nested Vitest runs inside tests also print `FAIL` lines (for example `test/fails.test.ts`); those were excluded by requiring a project label. Per-file errors were read from each shard's "Failed Tests" section.

### 3.2 Cause groups (`probes/ci-record-child-hooks/cause-groups.tsv`)

| Group | Files | Signature | Mechanism (tag) |
|---|---|---|---|
| G1 | 23 | `preload ".../dist/ci/vitest-ci.cjs" imports node:module`, `vitest-ci.cjs` in `environmentObserved`, `nodeOptions` `["--import","file:///…/vitest-ci.cjs"]`, "no nodeTest entry here runs in the root with flags" | Squeal strips its daemon recorders from `NODE_OPTIONS` (`src/runners/process/recorders.ts`, `RECORDERS`) but not `ci record`'s hooks, so its node:test adapter, gate and nested `ci record`/`ci export` count `vitest-ci.cjs` as the project's (read in source code; verified by experiment, 3.4) |
| G2 | 45 | daemon tests: `disk I/O error`, `database disk image is malformed`, "not met in 60000 ms", "has no verdict", test timeouts | `evidence.cjs` `ofPath` hashes a read by `openSync` then `closeSync`; `openStore` calls `existsSync(store.sqlite)`, a read the hook hashes; fixture stores sit below the root (`test/fixtures/scheduler/.tmp/<uuid>/main/.git/squeal/`), which `kept()` does not skip (read in source code; verified by experiment, 3.3, 3.4) |
| G3 | 3 | `unobserved`, `ci-inspector-watch`, `observe-fidelity` | tests of Squeal's recorders that check what a child or a shell sees in `NODE_OPTIONS`, or the CI hook's own flags, under an outer recording (read in source code) |
| G4 | 1 | `recorder-written`: an extra `/raw/inspector/<pid>.no-provider` | the CI hook's inspector marker write is seen by the test's own recorder in the same process (inferred) |
| G5 | 1 | `rooted`: `parameters(fs.symlinkSync)` is `[undefined, undefined]` | the hook wraps `symlinkSync` with `function (...args)`; the test reads parameter names from the function's text (read in source code) |

G2's assignment is by signature for 33 of 45 files; 12 were run (3.4). The daemon recorder does not open files, so it never had this problem.

### 3.3 SQLite locks (verified by experiment, Node 22.19.0)

`probes/ci-record-child-hooks/sqlite-lock.mjs`: process A holds `BEGIN IMMEDIATE` with an insert; optionally `closeSync(openSync(db))` in A, as the hook does; then process B tries `BEGIN IMMEDIATE` with `busy_timeout = 0` and closes.

```text
== journal DELETE, open+close by other code: 0    B: write lock refused: database is locked
== journal DELETE, open+close by other code: 1    B: write lock TAKEN
== journal WAL, open+close by other code: 0       B: write lock refused; wal exists after B closed: true
== journal WAL, open+close by other code: 1       B: write lock refused; wal exists after B closed: false
```

In WAL mode B, as the last connection it believed, deleted the WAL under A's open write transaction: the path to `malformed`.

### 3.4 Recorded and unrecorded runs (verified by experiment)

All runs: scratch clone, `CI=true timeout 600 ./ci/bin/squeal ci record --out <dir> -- pnpm exec vitest run <files> --maxWorkers=2`, unrecorded the same without `ci record`. Variants swap four files of `plugins/claude-code/dist` (`probes/…/prototype-*.patch`): **L** lock-safe hashing (skip hashing a file `/proc/self/fd` shows open); **A2** L plus hiding (the last hook to load removes Squeal's preloads from `process.env.NODE_OPTIONS`; `children.cjs` passes the caller's exact value so the child's hook restores it, `""` and unset kept apart); **A1** A2 plus no hooks added by `children.cjs` or `observe/spawn.cjs` in a Vitest test worker.

| Files | Variant | Result |
|---|---|---|
| 7 (G1 ×4, G3, G4, G5) | unrecorded | 7 files, 26 tests passed |
| same | base (today) | 7 files failed, 13 of 26 tests |
| 3 daemon (G2: `serving`, `unused-stop`, `busy-writes`) | base | 3 failed, 4 of 10 tests (`disk I/O error`) |
| same | L only | 3 passed, 10 of 10, 53 s against 2 min 48 s |
| same | A2 without L | 3 failed, 5 of 10 |
| same | A1 without L | `busy-writes` failed (`disk I/O error`, in-process daemon) |
| 6 more G2 + 1 G1 control | L only | 6 G2 passed; the G1 control (`adapter-preload`) failed |
| 18 (the 10 above + 8 of G1, G2, G3) | A2 | 14 passed; `rooted`, `recorder-written`, `ci-inspector-watch`, `observe-fidelity` failed; 74 of 80 tests |
| same | A1 | 17 passed; `rooted` failed; 79 of 80 tests |

Measured fixed: G1 7 files under A2 (`collect-prepare`, `adapter-preload`, `export-node-test-parity`, `ci-record`, `code-gate-moments`, `export-patterns`, `ci-record-inherited`); G2 12 files, 9 under L alone (`serving`, `unused-stop`, `busy-writes`, `hold`, `warmup`, `work-per-call`, `retry-no-result-daemon`, `spec-026-tiered`, `died`) and 3 more under A2 (`step-down`, `remove`, `spec-026-slice1-lease`). `ci-record-inherited` passing under A2 shows that a `ci record` a test starts still withholds the outer file with hiding on.

A first G1 fix, adding `ci record`'s hooks to `RECORDERS`, broke `ci-record.test.ts` (its inner `ci record` then lost its own hook: "the module recorder saw it load nothing"). The strip must not reach `ci record`'s own command building; hiding in the process avoids that question.

### 3.5 A user-like project (verified by experiment)

`probes/ci-record-child-hooks/user-project`, 7 tests: the test's own `NODE_OPTIONS` is unset; a child inherits it as the test sees it; a child with `env: { PATH }` sees no other variable, no `execArgv`, empty stderr; a child gets the `NODE_OPTIONS` the test gave; a shell child with `env: { PATH }` sees no `NODE_OPTIONS`; a CLI child prints a file named in its arguments; a CLI child loads `lib.mjs` and reads `config.json`, neither named.

| Run | Passed | Failed tests |
|---|---|---|
| unrecorded | 7 of 7 | |
| base `ci record` | 2 of 7 | 1 to 5 |
| A2 | 4 of 6 (run before test 7 existed); A2 again with 7: tests 3 and 5 failed | 3: `SQUEAL_CI_RECORD`, `SQUEAL_OBSERVE` visible; 5: the shell sees `--import …/observe/recorder.cjs --import …/ci/vitest-ci.cjs` |
| A1 | 7 of 7 | |
| the daemon's recorder alone, loaded as the daemon loads it (`NODE_OPTIONS=--import …/observe/recorder.cjs`, `SQUEAL_OBSERVE`), no daemon running | 2 of 7 | 1 to 5, as base |

The part under base holds evidence for `cli2.mjs`, `lib.mjs`, `config.json`; under A1 neither `lib.mjs` nor `config.json` appears anywhere in the part (0 mentions), and `cli2.mjs` only as a spawn argument. A2 keeps them (the recording is unchanged).

So: under today's daemon, a user test that compares a child's `NODE_OPTIONS` or env already fails locally (`src/runners/observe/recorder.cjs` header: it "puts itself into the child's `NODE_OPTIONS` and its settings into `SQUEAL_OBSERVE`, whatever env the caller passed"). Approach 3 makes `ci record` better than the daemon for Node children, and equal to it for non-Node programs.

### 3.6 Cost of the probe's lock check (verified by experiment, host load about 5)

The probe scans `/proc/self/fd` at every uncached hash. On the 7-file set, twice each: base recording 1.55 and 1.65 s (8.8%, 9.0% of test time), L 2.58 and 2.69 s (14.0%, 14.4%). The row needs a cheaper check (3.7).

### 3.7 Not determined

- The cheapest correct lock check. Candidates: scan descriptors only on `fs` reads, not module loads; keep the held set per event-loop turn and rescan when the descriptor count changes; `/dev/fd` on macOS, where `/proc` is absent. Not measured.
- Whether hiding must also cover node:test's hook entry (`node-test-ci.cjs`) and Worker threads exactly as for Vitest: the prototype hid only in `vitest-ci.cjs`, and only Vitest commands were recorded.
- The 33 G2 files and 14 G1 files not run: assigned by signature.
- G4's mechanism (where the inspector marker is written) was not traced.

## 4. Recommended row

| Task | Scope | Done when |
|---|---|---|
| ci-record-child-hooks `squeal ci record` gives the same pass or fail as the unrecorded command when tests start `node` children or open a SQLite store | (a) **Lock-safe evidence** (`src/runners/ci-runtime/evidence.cjs`): the hook never opens and closes a file its process already holds open; such a read takes no hash and cancels the path (`written`, as an unknown read through a descriptor does), so its test files are left out, never certified. A cheap check (descriptor scan cached per turn, or on `fs` reads only), measured. (b) **Hidden recording** (`children.cjs`, `vitest-ci.cjs`, `node-test-ci.cjs`, `observe/spawn.cjs` under `ci record` only): after the hooks load, each process and Worker restores `NODE_OPTIONS` to the exact value its spawner passed (unset and `""` apart) and removes the `SQUEAL_CI_*` and `SQUEAL_OBSERVE` values `ci record` added; the spawn wrappers keep their settings from load time and still put both into every child; a nested `ci record` still withholds. (c) The hook's wrappers keep the wrapped function's text; the hook's own files are written through `fs` taken before any wrapper. (d) Out of scope: the daemon's recorder (same visibility, its own row if wanted); non-Node programs still see `NODE_OPTIONS`. | A fixture project's tests that compare a Node child's `NODE_OPTIONS`, env names, `execArgv` and stderr, with and without an env of their own, pass recorded as unrecorded, and the part still holds the evidence and observed reads of what those children load; a recorded process holding a SQLite write lock keeps it (two-process test, rollback and WAL); a recorded daemon fixture serves; `test/daemon/serving`, `unused-stop`, `busy-writes`, `test/runners/node-test/adapter-preload`, `test/code/gate/collect-prepare`, `test/runners/node-test/ci-record` pass under `ci record`; recording time on a named file set rises at most 10% over today; spec 018 states the rule and the non-Node limit, and `ci record --help` says it. |

Follow-up, not this row: restore recording in Squeal's workflow (`ae62bc7160`), running `test/runners/vitest/ci-inspector-watch.test.ts` and `test/runners/vitest/observe-fidelity.test.ts` unrecorded in their own step, then one recorded CI run to count what remains.

## 5. Spec sections to amend (spec 018)

- **D8**: the condition text and `ci record --help`: a recorded Node process and the Node processes it starts see the environment and arguments they were given; a program outside Node sees Squeal's preloads in `NODE_OPTIONS`, as under the daemon.
- **D9**: evidence is never taken by closing a file the process holds open; such a read cancels the path.
- **D31**: a path read while its process held it open is touched.
- **D34**: the remaining risk adds nothing; name the non-Node visibility as an outcome difference, not a soundness one.
- D20.2 says Squeal never fails the user's CI; a sentence there that recording does not change a test's outcome, with D8's limit, would make the promise testable. D39 is not affected.

## Sources

- CI run 48793677443, `gh run view 48793677443 --log-failed`; branch `proposal/018-95-ci-proof` at `ae62bc7160` (`.github/workflows/ci.yml` lines 201 to 209).
- `src/runners/ci-runtime/children.cjs`, `evidence.cjs` (`contents`, `ofPath`, `pathsOf`), `evidence-hooks.cjs`; `src/runners/observe/recorder.cjs`, `spawn.cjs`; `src/runners/process/recorders.ts`; `src/runners/node-test/recorders.ts`; `src/core/store/open.ts`; `test/daemon/helpers.ts`; all at `83d3dca9ea`.
- `research/ci-proof-squeal-proposal.md`, "Revision for row 018-103"; `docs/board/proposed/ci-record-child-hooks.md`.
- Spec 018 D8, D9, D20, D30 to D34, D37, D39, D41.
- Probes: `probes/ci-record-child-hooks/`.
