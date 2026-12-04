# Wave 40 review

## Verdict and verification

**FAIL** at `ebc318f36c03e2311176089bd68d4c82f1812a7f` (`cand/0.1.746`). **B1 S0 N1**: one proven CI/private-material blocker, no should-fix findings, one proven board-state nit. No product correctness blocker found in rows `005-150` and `005-151`.

Reviewed range: `f85c7a7eafdbfc552901319a0b9542631624c920..ebc318f36c03e2311176089bd68d4c82f1812a7f`. `git rev-parse HEAD` returned the requested candidate; `git rev-parse origin/main` and `git merge-base HEAD origin/main` both returned the base above. The review began on a clean tree. Inputs: process, vision, styleguide, board, spec 005 D3, its amendment log, and `tasks/wave-40.md`.

Independent verification used a fresh boat.dev sandbox, a shallow clone at that exact candidate, pnpm `12.15.0`, and Node `26.13.0` and `22.19.0`. No local full suite was run. On **each** Node version, sequentially:

| Command | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0; lockfile unchanged. Also passed in the review worktree. |
| `pnpm run lint` | Exit 0; 3 warnings and 2 informational diagnostics in unchanged test files, no fixes applied. |
| `pnpm run typecheck` | Exit 0, no errors. |
| `pnpm run build` | Exit 0. `git diff --exit-code` exited 0 and `git status --porcelain` was empty after the build and after tests. Committed bundles reproduce on both versions. |
| Targeted Vitest command below | Exit 0; **14 files, 141 tests passed** on each version. Duration 15.27 s on Node 26 and 18.37 s on Node 22.19. |

```sh
pnpm exec vitest run --maxWorkers=2 \
  test/cli/setup/plan.test.ts \
  test/cli/setup/plan-runners.test.ts \
  test/cli/setup/candidates.test.ts \
  test/harness/setup-skill.test.ts \
  test/harness/skill-pools.test.ts \
  test/harness/codex/packaging/skill-description.test.ts \
  test/harness/antigravity/plugin-schema.test.ts \
  test/cli/install-sh.test.ts \
  test/cli/install-sh-uninstall.test.ts \
  test/cli/install-sh-pi.test.ts \
  test/cli/install-sh-pi-update.test.ts \
  test/cli/install-sh-opencode.test.ts \
  test/cli/install-sh-opencode-update.test.ts \
  test/cli/install-sh-codex.test.ts
```

These independent runs were explicitly required by the review brief, including the Node floor. Squeal's session launcher was used for `checks` and `status`. Initially no dependencies were installed and the remote was dormant. After frozen install, `squeal status --wait 60000 src/cli/setup/plan.ts src/cli/setup/runners.ts src/cli/setup/format.ts src/cli/setup/candidates.ts test/harness/setup-skill.test.ts install.sh` reported 389 selected files current/pass and 4 unknown: warmup and unit-isolation had never run at their inputs, lifecycle and Codex latency awaited another worktree's same-key run. Exit 3; no complete affected-set verdict claimed. A subsequent `squeal status --wait 60000` naming the 14 test paths above exited 0: **all 14 current, no known failures** at revision 0. The whole worktree still had 62 of 2616 files unknown; that is unverified coverage, not a finding or a full-suite pass.

CI for the exact reviewed SHA:

