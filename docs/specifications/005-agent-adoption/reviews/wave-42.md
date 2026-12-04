# Wave 42 review

## Verdict and verification

**FAIL** at `f3def613b5906a4b2fea29dc97de5d2ad33a0ab3` (`cand/0.1.749`). **B2 S0 N0**: two proven blockers in row 005-156. Row 005-157 meets its requirements.

Reviewed range: `4dd0c14191ab91c0730ef1746e5cd287bbeea591..f3def613b5906a4b2fea29dc97de5d2ad33a0ab3`. `git rev-parse HEAD` returned the requested candidate; `origin/main` returned the stated base. The review began on a clean tree. Inputs: process, vision, styleguide, board, spec 005 and its amendment log, spec 027 D4.2, and `tasks/wave-42.md`. No product edits were made.

Heavy verification ran in fresh boat.dev sandbox `bx_zkqkqdkb`, with the exact Git objects and base ref preserved. Its checkout was clean before verification, after the build, after both targeted runs, and after the independent probes. Toolchain: pnpm `12.15.0`, Node `26.13.0` and `22.19.0`. No local full suite was run.

| Command | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0 in the review worktree and boat checkout; lockfile unchanged. |
| `pnpm run lint` | Exit 0 on Node 26 and 22.19. Three warnings and two informational diagnostics in unchanged test files; no fixes applied. |
| `pnpm run typecheck` | Exit 0 on Node 26 and 22.19. |
| `pnpm run build` | Exit 0 on Node 26. Subsequent `git diff --exit-code` exited 0 and `git status --porcelain` printed nothing. Bundles reproduce. |
| `pnpm run check:version origin/main` | Exit 0: `version bump: 0.1.748 -> 0.1.749, ok`; `adapter version: 1.0.4 -> 1.0.4, ok`. |
| `pnpm run check:board` | Exit 0: `board: 154 files, 323 open and Triage rows, ok`. Both reviewed rows are marked review. |
| `pnpm run check:private` | Exit 0: `private: 2449 added lines in 68 files over 4dd0c14191ab91c0730ef1746e5cd287bbeea591, ok`. The sandbox warned that `SQUEAL_PRIVATE_DENYLIST` was empty and skipped that rule. Exact-SHA Private material CI passed with its configured environment. |
| Targeted Vitest command below | Exit 0 on each Node version: **9 files, 133 tests passed**. Node 26 duration 23.14 s; Node 22.19 duration 19.48 s. |

The explicit test runs were required by this review's Node-version gate:

```sh
pnpm exec vitest run --maxWorkers=2 \
  test/cli/container-blocked.test.ts \
  test/cli/checks.test.ts \
  test/cli/setup/plan.test.ts \
  test/cli/run-group-narrow.test.ts \
  test/harness/setup-skill.test.ts \
  test/keys/key-format.test.ts \
  test/version-sensitive.test.ts \
  test/harness/codex/packaging/skill-description.test.ts \
  test/harness/antigravity/plugin-schema.test.ts
```

Squeal was read through the session's absolute launcher, abbreviated below as `squeal`. `squeal checks` reported the default edit-triggered test group, with typecheck, build and excluded `test/e2e/**` outside its coverage. The initial source-path wait selected 656 files: 70 current/pass, 586 unknown, exit 3. Those unknown results are unverified, not failures.

The final `squeal status --wait 60000` naming the nine test paths above exited 0:

```text
Revision: 0
Run asked: 7 test files were unknown with nothing queued, so this wait asked one run of each at these inputs
Named test files at revision 0: no known failures; 9 test files, each with a current result, after 12.9 s.
Worktree: known failures 0; not current: 679 of 2618 test files (679 unknown).
Nothing left runs by itself; waiting again changes nothing.
```

Exact-SHA CI at final inspection:

