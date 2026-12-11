# Wave 40: `ci record` passes and fails as the unrecorded command (row 018-107)

Use `/worker`. The human approved this row on 2026-12-11 (coordinator ee5e5c6c), after the research it asked for: "Research first", then "Approve the row". It is a correctness fix under spec 032's TypeScript maintenance mode: recording must not change whether a test passes.

Read first:
- `research/ci-record-child-hooks.md`, all of it. Section 4 is this row, section 3 is the evidence, and section 3.7 lists what is not yet determined.
- The prototypes in `research/probes/ci-record-child-hooks/`.
- Spec 018 D8, D9, D20, D31 and D34.

Hard rules:
- No repository path hardcoded in Squeal code or defaults.
- No credential read, printed or written.
- Never `npm install` or `npm ci`; this repository uses pnpm.
- Run tests directly under `timeout 600` with `--maxWorkers=2`.
- No local full suite.
- Never `pnpm run build`.
- Never commit absolute home paths.

Selection, export, carry-forward and proof stay runner-agnostic: the change is in the shared CI runtime (`src/runners/ci-runtime/`) and the two hook entries. Never weaken what an existing test checks.

Spec 032 freezes the key inputs, `KEY_FORMAT_VERSION`, the store schemas and the runner-host protocol. If `test/contracts/` exists on main when you start, its checks must still pass unchanged. If you think one must change, stop and report.

## Row `018-107`

**(a) Lock-safe evidence** (`src/runners/ci-runtime/evidence.cjs` and what it calls):
- The hook must never open and close a file its own process already holds open. Closing any descriptor drops that process's POSIX locks on the file, SQLite's included.
- A read of such a file takes no hash and cancels the path, as an unknown read through an already-open descriptor does today. Its test files are left out of the export and never certified.
- Find a cheap way to know which files are held. The research's per-hash `/proc/self/fd` scan cost about 14% of test time against about 9% today. Candidates are in 3.7: scan only on `fs` reads; cache the held set per event-loop turn and rescan when the descriptor count changes; a `/dev/fd` path on macOS.
- Measure the chosen check, and keep recording time within 10% above today's on a named file set.

**(b) Hidden recording** (`children.cjs`, `vitest-ci.cjs`, `node-test-ci.cjs`, `observe/spawn.cjs`, under `ci record` only):
- Once the hooks have loaded, each recorded process and Worker restores `NODE_OPTIONS` to the exact value its spawner passed. Unset and `""` are different values.
- It removes the `SQUEAL_CI_*` and `SQUEAL_OBSERVE` values that `ci record` added.
- The spawn wrappers keep their settings from load time and still put both into every child. Every Node process stays recorded.
- A nested `ci record` still withholds, as D9 says.
- Cover node:test's hook entry (`node-test-ci.cjs`) and Worker threads, not only Vitest. The research prototyped Vitest only.

**(c) Two smaller fixes:**
- The hook's wrappers keep the wrapped function's source text.
- The hook writes its own files through `fs` functions taken before any wrapper (cause group G4). Trace where its inspector marker is written.

**Out of scope:**
- The daemon's own recorder (`src/runners/observe/recorder.cjs`), which has the same visibility limit locally.
- Non-Node programs: a shell still sees `NODE_OPTIONS`.

**Tests:**
- A fixture project whose tests compare a Node child's `NODE_OPTIONS`, env names, `execArgv` and stderr, with and without an env of their own. Each passes recorded as unrecorded. The part still holds the evidence and observed reads of what those children load. Start from the research's `user-project` probe.
- A two-process test: a recorded process holding a SQLite write lock keeps it, in rollback-journal and in WAL mode.
- A recorded daemon fixture serves.
- These Squeal files pass when run under `ci record`, each tried recorded and unrecorded:
  - `test/daemon/serving.test.ts`
  - `test/daemon/unused-stop.test.ts`
  - `test/daemon/busy-writes.test.ts` (or the file the research names)
  - `test/runners/node-test/adapter-preload.test.ts`
  - `test/code/gate/collect-prepare.test.ts`
  - `test/runners/node-test/ci-record.test.ts`
- Each new test fails on main's code. Say so, with the command.
- The existing `test/ci/` and `test/runners/` recording tests still pass.

**Docs:**
- Spec 018 states the rule and the non-Node limit. Write the amendment text into your notes; the coordinator applies it to `spec.md`.
- `squeal ci record --help` says it.

**Verify:**
- Read `squeal status --wait 60000 <changed paths>`. Squeal's remote may be unreachable; if its results are unknown, say so and rely on direct runs.
- Run the touched tests on Node 26 and on Node 22.19: `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH pnpm exec vitest run <paths> --maxWorkers=2`.
- Lint and typecheck must be clean.
- Before finishing, check for leftover vitest processes you started.

**Notes:** `docs/specifications/018-ci-and-shared-results/tasks/018-107-notes.md`. Include:
- the cause each fix closes;
- the lock-check method and its measured cost;
- the recorded versus unrecorded results for the named files and the fixture;
- the spec amendment text.

**Worker effort:** high.

**Done when:**
- (a), (b) and (c) are committed with their tests;
- the named files pass recorded;
- recording time is within 10%;
- the touched tests pass on Node 26 and 22.19;
- the notes are committed on your task branch.

The coordinator amends spec 018, builds the candidate and later restores recording in squeal#370.
