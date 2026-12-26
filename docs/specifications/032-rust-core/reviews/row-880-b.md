FAIL 93b2002522a147b7aa7f754e09b3a0e1dacd9c6a

FAIL 40367c9ca315fb2c4531e967b8e27330fe0ffac5

Base `2be5fa625dd637b33752e0cde19461cd566d4b3e`. The first two commits
repair the original live case but still reuse its old pass on upgrade (B3).
The four commits together have three proven blockers. These verdicts cover
the pinned builds before any proposed version changes.

## Verification

Git replacements disabled. `git rev-parse HEAD` matched each detached build;
`git diff --check 2be5fa625d..93b2002522` was empty. On isolated Linux,
Node 26.13.0, `pnpm install --frozen-lockfile`, `pnpm run lint`, `pnpm run
typecheck` and `pnpm run build` exited 0 at each candidate, clean trees.
`cargo build --locked -p squeal-cli` exited 0 for all three. Live
`sha256sum /proc/<pid>/exe` matched the respective debug builds:

| Build | SHA-256 |
| --- | --- |
| Base | `a441412c82dd2e760fb7ee7e4ea1f10269bf32ff51c2606940b12dc572ac478b` |
| First two | `5f0e10191a034239070073325acee1926fb80e9f5029c28a5bfd11f50da1a948` |
| All four | `4732dd3f9dc2bf0ccec16a6fcf045631e8cba903946b77f03c597b323d1d5ea9` |

At the full head, `pnpm exec vitest run test/runners/jest/runtime/observe-runtime.test.ts test/runners/node-test/graph-tsconfig.test.ts`:
24 passed. `cargo test --locked -p squeal-cli --test cli -- run::nested_absent run::linked_outside --include-ignored --test-threads=1`:
5 passed. An earlier command put two filters before `--` and ran no tests.

## B3. Old observations survive the recorder change

Repeat the original `row-880.md` B1 with a control file. Ignore `sub/`,
initialize Git there, statically import `sub/x.mjs` exporting 1, and compute
`import('./sub/'+n)` for `n='opt.mjs'`, falling back to 1 on rejection. Assert
both values equal 1. Seed via `run --all --wait 30000` in this fixture only.

- Fresh: both candidates ran three file executions for two files on the first
  checkpoint, one more than base. Adding `sub/opt.mjs` exporting 2 made plain
  `node --test` and both candidates fail at the next check. Base stayed green.
- Upgrade: seed on base, stop, add that file, then open the same store on the
  full head. Plain Node failed. Squeal returned 0, `2 already current, 0 run now`.
  Named `status --wait 2000` returned 0 current. The two-commit build reopened
  the same store with the same wrong answer. Both kept key prefix `d6120b2a`
  and the only two file runs were the base runs.

`src/runners/node-test/runtime/recorder.cjs:92` cannot add a missing edge to
an execution that never happens. Invalidate evidence from the old recorder
before lookup, including inherited results. Repeat with base-seeded stores.

The full head also inherited wrong passes for computed loads through `sub ->
../out` after changing the external export from 1 to 2 with the daemon stopped.
Each plain runner failed. Each named status was 0 current. Vitest 5.0.3 and
Jest 30.2 reran the static reader only, keeping the computed `import('./sub/'+n)`
and `require('./sub/'+n)` keys `c2dd7413` and `9f49f76c`. Pytest 9.2 with just
the B1 dynamic reader and a control kept `071bc790` and ran nothing. With a
static reader too, base could not list pytest, so that variant proved no reuse.
Apply the same version check to observations consumed by these runners.

## B1 and B2. Fresh linked loads still reported current

Start with `sub -> ../out`. Seed green, change only the target from 1 to 2,
then compare the plain runner with `status --wait 2000 <file>`. Both examples
below failed plainly but returned 0 current in Squeal. The next checkpoint and
one after a restart skipped the failing file, confirmed in `runs`.

- **B1, pytest.** `rust/crates/squeal-engine/src/assembly/host/graph.py:135`.
  Empty `out/__init__.py`, `out/x.py` has `v=1`. `test_dynamic.py` sets
  `v=importlib.import_module('sub.'+'x').v` and asserts `v==1`. Include a
  control, a static `from sub.x import v` reader and one via a helper. Base
  refused this listing. Head withheld only the two static results. Preserve
  the runtime module path before resolving outside the worktree.
- **B2, Jest.** `src/runners/jest/runtime/observe-runtime.cjs:455`.
  `out/pkg/package.json` has `{"main":"lib/value.js"}`. That file sets
  `module.exports=1`. In `pkg.test.js` set `const n='pkg',v=require('./sub/'+n)`
  and assert `v===1`. Base also missed this case. The new basename check
  looks for `pkg/value.js`, missing `pkg/lib/value.js`. Match the resolved
  module against the link target directory and withhold the reader's result.

The full head withheld all five tested node:test readers and all three
Vitest readers. Unrelated controls remained current in every linked project.

## Cost in ordinary projects

For each candidate independently, seed 30 test files per runner, 15 importing
a common module and 15 controls. Stop between base, candidate, base, candidate.
Across all 120 files, zero `test_file_keys` changed, zero results lost, zero
additional executions. The initial `runs` counts stayed 30 for node:test, 1 for
Vitest, 6 each for Jest and pytest. Editing the common module took four runs
covering 15 files on base and on each candidate. There was no version bump in
the range. These costs do not predict the cost of a new version.

`squeal checks` listed no default test files here. `gh run list --commit <sha>`
returned `[]` for each candidate. No full repository suite, paired standard
benchmark, remote runner or container check in this narrow re-review.
