# Wave 49 review: Jest recovery

## Verification

Reviewed on 2026-12-13 with `GIT_NO_REPLACE_OBJECTS=1`. Exact candidate:
`ace84ed8f3eb094a23aca0bf28fb20aa36366dfe`. Base:
`babb524180e8f9955ee7a56fa2a0ca7c786e0d5a`.

`git rev-parse HEAD refs/remotes/origin/cand/0.1.812` returned the candidate
twice. The short local branch name `cand/0.1.812` is absent; the remote-tracking
ref is present and correct. The tree was clean before writing this report.

Independent reviewer evidence:

- `pnpm install --frozen-lockfile`: exit 0. Lockfile up to date; 325 packages
  reused, none downloaded. No tracked change.
- `~/.codex/plugins/data/squeal-hearsay/bin/squeal hold -- pnpm exec vitest run
  test/evals/discovery-setup.test.ts -t 'rejects a d2|rejects an extra'`:
  exit 0, **2 passed, 9 skipped**, 1.15 s. Exercises the shipped CLI, the
  distinct Mocha rejection and the rejection of an additional problem.
- Focused affected result, using the session's absolute Squeal launcher:

  ```sh
  squeal status --wait 60000 \
    test/policy/checks-problems.test.ts \
    test/policy/checks-after.test.ts \
    test/cli/checks-config.test.ts \
    test/cli/setup/jest-runner-rejected.test.ts \
    test/contracts/policy/policy.test.ts \
    test/evals/discovery-setup.test.ts
  ```

  Exit 0: `Named test files at revision 0: no known failures; 6 test files,
  each with a current result, after 1.0 s.` The final read was after the probe
  hold ended. These are Squeal's current shared results, not six additional
  reviewer test runs. Whole-worktree coverage remained incomplete:
  **1892 of 2887 test files unknown**, known failures 0. The earlier broad
  source-path query returned exit 3 with 76 current and 1879 unknown among
  its selected files. Neither result is a full-suite pass.
- `squeal hold -- python3 /tmp/squeal-wave49-review-probe.py`: exit 0.
  Scratch probe compared the base's committed CLI with the candidate's committed
  CLI in 12 isolated copies of the discovery fixture, with private HOME/TMPDIR.
  **48 CLI invocations**: `checks` and `setup --check --json` on both commits.
  Cases: exact Jest, Mocha, `Jest`, trailing space, array, object, arbitrary
  private string, invalid moment, unknown key, runner plus lint, valid Vitest,
  invalid name. Exit statuses and setup effective checks matched. All setup
  problems and complete `checks` output matched after removing only the exact
  new hint and normalizing the executable path. Only exact Jest with otherwise
  valid fields received the hint. The private sentinel and `got ` were absent
  from every listing. Fixture file digests before and after matched.
- Static scope probe over `git diff --unified=0` for every changed plugin bundle:
  all changed lines belong to the validator, its generated declarations or the
  embedded version. No other generated behavior changed. Independently checked
  all **65** `plugins/codex-runtime/runtime.json` file digests and Git executable
  modes: no mismatch. This checkout uses group-writable file permissions; an
  initial comparison against filesystem permission bits instead of Git modes
  rejected them, then the tracked-mode comparison passed. No content discrepancy.
- Recursive old/new JSON comparison: the only changed discovery declaration
  path is `/tasks/d2-jest/setup/problems/0`. Git blob identities match for
  `evals/lib/discovery.mjs`, `evals/lib/discovery-grade.mjs`,
  `evals/discovery/d2-jest.txt` and `evals/bin/run-cell.mjs`.
- Read exact-commit CI using `gh run view 49171770004` and `gh run list
  --branch cand/0.1.812`. CI **49171770004** and Rust parity **49171770008**
  were still in progress at the final observation. CI's lint and typecheck steps
  had passed; its build and bundle comparison were pending. Rust **49171769971**
  and Private material **49171769894** had succeeded. All four name the exact
  candidate SHA. Full CI was not awaited.

