# Wave 48 narrow re-review

PASS `c7ea17bd2fed6cadd240f536038e1e1f651e34fb`. Zero blockers, zero should-fix findings, zero nits. Wave 48 B1, B2 and S1 are resolved.

## Verification

Reviewed `cand/005-48-reference-r2` at exactly the commit above, based on `7b073c2af86f7c7b16c155827e54562ebeaf39b2`, against 005 D6 and `tasks/wave-48.5.md`. Read the original report with `git show 71ad900ff4:docs/specifications/005-agent-adoption/reviews/wave-48.md`. This is a bounded re-review of its findings and the repair delta from `9c578607a770d1953596297f8d76f52885ec7ca2`, not a new review of intervening spec 010 work.

Paired website, read only: `~/projects/web/.ai/worktrees/squeal-discovery-6168`, `7e03f761757bf393996565657c10787a04cae29d..6f7bf472a9307429c09e831d401b584ff2ead90f`. Both HEADs matched the brief; both trees were clean before review. Every shell inspection used `export GIT_NO_REPLACE_OBJECTS=1`. Only this report was edited. No build, push or full suite was run by this reviewer.

Independent checks:

| Command or probe | Actual result |
| --- | --- |
| `git rev-parse HEAD`; paired web `git rev-parse HEAD`; both `git status --short` | Exact pinned commits; clean trees. |
| `pnpm install --frozen-lockfile` | Exit 0; 325 packages reused, none downloaded; lockfile unchanged. |
| `pnpm run lint` | Exit 0; 5,417 files checked, three warnings and two informational messages in unchanged files. |
| `pnpm run typecheck` | Exit 0, `tsrs --fast --noEmit`. |
| `git diff --check 7b073c2a c7ea17bd` | Exit 0. |
| `git range-diff 0b1cf286..9c578607 7b073c2a..c7ea17bd`, excluding generated bundles and the runtime manifest | Original wave patches match apart from skill merge context, repair commits and final build metadata. Both reference reminders survive, alongside the upstream reviewer Rust parity reminder. |
| `git diff --name-only 9c578607 c7ea17bd -- 'plugins/*/dist/**'`; source delta inspection | No bundle differences and no `src/` differences. Runtime behavior is unchanged by these repairs. |
| `squeal checks` | Default `tests` group runs after edits; typecheck/build are outside coverage. Initially zero test files while the worktree started. |
| `squeal status --wait 60000 test/docs/cli-mutations.test.ts test/docs/cli-reference.test.ts test/cli/status-wait-ask.test.ts test/docs/render-published.test.ts` | Exit 0 on retry: four selected test files, each current, no known failures, after 8.2 s. |
| `squeal status --wait 60000 test/docs test/cli/status-wait-ask.test.ts` | Exit 0: 12 selected test files, each current, no known failures, after 0.9 s. Worktree total: one of 2,881 files unknown; nothing else running. |
| In-memory `cliFiles`, `helpTexts`, `discover`, `compare` probes under `node --import tsx --input-type=module` | Real baseline `[]`. Both original B1 mutations now name the affected path and missing flag. Removing parser/help `ci export --out` reports it stale despite siblings retaining it. Adding parser-only `pools prune --json` reports it missing despite `pools list`. Removing `ci-export.ts` throws. |
| `renderTree`, all four catalog copies, website `catalog(commands, configuration)`, `comparePublished` on paired `dist/reference.md` | Exact byte equality; no rendering problems. |
| Both paired built raw Quick Start routes against `AGENT_QUICKSTART_MD` | Exact bytes; the source explicitly distinguishes a snapshot from a wait that can request one run. |
| SHA-256 comparison of every entry in `plugins/codex-runtime/runtime.json` | All 65 files match, including the corrected catalog; version 0.1.810. |
| Isolated `runHook` probe in a temporary HOME with a temporary executable on PATH | Corrected `["lan-up"]` prints `ok`; prior `["~/bin/lan-up"]` fails with `ENOENT`. Scratch files removed. |

Here `squeal` means the absolute launcher supplied by this session's SQUEAL messages. The first named wait exited 3 after 60.0 s because the daemon had not listed files; the later current results supersede it. These are affected results, not a full-suite verdict. The ordinary affected run does not establish the environment-gated paired publication cases below.

Supplied coordinator evidence, read from scratch directory `cez-agent-8fc0c645523c`:

- `floor-r2`: `SQUEAL_DOCS_CONTRACT=<paired-web>/apps/squeal/dist/docs-contract.json SQUEAL_PUBLISHED_REFERENCE=<paired-web>/apps/squeal/dist/reference.md squeal hold -- env PATH="$HOME/.nvm/versions/node/v22.19.0/bin:$PATH" pnpm exec vitest run test/docs/*.test.ts test/harness/{setup-skill,skill,skill-pools}.test.ts test/harness/codex/{packaging/runtime,runtime-release/limits}.test.ts`: **16 files, 202 tests passed**, 7.23 s. The coordinator confirmed this ran on clean `c7ea17bd` after preparation verification, with the paired web build as input.
- `keys-log-r2`: `squeal hold -- pnpm exec vitest run test/keys/key-format.test.ts test/version-sensitive.test.ts`: **2 files, 19 tests passed**, 5.29 s. The coordinator confirmed the same clean candidate provenance.
- `verify-r2`: preparation verification reports **`verified 0.1.810 over 7b073c2af86f7c7b16c155827e54562ebeaf39b2 (0 files written)`**. `build-r2` records `pnpm run build`; the coordinator also confirmed a clean build after the candidate push. This reviewer did not rebuild.
- `web-lint-r2`, `web-test-r2`, `web-check-r2`, `web-build-r2`: lint checked 42 files with no fixes; **15 tests passed, zero failed**; Astro check **zero errors, warnings or hints**; build completed **19 pages**. Build output includes the existing empty `i18n` collection warning. These ran on the prepared website before committing `6f7bf472`. The coordinator confirmed that a repeat sync from clean `c7ea17bd` changed nothing and the web tree is clean at the pin. The independent byte checks above establish the relevant generated content at those pins.
- Read `view-docs.mjs`: the browser smoke checks built routes and internal links, copied prompt bytes, reference row totals and page width at 390 and 1440 pixels. Browser execution was not independently repeated; no new browser verdict is claimed here.
- Coordinator update: exact-head candidate CI **49098192731 in progress**. Final CI is pending, not passed, and remains the coordinator's gate. This review does not certify release CI or a production deployment.

## Prior findings

### B1. Resolved, proven by independent mutations

`test/docs/cli-scopes.ts:123` derives each dispatched path and its serving code together. For the actual `ci export` path the scope contains `ci-export.ts` and `ci-export-args.ts`, without sibling parsers or the transitive status imports. `cli-compare-flags.ts:129` checks parser literals against that path's own catalog flags; `:117` narrows stale-flag evidence to that scope. Inline `pools` branches get their own literals. Unreadable chosen branches and missing handler modules throw instead of producing an empty successful scope.

Replayed both original probes without editing files:

1. Remove `--out` from only `ci export`'s catalog entry and help usage. Result: `reference/commands.json: "ci export" lacks flag "--out", which src/cli/ci-export-args.ts parses for it` (followed by the classification hint).
2. Insert `if (flag === "--json") continue;` immediately before the existing `--parts` branch in the in-memory `ci-export-args.ts`. Result: the same path-specific diagnostic for `--json`.

The independent stale-flag, inline pools and missing-handler probes also discriminate. The committed mutations cover those cases, sibling-only stale flags and a branch chosen outside the supported `if` shape. Existing top-level comparisons and internal/foreign classifications remain in place. The original sibling-union bypass is closed for the actual parser and dispatch forms in this candidate.

### B2. Resolved, proven in source and generated bytes

`reference/commands.json:16` now says to omit `--wait` and `--run` for a snapshot. Its `--wait` entry at `:33` states that a wait can promote queued tests and wake a remote, and directly naming a stale or unknown test file can request one run when none is queued or claimed. It distinguishes source and directory selection from that request. The focused and historical forms remain separate.

This agrees with `src/cli/wait/named.ts:173`, `WaitAsks` and the existing status-wait tests. The false exhaustive read-only exception is gone. The independent generated-byte comparison covers every installed catalog, both website reference pages and the built raw catalog. The website CLI guide, rendered agent Quick Start and raw runbook also carry the snapshot distinction before the live check. No command behavior changed.

### S1. Resolved, proven by direct execution

`reference/pools.json:139` now uses `["lan-up"]`, requires an executable on PATH or an absolute path, and explicitly says there is no shell expansion. The isolated probe verifies the corrected form against the real `runHook` implementation. The same description reaches all generated copies and the paired website.

## Repair delta, blockers and notes

No remaining blocker, should-fix finding or nit in this bounded review. The added `pools prune` description and paired guide correctly distinguish eligible dedicated-machine cleanup (`deleteUnusedHours` or a removed worktree) from shared-machine retention (`keep`, `keepHours`, unleased machines), matching the prune source. The prose now warns that cleanup can delete machines and points to a dry-run preview.

The rebase preserves the coordinator's **Public reference (005 D6)** reminder and the reviewer's command/setting meaning check. The upstream **Rust parity, spec 032 D15** reminder survives beside the latter. The frozen Codex adapter is unchanged. The source and built runtime bundles are unchanged from the first candidate; only its runtime catalog hash changes with the repaired catalog. Intervening upstream tooling is outside this verdict.

## What fits and next steps

The original review's settled findings on settings discovery, shared rendering, entry routes and consent remain settled. The repair adds no runtime dependency or public command contract. No benchmark is required for these reference tooling and prose changes.

Keep the documented discovery limits in `tasks/005-167/notes.md`: this remains a literal-source check, not a TypeScript control-flow proof. New dispatch or parsing idioms need corresponding discovery support. That limit does not reopen a proven failure in the current repair range.

The coordinator must obtain passing exact-head candidate CI before landing and the required full-suite CI evidence for the exact release commit before publication. No further repair row is required by this review. Production deployment, cold agent trials, provider provisioning and a fresh browser run remain unverified here.
