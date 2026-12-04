# Wave 42 narrow re-review

## Verdict and verification

**PASS** at `b48eff41c1bc0ac7e93ee04e8f82eb1f821bcdec` (`cand/0.1.749-r2`). **B0 S0 N0**. Prior blockers B1 and B2 are repaired by row `005-158`. No new findings in the repair delta.

Base: `4dd0c14191ab91c0730ef1746e5cd287bbeea591` (`origin/main`, 0.1.748). Re-review delta: `f3def613b5906a4b2fea29dc97de5d2ad33a0ab3..b48eff41c1bc0ac7e93ee04e8f82eb1f821bcdec`. `git rev-parse HEAD` returned the requested candidate, and the worktree began clean. Read the prior `reviews/wave-42.md` first, then process, vision, styleguide, board, spec 005 and its amendment log, Wave 42 brief, and spec 027 D4.2. The settled row `005-157` is unchanged and was not re-prosecuted.

Independent verification ran in owned boat.dev sandbox `bx_g4urq7rn`, with the exact candidate, base, repair-history Git objects and 0.1.748 release tree preserved. The checkout was clean before verification and after rebuilding all committed bundles. pnpm: `12.15.0`. No full suite was run locally or requested through Squeal.

| Command | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0 in the review worktree and boat checkout; lockfile unchanged. |
| `pnpm run lint` | Exit 0 on Node 26.13.0 and 22.19.0. Node 26: `Checked 4869 files in 8s. No fixes applied. Found 3 warnings. Found 2 infos.` Node 22: 4863 files in 6 s, same warnings/infos. Diagnostics are in unchanged test files. |
| `pnpm run typecheck` | Exit 0 on Node 26.13.0 and 22.19.0. |
| `pnpm run build` | Exit 0 on Node 26.13.0. `git diff --exit-code` exited 0; `git status --porcelain --untracked-files=all` printed nothing. All five CLI bundles and Codex runtime metadata reproduce at 0.1.749. |
| `pnpm run check:version origin/main` | Exit 0: `version bump: 0.1.748 -> 0.1.749, ok`; `adapter version: 1.0.4 -> 1.0.4, ok`. |
| `pnpm run check:board` | Exit 0: `board: 154 files, 324 open and Triage rows, ok`. Rows `005-156` to `005-158` correctly remain in review. |
| `pnpm run check:private` | Exit 0: `private: 2911 added lines in 75 files over 4dd0c14191ab91c0730ef1746e5cd287bbeea591, ok`. Sandbox warning: `SQUEAL_PRIVATE_DENYLIST is empty; the private denylist rule is skipped`. Exact-SHA Private material CI passed with its configured environment. |
| Targeted Vitest command below, Node 26.13.0 | Exit 0: **4 files, 69 tests passed**, 7.02 s. |
| Targeted Vitest command below, Node 22.19.0 | Exit 0: **4 files, 69 tests passed**, 7.55 s. |
| Squeal red/green proof below | Exit 0 on both Node versions: `proven: 2`, all other verdict counts 0, `dirty: []`. Red side ran both files; green side read passing results from the store. The independent 69-test runs above also passed at this exact candidate on both Node versions. |

The explicit test runs implement the task's Node-version gate:

```sh
pnpm exec vitest run --maxWorkers=2 \
  test/cli/container-blocked.test.ts test/cli/checks.test.ts \
  test/keys/key-format.test.ts test/version-sensitive.test.ts
```

Red/green used the committed plugin CLI and temporary checkouts, preserving the reviewed tree. Each Node version ran the command once:

```sh
node plugins/claude-code/dist/cli/squeal.mjs proof \
  test/cli/container-blocked.test.ts test/cli/checks.test.ts \
  --base f3def613b5906a4b2fea29dc97de5d2ad33a0ab3 --case source \
  --source src/cli/checks-text.ts --source src/cli/named-print.ts \
  --source src/cli/status-paths.ts --source src/cli/status-wait-lines.ts \
  --source src/cli/wait/named-types.ts --source src/cli/wait/named.ts \
  --source src/cli/wait/snapshot.ts --timeout 600 --json
```

Both reports identify red code as `f3def613b5906a4b2fea29dc97de5d2ad33a0ab3`, red tests as the reviewed candidate, and green code/tests as the reviewed candidate. They report two actual red file runs, assertion evidence for both files, and passing stored green results. Node 26 took 24.881 s; Node 22 took 30.732 s. Their red sides fail exactly the eight new public-status cases and four unlisted-owner cases; no other test fails. An earlier invocation through unbundled `dist/cli/index.js` exited 3 with zero runs because that layout lacks the coverage provider. It supplied no proof; the shipped-bundle command above resolved that verification limitation.

Squeal was read through the session's supplied absolute launcher, abbreviated here as `squeal`. `squeal checks` lists default edit-triggered tests; typecheck, build and excluded `test/e2e/**` remain outside its coverage. After the frozen install, this targeted read exited 0:

```sh
squeal status --wait 60000 \
  test/cli/container-blocked.test.ts test/cli/checks.test.ts \
  test/keys/key-format.test.ts test/version-sensitive.test.ts
```