Parent evidence supplied in the review brief, not rerun by this reviewer:
Rust fmt/clippy and 17 policy tests; frozen install; board check; local private
check with denylist unset; lint with 3 prior warnings and 2 infos; typecheck;
`prepare-version --check`; build without drift; 19 key/version tests; 3 targeted
TypeScript/bundle CLI parity cases; 176 focused tests on Node 22.19. The parent
owns completion of its broad affected wait and the remaining exact CI gates.
The passing Private material CI above is separate from the limited local check.

No reviewer bundle build, full suite, live subject, model judge, push, board edit
or child task. The requested diagnostic change does not alter hook delivery or
scheduling, so it requires no new performance comparison under process 6c.

## Verdict

**PASS** `ace84ed8f3eb094a23aca0bf28fb20aa36366dfe`.
Zero blockers, zero should-fix findings, zero nits. This review does not certify
the unfinished CI or model efficacy and does not authorize release.

## Blockers

None.

## Should-fix

None.

## Nits

None.

## What fits

- **019 D6 and the brief:** `policy-checks.ts:116` selects the hint only for
  exact string `"jest"`. The supported runner list and all acceptance rules
  remain unchanged. `name`, moment, shape and unknown-key failures keep their
  earlier precedence. Rejected groups remain rejected; valid siblings and
  dependent-group diagnostics are preserved. The probe confirms these properties
  against the base, beyond matching the new expected text.
- **Privacy and consumers:** the fixed hint precedes `, got `, which unchanged
  `src/cli/checks-config.ts` removes along with the value. The listing retains
  the reason, supported top-level setting and validated group name. The setup
  JSON retains the full loader problem under `config.problems`. The hint adds
  no config value interpolation or new write. The supported top-level `jest`
  project list is existing behavior; no public command, setting, default or
  reference entry needs to change under 005 D6.
- **032 D13/D15:** the Rust loader uses the same fixed hint and an exact string
  comparison (`Value`'s `PartialEq<&str>` checks `as_str()`). Other `one_of`
  callers pass an empty hint. The shared policy corpus covers a top-level Jest
  project, valid siblings, near-miss values, validation precedence and an
  `after` reference to the rejected group. `checks-rejected-jest` compares exit
  status and stdout bytes through the existing CLI parity harness. Its Rust
  gap is narrowly named and tied to board row 032-256 alongside 032-56;
  it does not claim that Rust already implements the command. No comparator
  was weakened and no frozen surface changed.
- **006 D11:** only d2's exact setup problem changes. The strict gate, prompts,
  answers and grading remain unchanged. Mocha and an extra problem still fail
  setup before a subject session. The old CLI necessarily disagrees with the
  new exact expectation; the README gives the older eval-runner commit and
  0.1.811 tag for reproducing that baseline rather than accepting both outputs.
  This is evidence for setup integrity, not a measured improvement in advice.
- **Integration scope:** version 0.1.812 is synchronized across the existing
  manifests, installer and generated bundles. Runtime manifest hashes match.
  There are no dependency, adapter, key, store, runner-host protocol or grader
  changes in the range. Bundle build reproducibility remains the parent's
  reported gate and pending exact CI evidence, not a reviewer rebuild claim.

## Inputs for the next wave

- Complete exact-commit CI and Rust parity before the coordinator's landing
  and release gates. Preserve the broad affected unknown counts as unknown
  until there is actual evidence.
- When Rust gains `checks`, row 032-256 must reproduce the safe Jest hint,
  rejection reason, group, effective checks and exit status; remove only its
  named gap when that case passes. Row 032-56 owns the broader command port.
- Any separately authorized Sonnet repeat must use the candidate's strict d2
  setup expectation with its matching CLI. Compare with the older baseline
  using the documented pinned runner; do not relax setup or change grading.