- [Private material, run 47327381426](https://github.com/hearsay-tools/squeal/actions/runs/47327381426): **failure**, B1 below.
- [CI, run 47327381702](https://github.com/hearsay-tools/squeal/actions/runs/47327381702): **in progress** at the final inspection. Node 24 lint/typecheck/version-sensitive and Node 26 version-sensitive jobs passed; the six Node 22 shards were still running. Full-suite evidence remains unverified. A release must have passing full-suite CI for its exact release commit.

`git diff --check f85c7a7eaf..HEAD` exited 0. No store, daemon, scheduler, hook or delivery behavior changes in this range, so no benchmark comparison is required by process step 6c.

## Blockers

### B1, proven: the new wave brief fails the private-material guard

**Location:** `docs/specifications/005-agent-adoption/tasks/wave-40.md:3`.

The new line includes an absolute home checkout path. Styleguide, Agent work: "Never commit absolute home paths (write `~`)"; the same rule states that `check:private` fails a push adding one. Exact-candidate CI proves this is an active failure:

```text
private: docs/specifications/005-agent-adoption/tasks/wave-40.md:3: holds an absolute home path
private: 1 problem(s) in the lines added over f85c7a7eafdbfc552901319a0b9542631624c920
Process completed with exit code 1.
```

Local reproduction on the clean reviewed candidate, `pnpm run check:private f85c7a7eafdbfc552901319a0b9542631624c920`, also exited 1 with that same single path problem. It warned that the local private denylist was empty and skipped only that separate rule; CI supplies the denylist and independently reported the same absolute-path failure.

**Repair:** replace the absolute checkout path with `~/projects/cezar`, or omit the incidental checkout path. Change only that documentation line; do not broaden `.private-allow`. Re-run `pnpm run check:private f85c7a7eafdbfc552901319a0b9542631624c920` and the candidate's Private material CI. This is a one-line coordinator repair, with a narrow re-review of the delta.

## Should-fix

None.

## Nits

### N1, proven: the board still describes the implementation workers as running

**Location:** `docs/board/active/005-agent-adoption.md:51` and `:52`.

Both rows say `running`, although their implementation commits are already integrated into this review candidate. Process step 5 requires completed rows to move verbatim to the archive. The coordinator should record the review state and archive the completed rows with the landing, naming the final review and CI evidence. This does not block the product judgment. The reviewer made no board edits.

## What fits

- `PlanNodeTestProject` now carries required `argv` from both policy-loaded and seeded entries. `readRunners` emits only non-empty `argv` and `exclude`, preserving omission for empty values. The configured and seeded paths are covered by CLI-level JSON assertions; the seeder itself produces no `exclude` field. Existing plan-runner tests pass.
- `lintLines` prints `(no config)` precisely when an installed tool has no config files. Installed/configured, absent/configured and absent/unconfigured formatting remain on their existing branches. The new test exercises real plan detection and text output together.
- `slowScripts` applies the four exact directory segments before script parsing. Root and ordinary workspace scripts remain, and the fixture regression retains the real root/workspace unresolved scripts. The extraction preserves the previous known-test-file boundary and leaves candidate grouping unchanged.
- The new policy rows match `DEFAULT_POLICY` and the relevant types in `policy.ts`, `policy-jest.ts`, `policy-containers.ts` and `check-groups.ts`: lint defaults, shared defaults, the Jest entry fields and warm-worker limit, container defaults and consent, node:test/pytest container fields, pytest slots, denyWhenCurrent, slow rank, daemon unused exit and Node selection. Check-group runners remain `vitest`, `nodeTest` and `pytest`; this wave does not invent a Jest group selector.
- All four runtime `policy.md` mirrors are byte-identical (SHA-256 `92379be7ceb51f8171c2b5202e6d38e016d2fc86052f745caa48db9de7b3e85d`). All three runtime setup-skill mirrors are byte-identical (SHA-256 `bca8cb2a7b477a1467491df1988ef7b5d315cf53b8734c77a931afa1d46a97d5`), at 4937 characters. The fixed bridge description still matches, verified by the packaging test.
- `git diff --name-only f85c7a7eaf..HEAD -- plugins/codex/seed plugins/codex/skills/setup/SKILL.md` produced no output. Frozen seed and fixed bridge are untouched.
- The setup skill now names the JSON gap fields, supports creating a config where mechanical wiring writes none, calls out remote/CI clues, explains the untracked-file exception, requests direct glob checks and shows untracked files via `git status --short`.
- A throwaway greenfield Git repository with no daemon/store, an untracked valid config, and unmatched `inputs`/`coverage.exclude` globs confirmed the new guidance through the rebuilt Node 26 CLI: `setup --plan --json` exited 0 with `config.problems: []`; `setup --check` exited 1 with only the untracked-config Outdated item; `checks` exited 0 without checking those glob matches. The scratch repository was deleted.
- The version and install pin are both `0.1.746`; install-sh tests pass on both supported verification versions. No product files were edited during review.

## Inputs for the next turn

Repair B1 and submit the documentation delta for narrow re-review. No implementation repair wave or interface change is needed from this review. Keep the existing `nodeTest` empty-field omission contract, runtime-mirror equality, fixed Codex description and frozen-seed boundary. Finish the candidate CI observation, resolve any actual failures, and attach its final exact-SHA result before landing/release decisions. Archive the board rows as described in N1. The requested subsequent greenfield trial belongs to the coordinator's follow-up; this review's small probe verifies the documented CLI caveat, not a full agent trial.