- [Private material, run 47365324796](https://github.com/hearsay-tools/squeal/actions/runs/47365324796): **success**.
- [CI, run 47365324726](https://github.com/hearsay-tools/squeal/actions/runs/47365324726): **in progress**. Node 26 version-sensitive and Node 24 lint/typecheck/version-sensitive passed; all six Node 22 shards were still running. Full-suite evidence remains **unverified**, not a finding against the wave. Release still needs passing full-suite CI for its exact commit.

No benchmark comparison was supplied or run. This range changes CLI reads/rendering, setup planning and skill text, with no store, daemon, scheduler, hook or delivery behavior change requiring process step 6c's area comparison.

## Blockers

### B1, proven: status callers discard the new consent environment and verdict command

**Changed boundaries:** `src/cli/named-selection.ts:126` and `:212`; `src/cli/named-path-lines.ts:91` and `:106`. Missing integration: `src/cli/wait/snapshot.ts:118`, `src/cli/wait/named.ts:119` and `:134`, and `src/cli/status-wait-lines.ts:258`.

The brief requires: "Thread optional `env: NodeJS.ProcessEnv = process.env` into `selectNamedFiles` (from `snapshot.ts` and `named.ts` where `io.env` is available)" and "Pass `command` into `pathsText` where available". The helpers gained these arguments, but the status call chain does not supply them.

A standalone probe outside the clean candidate checkout called the built public `namedSnapshotCommand` and `namedWaitCommand`, without mocks or candidate edits:

1. Make a temporary worktree with a listed non-container test file and an unlisted container pytest file `tests/test_a.py`, project `backend-py`, target `backend`.
2. Record the completed listing and a scan time later than the file's creation, so the file is `not-run` rather than pending discovery.
3. Write consent for `backend` under a separate XDG config directory. Pass that directory in `io.env.XDG_CONFIG_HOME`, with `io.env.CODEX_SESSION_ID` set. The process's own config has no consent.
4. Ask each status command for JSON, with a short deadline and a sync that reports unsupported. No daemon or Docker is started.

Observed on both public commands:

```text
direct blockedContainerForPath(..., io.env).allowed: true
selection.paths[0].container.allowed: false
selection.paths[0].container.settingsPath: ~/.config/squeal/containers.json
stderr container guidance: ... (not allowed in ~/.config/squeal/containers.json); ... `squeal setup` ...
```

The actual settings path should be the supplied XDG directory, and `allowed` should be true. The text should say consented but unlisted. `retry` and `checks` already use `io.env`, so status can contradict their consent answer for the same invocation context. This is a new false machine-readable fact, violating the row's accurate-status goal and the vision's trustworthy-state rule.

The same probe proved the command omission: other guidance on the same verdict uses the Codex command, but the new container clause uses bare `squeal setup`. With consent read from the process environment, this also affects ordinary Codex usage; consented-but-unlisted guidance similarly falls back to bare `squeal status` and `squeal checks`. `namedLine` already receives the correct command but calls `pathsText(selection)`.

**One-worker fix:** carry `io.env ?? process.env` through the public snapshot/wait options to every `selectNamedFiles` call, including the unseen-reader lookup. Pass `command` from `namedLine` to `pathsText`. Keep defaults for direct callers. Add public-command tests for snapshot and wait, text and JSON, with differing process/IO XDG config directories, and a non-default command assertion at the verdict renderer. The existing new tests call `selectNamedFiles` and `pathsText` directly with the new arguments, so they cannot catch this missing wiring. Rebuild committed bundles after repair.

### B2, proven: the default tests group hides its unlisted-container annotation at zero listed files

**Location:** `src/cli/checks-text.ts:86` to `:91`, interacting with `defaultShown` at `:125` to `:129`.

The brief requires that a test group which would own unlisted container projects annotate `Test files now: N (excluding unlisted container projects: ...)`. The new `unlistedOwners` map finds those projects, but group visibility still uses only the listed-file count. A default `tests` group with zero listed files disappears whenever explicit checks exist, before `groupBlock` can print its exclusion annotation.

The independent clean-checkout probe used this valid config:

```json
{
  "checks": [{ "name": "unit", "runner": "vitest", "at": "edit" }],
  "containers": { "backend": { "image": "demo" } },
  "pytest": [{
    "name": "backend-py",
    "include": ["tests/test_*.py"],
    "container": "backend"
  }]
}
```

The store lists one Vitest file owned by `unit`, and no `backend-py` file. Local consent allows `backend`. Calling the built `checksCommand` returns only:

```text
unit
  Selects: Vitest test files
  Test files now: 1
  ...
Containers: backend allowed; Squeal never builds or pulls its image.
```

There is no `tests` block, no `backend-py` name, and no `excluding unlisted container projects` annotation. The configured pytest project remains invisible in the check counts, preserving the problem this row must fix. The issue also occurs without consent, although the generic target readiness line then at least says that its files stay unknown.

**One-worker fix:** retain a default test-group block when it owns unlisted container projects, even if its store count is zero. Print `Test files now: 0 (excluding unlisted container projects: backend-py)`. Preserve prior visibility when there are no unlisted projects. Add a public `checksCommand` test with an unrelated explicit group owning every listed file and an unlisted container project falling to the default group. Cover consented and unconsented targets, and both pytest and node:test ownership. Rebuild committed bundles after repair.

## Should-fix and nits

None. CI still running and the local private-denylist limitation are unverified evidence, not findings.

## What fits

- **Spec 027 D4.2 is preserved.** The added container classifier reads policy and consent only. `consentFor` resolves Git layout and reads `containers.json` and remote URLs from files. It does not start Docker. No guard, runner-host or execution route changed. `checksCommand` remains synchronous, using store/policy/config reads without a new subprocess or `git ls-files`.
- Container pytest and node:test matching uses project-relative include minus exclude. Direct helper tests prove project/target/consent metadata, consented-but-unlisted wording, and the original non-container shape and wording. `NamedPath.container` is additive and is serialized by the existing JSON payload. B1 concerns its public-call context, not its shape.
- `retry` receives `io.env` and names blocked projects after its existing missing-file, setup-failure, outage and pending-listing handling. Narrow run receives `io.env`, separates blocked container paths from ordinary unmatched paths, and retains existing selection/exit behavior. Existing narrow-run tests pass on both Node versions.
- Store-backed warmup retains the daemon's listed run count, counts distinct tracked unlisted container paths and sorts targets. Existing tests prove added fields/text and omission at zero. An independent partial-listing probe supplied two tracked container files with one already listed: output was exactly `{"source":"store","testFiles":1,"paths":1,"withoutCurrentResult":1}`, with both new fields absent as requested. Non-store behavior remains on its prior branch.
- Visible `checks` blocks correctly annotate unlisted projects and retain bare counts when appropriate. B2 concerns suppression of a default block before rendering.
- All three setup skill mirrors have **4,991 characters and bytes**, with SHA-256 `f5e26ae8af7e4235472ac283dadb8a634edd458758c5c4a6067ba7b46cb48514`. Their complete frontmatter, including exact `name:` and `description:`, is byte-identical to the base. The frozen `plugins/codex/seed/**` and fixed `plugins/codex/skills/setup/SKILL.md` have an empty diff.
- The skill adds wrapper/`project.json` discovery, Compose env-file guidance, every `depends_on` service including mocks, build and DB prerequisites, broad `COPY` keying, and extra lint-tool preservation. Existing assertions remain; setup, Codex description and Antigravity schema tests all pass on both Node versions.
- No runtime dependency, persistence format or key-format drift was introduced. Both key-format and version-sensitive guards pass.

## Inputs for the repair wave

One worker can repair both CLI integration gaps. Extend ownership to the public snapshot/wait option and command modules, `wait/{snapshot,named,named-types}.ts`, `status-wait-lines.ts`, the existing new CLI tests, and generated bundles. Leave row 005-157's settled skill text alone.

Read consent from the invocation's environment before creating `NamedPath.container`; serialize that fact unchanged. Render the verdict with the same command already used by the rest of the status response. For `checks`, compute potential ownership before deciding whether a default group is visible. Neither repair needs Docker, discovery subprocesses, a store write, or any full-suite review run. Repeat the discriminating public-call tests on Node 26 and 22.19, then lint/typecheck/build, version/private/board guards, targeted Squeal status, and exact-candidate CI inspection. Full-suite CI is still outstanding for this reviewed SHA.
