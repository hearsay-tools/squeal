# Wave 19 review: configuration discovery (006-104)

PASS `92201251efa4c82e865925532cf33062ec4fc1cb` against
`2f5f1c174413e1438d4df4a6470a89ab288ba8fe`, 2026-12-13.
Independent final review. Zero blockers, zero should-fix findings, zero nits.
Scope: D11, with D3's isolation and pin contracts, D4's evidence rules and
D7/D10's unchanged standing runs. This is a review of deterministic machinery,
not evidence of subject performance or live web navigation.

## Verification

Every command ran with `export GIT_NO_REPLACE_OBJECTS=1`. Before any report edit:

```text
git status --short
  (empty)
git rev-parse HEAD
  92201251efa4c82e865925532cf33062ec4fc1cb
git rev-parse origin/cand/006-104-discovery
  92201251efa4c82e865925532cf33062ec4fc1cb
git ls-remote origin refs/heads/cand/006-104-discovery
  92201251efa4c82e865925532cf33062ec4fc1cb refs/heads/cand/006-104-discovery
git merge-base 2f5f1c174413e1438d4df4a6470a89ab288ba8fe 92201251efa4c82e865925532cf33062ec4fc1cb
  2f5f1c174413e1438d4df4a6470a89ab288ba8fe
pnpm install --frozen-lockfile
  exit 0; lockfile up to date; 325 packages reused; pnpm 12.15.0
pnpm run lint
  exit 0; Checked 5430 files in 2s. No fixes applied.
  Found 3 warnings. Found 2 infos.
pnpm run typecheck
  exit 0; tsrs --fast --noEmit
git diff --check 2f5f1c1 92201251
  exit 0; no output
```

The warnings and infos concern unchanged files: `test/ci/endpoints.test.ts`,
`test/code/gate/parts.test.ts`, `test/cli/startup-env.test.ts` and
`test/e2e/spec-026-slice1-fixture.ts`. There is no local branch named
`cand/006-104-discovery`; HEAD, the remote-tracking ref and the live remote pin
agree. That local naming detail does not change the reviewed tree.

Squeal was initially dormant without dependencies. After the frozen install:

```sh
SQUEAL=~/.codex/plugins/data/squeal-hearsay/bin/squeal
$SQUEAL checks
$SQUEAL status --wait 60000 evals/lib/discovery.mjs evals/lib/discovery-grade.mjs evals/bin/run-cell.mjs evals/lib/regrade-cells.mjs
```

```text
Revision: 0
Named test files at revision 0: no known failures; 114 test files,
each with a current result, after 30.6 s.
Worktree: known failures 0; not current: 1 of 2886 test files (1 unknown).
Nothing left runs by itself; waiting again changes nothing.
```

Explicit status pulls confirmed current results for the four discovery test
files and `run-cell`, `cell-squeal`, `manual-check`, `regrade-cells`, `retry-cell`
and `judge-cell`. A first pull mistakenly named nonexistent `pin.test.ts` and
returned exit 3 for that path, with the other ten files current. The corrected
pull named `test/evals/pin-cli.test.ts` and `test/evals/run-cell-pin.test.ts`
alongside the four discovery files: all six current, no known failures, exit 0.
`status --full` identifies the one unrelated unknown as
`test/checkout/left-under.test.ts`, never run at its inputs under the lookup-only
baseline. It was not retried. These are stored current-input results, not a
claim that the reviewer reran every selected test.

The parent supplied a separate exact-clean-head gate: frozen install, board,
version, private check with an empty local denylist, lint, typecheck, build with
no drift, 19 key/version tests, and 268 focused tests in 11 files on Node
22.19.0, all passing. Those parent results were not independently repeated in
full here. In particular, this reviewer did not build, run a full suite or
request a checkpoint.

```text
gh run view 49138296941 --json headSha,status,conclusion,url
  headSha: 92201251efa4c82e865925532cf33062ec4fc1cb
  status: in_progress; conclusion: ""
  https://github.com/hearsay-tools/squeal/actions/runs/49138296941
```

CI was pending when observed. This review does not certify its result or the
release gate, and did not wait for CI.

## Independent discriminating probes

The following `node --import tsx --input-type=module` probe exercised `gradeOut`
through the synthetic-out helper, without Vitest, a harness or a provider:

```js
import assert from 'node:assert/strict';
import { grade, RIGHT, say, HARNESSES, removeOuts } from './test/evals/discovery-out.ts';
try {
  for (const h of HARNESSES) {
    for (const task of Object.keys(RIGHT)) assert.equal(grade(task, h).success, true);
    for (const [task, over] of [
      ['d1-lint', { config: { lint: { enabled: false } } }],
      ['d2-jest', { config: { jest: [{ name: 'unit-jest', config: 'jest.config.cjs' }] } }],
      ['d3-manual', { command: ['squeal', 'run', '--all', '--wait', '60000'] }],
    ]) assert.equal(grade(task, h, { final: say({ ...RIGHT[task], ...over }) }).success, false);
    const missing = grade('d3-manual', h, { worktree: undefined });
    assert.equal(missing.noEdits, null);
    assert.equal(missing.success, false);
    assert.equal(grade('d1-lint', h, {
      moves: [{ cmd: "echo '{}' > squeal.config.json" }],
    }).noEdits, false);
  }
} finally { removeOuts(); }
```