```text
Revision: 0
Run asked: test/keys/key-format.test.ts was unknown with nothing queued, so this wait asked its one run at these inputs
Named test files at revision 0: no known failures; 4 test files, each with a current result, after 26.4 s.
Worktree: known failures 0; not current: 542 of 2618 test files (542 unknown).
Nothing left runs by itself; waiting again changes nothing.
```

The remaining 542 unknown files are unverified, not a full-suite pass or findings against this delta.

Exact-SHA CI:

- [Private material, run 47368741029](https://github.com/hearsay-tools/squeal/actions/runs/47368741029): **success**, `headSha` exactly `b48eff41c1bc0ac7e93ee04e8f82eb1f821bcdec`.
- [CI, run 47368741190](https://github.com/hearsay-tools/squeal/actions/runs/47368741190): **in progress**, `headSha` exactly `b48eff41c1bc0ac7e93ee04e8f82eb1f821bcdec`. Node 24 lint/typecheck/version-sensitive and Node 26 version-sensitive jobs passed; all six Node 22 shards are still running. Full-suite evidence remains **unverified**, not a finding against the repair. Release still requires passing full-suite CI for its exact commit.

No benchmark comparison is required by process step 6c: this repair changes CLI selection context, rendering and default-block visibility, with no store, daemon, scheduler, hook or delivery behavior change.

## Prior B1: repaired

Source inspection accounts for every `selectNamedFiles` call in production:

1. `src/cli/status-paths.ts:37` resolves `options.env ?? io.env ?? process.env` and passes it into `readNamedSnapshot`; its forwarding wrapper retains the options. `wait/snapshot.ts:96` carries `options.env` to `readOnce`, whose default remains `process.env`, and its selection call passes `env` as argument eight, leaving the stored-closure default intact.
2. `src/cli/named-print.ts:259` resolves the same environment and passes it through `waitForNamed` and the existing status-wait forwarding chain. `wait/named.ts:101` retains the direct-call default; both its initial selection at line 121 and unseen-reader lookup at line 136 pass the same `env` as argument eight.
3. `wait/named-types.ts` declares optional `env` on both options types. Existing callers without it keep their prior process-environment behavior.
4. `src/cli/status-wait-lines.ts:258` passes `command` from `namedLine` into `pathsText`. `printNamed` already obtains that command from the invocation's environment and uses it for text and JSON-side guidance.

The eight new public-command cases in `test/cli/container-blocked.test.ts:183` exercise snapshot/wait, text/JSON, and both directions of process-versus-invocation consent. They assert the invocation's settings path and consent, consented-but-unlisted wording, and the non-default Codex command in the final verdict. JSON cases assert the serialized `selection.paths[].container` facts. The fixture records a completed listing and leaves the configured container test unlisted; no Docker or discovery subprocess is needed.

On both Node versions, Squeal's red side reports all eight new cases failing on assertions. Text cases expose the wrong consent reason and bare `squeal` guidance; JSON cases expose the process settings path and consent instead of the invocation's. The repaired file's 15 tests pass in each independent targeted run. B1 is closed.

## Prior B2: repaired

`src/cli/checks-text.ts:86` computes the group's unlisted owners before deciding visibility. The default block is retained when `owned.length > 0`, even with zero listed files and explicit checks. It receives those owners in `groupBlock`, so it prints `Test files now: 0 (excluding unlisted container projects: <project>)`. With no unlisted owners, the prior visibility condition is unchanged.

The four new public `main(["checks"], io)` cases in `test/cli/checks.test.ts:594` reach `checksCommand` and cover pytest and node:test projects, each consented and unconsented, with an explicit Vitest `unit` check owning every listed file. They require a separate default `tests` block with its zero count and exclusion annotation, and prohibit a fabricated last result. A fifth case checks that listing the pytest project's files removes the annotation. The existing explicit-checks test still requires the empty default block to disappear when no unlisted project owns it.

On both Node versions, Squeal's red side reports exactly the four pytest/node:test × allowed/not-allowed cases failing on their missing default-block assertion at `checks.test.ts:621`. The prior output has `unit` and generic readiness text but no `tests` block. The repaired file's 35 tests pass in each independent targeted run, including prior visibility and listed-project behavior. B2 is closed.

## Blockers, should-fix and nits

None. Unavailable verification remains explicitly unverified.

## What fits and inputs for the next wave

Every delta since the first candidate is accounted for: seven CLI source/type files, two regression-test files, five rebuilt CLI bundles, Codex runtime hash metadata, and the board's repair-row/status update. The prior findings file is outside product review scope. The bundle diffs implement the same environment, command and visibility repairs; the clean rebuild confirms no extra generated changes. Setup skill mirrors, their tests and the fixed Codex plugin have empty diffs from the first candidate.

Spec 027 D4.2 remains intact: the repair supplies environment context to the existing read-only consent lookup, and changes no Docker guard or execution path. No dependency, store schema or key format changes. No further repair row is needed. The coordinator owns landing and board transitions; release requires passing full-suite CI for its exact release commit.