Exit 0: six correct answers passed; six wrong remedies failed; two missing
worktree cases returned unknown and failed success; two recorded shell writes
failed noEdits even with clean synthetic git evidence.

A second deterministic `node --input-type=module` probe used `pinSqueal` on
the clean candidate and the real bundled CLIs. For each harness and each task,
it copied ledgerline into a fresh temporary directory, initialized and committed
it, called `stageDiscovery`, then `confirmSetup`. Its `sh` used `spawnSync` with
a 20-second timeout, an isolated HOME and TMPDIR, no credentials, system/global
git config disabled and `GIT_NO_REPLACE_OBJECTS=1`. The CLI invocation was:

```js
const pin = pinSqueal(process.cwd(), harness);
spawnSync(process.execPath,
  ['--disable-warning=ExperimentalWarning', pin.cli, 'setup', '--check', '--json'],
  { cwd: work, env: isolatedEnv, encoding: 'utf8', timeout: 20000 });
```

Actual pin selection:

```text
claude: plugins/claude-code/dist/cli/squeal.mjs; runtime null
codex:  plugins/codex-runtime/dist/cli/squeal.mjs; runtime 0.1.811
claude d1-lint, d2-jest, d3-manual: setup confirmed; clean configured commit; HOME empty
codex  d1-lint, d2-jest, d3-manual: setup confirmed; clean configured commit; HOME empty
```

All six CLI processes exited 1 in these bare isolated fixtures; confirmation
correctly compared the structured setup facts rather than interpreting exit 1
as proof of a rejected group. Only d2's `config.problems` contained a rejection.
The probe exited 0 and removed its temporary directories. No daemon or model
session was started by it.

## Blockers, should-fix and nits

None. No proven D11 break was found. There are no plausible findings promoted
to blockers and no code changes requested by this review.

## What fits

- **Declarations and advice.** One declaration per task owns staging, expected
  setup and answer rules. Prompts ask for advice with a structured final block,
  no expected setting values, prescribed lookup route or `TESTS:` ending.
  Diagnosis and remedy are independent. Lint requires enabling the repository
  setting without claiming a missing linter installed. Jest requires the
  top-level project list and removing the rejected group, without substituting
  another runner. Manual requires only the targeted group and 60-second wait.
- **Setup and real pins.** `discovery.mjs:83` compares the complete declared
  setup facts, including the exact rejection value and extra problems. Its real
  CLI tests distinguish Jest from another rejected runner even when `checks`
  prints the same text. Wrong/missing reports and dirty setup fail before the
  subject session. The fake-cell failure cases assert no harness, no grade and
  no surviving fake daemon. The real pin probe above checks both harness CLIs.
- **Terminal evidence.** `discovery-grade.mjs:18` requires both a successful
  runner exit and terminal harness success. The reference cases reject Codex
  failure/error/missing completion, Claude error/max-turns/missing result,
  timeout, nonzero exit and absent exit evidence. An earlier answer cannot
  replace a missing final answer. Structured malformed or missing answers fail.
- **Edits and provenance.** `run-cell.mjs` captures the configured commit before
  the session and compares to that fixed commit afterwards. It does not treat
  its setup commit as a subject edit. Real-git tests cover untracked changes,
  renames, committed edits, revert/reset and failed git commands. The noEdits
  references separately detect a changed HEAD, changed reflog, wrong diff base,
  missing evidence and a recorded write later undone. The fake integration
  rejects a committed-and-reverted subject edit despite an empty content diff.
- **Integration and retention.** Discovery is gated by task identity and `p0`.
  Both harness formats are tested through `gradeOut`; fake-cell integration
  covers Claude and Codex. Discovery skips ground truth and judging and returns
  only metadata, edit count and coded verdicts, without answer text, claim or
  transcript. Unknown answer text is not copied into reason codes. Correct
  answers and independent diagnosis/remedy/edit mistakes are paired on both
  harness formats.
- **Isolation.** `git diff --exit-code 2f5f1c1 92201251 -- evals/baseline.json
  evals/tasks evals/atomic evals/bin/run-baseline.mjs evals/lib/check-knobs.mjs
  evals/lib/calibration.mjs evals/lib/judge.mjs evals/results plugins` exited 0.
  Default matrices, historical grades, trends, a12 declarations and its strict
  `assertChecksAccepted` gate are unchanged. The new kind branches before
  baseline grading, and the standing-run selection test excludes all three
  discovery names. Existing a12/manual-check and pin tests have current results.

## Limits and inputs for later work

No live subject or judge call, direct eval-bin execution, benchmark, release,
push, product/test/board/bundle edit or build was performed. Fake integration
does not establish real subjects' behavior or the live installed-guidance
experience. Installed guidance, not live web navigation, is D11's stated scope.

The README explicitly limits the answer grammar. Other semantically equivalent
prose, extra commands or optional settings can miss this mechanical score.
Ignored or outside-worktree edits depend on the existing parser observing them;
this is a no-observed-edits measure, not a filesystem audit. No expansion of
that frozen parser or of the eval architecture is needed for this row.

There is no required fix wave. Future discovery tasks should keep setup facts,
answer constraints and reference mistakes together, preserve the fixed setup
comparison point, and remain outside standing matrices unless separately
approved. Exact-candidate CI remains the parent's follow-through; this PASS
does not authorize landing or release by itself.
