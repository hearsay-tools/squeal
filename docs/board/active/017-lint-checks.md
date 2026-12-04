# Open rows: Feature 017: lint checks

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/017-lint-checks.md`.

## Feature 017: lint checks

Spec `specifications/017-lint-checks/` (approved 2026-10-26, the human: "Approve as drafted"; coordinator 605ca21e). The human, 2026-10-26: "First check: ESLint (Recommended)", after 016-33 and 016-34. Research rules and briefs in `research/README.md`.

### Wave 4: oxlint, a second lint tool (spec D11, approved by the human 2026-11-01; 017-14 runs in wave 4 with the dogfood repairs, brief `specifications/017-lint-checks/tasks/wave-4.md`)

| Row | Status | Input | Done when |
|---|---|---|---|
| 017-16 oxlint type-aware rules | planned (the human, 2026-11-01: "Not in first version") | D11; `research/oxlint-provider.md` Q3 and open questions 1 and 4 | A cost measurement on a program larger than 855 files and a proposal (after each edit, or at idle) for the human. |

### Wave 3 follow-ups: dogfood 017-13 defects (`lessons.md` Round 1)

| Row | Status | Input | Done when |
|---|---|---|---|
| 017-21 an edit to a config input hides the agent's own transitions (L9) | planned (dogfood 017-13) | `lessons.md` Round 1, Proposed rows L9; D2, D4 | Per L9: a file that is both a config input and linted records `FAIL -> PASS` on its fix; the others re-key with no transition. |
| 017-25 classify whole-program files by rule, not by plugin (L8) | planned (dogfood 017-13; with open question 3) | `lessons.md` Round 1, Proposed rows L8; D5 | Per L8: with only `import/order` on, an edit to a body re-lints no other file; a new or removed file re-lints its importers. |
| 017-28 a lint worker heap cap as a setting, off by default | planned (the human, 2026-11-02: "C. A setting, off by default", from 017-26) | `research/lint-memory.md`; D1, D3, D9, D10 | `lint.maxWorkerHeapMb` unset starts the worker with Node's default heap, byte-identical to 0.1.392; set, the ESLint worker starts with that old-space limit; a worker that runs out ends alone, its files read `unknown` naming the cap, and D3's 3-in-10-minutes rule applies; a key-validity case for the key; the cost on a typed program larger than Svelte's stated with the load. |

### Follow-ups

| Row | Status | Input | Done when |
|---|---|---|---|
| 017-06 key a lint check by the identities of the packages its config loaded | planned (deviation accepted on 017-05, 2026-10-26: the key uses the whole install fingerprint, so any install re-lints every file) | Spec 017 D5; 011 C11 `PackageGraph.identities`; 017-04's `packages` report. | An install that changes no package the config loaded re-lints nothing; one that changes such a package re-lints its files; key-format passes or compare-refs equal. |
| 017-07 observe the worker threads a lint plugin starts | planned (2026-10-26, from wave 1.8 R5: eslint-plugin-prettier 5.5.7 runs Prettier in a synckit worker thread that reads `.prettierrc`; until this row, a lint call in a thread where ESLint code started a worker thread stores nothing and reads `unknown` with the package named; eslint-plugin-format and eslint-mdx use synckit too) | Spec 017 D5 "The bytes ESLint used"; `tasks/017-04/notes.md` R5 design for nested workers; the R5 prettier probe. | eslint-plugin-prettier, eslint-plugin-format and a synckit-style fixture store results again; a two-root case with different `.prettierrc` gets fresh findings; a worker the entry cannot wrap stores nothing; key-format passes or compare-refs equal. |
| 017-08 the lint worker finds TypeScript 7's package entry | planned (2026-10-26, from review `reviews/0.1.356.md`: `loadedTypeScript`, `provider/program.ts:110`, requires the package folder, so with TypeScript 7 installed the program walk fails with "Cannot find module"; probes passed with TypeScript 6.0.3; this repository uses TypeScript 7) | Spec 017 D5; `reviews/0.1.356.md` "ESLint and published plugins". | A project with TypeScript 7 and eslint-plugin-n or import-x gets results; the walk resolves the package entry; key-format passes or compare-refs equal. |
| 017-38 a gate gets the lint of named files a re-lint has not reached, and `status <paths>` reads lint (gh-238) | proposed (coordinator b468025e, 2026-11-28, from row 017-37's notes; human decision needed) | `tasks/017-37/notes.md` "Remaining concerns"; D7, D8. Two gaps left by 017-37: (1) a gate that names files the worktree did not change since the keying (for example the diff against main in a new worktree during its first keying) still waits for the full re-lint, because only edited files skip the backlog; a fix needs a daemon request that moves the named paths to the front of the lint queue (`src/core/daemon/`). (2) `squeal status <paths>` without `--wait` (`src/cli/wait/snapshot.ts`) gives no lint of the named paths. | A named path the worktree did not edit reaches `pass` or `fail` while the rest of a first keying's backlog stays pending, and `status --wait <path>` returns its lint before the backlog ends; `status --json <path>` without `--wait` carries the same `lint` field with the freshness rule of D8; the backlog keeps its lease. |

### Wave 45: 0.1.751 trial follow-ups (the human, 2026-12-04, task 3ea875a0: "Start a new coordinator to address those new rows"; brief `specifications/005-agent-adoption/tasks/wave-45.md`; coordinator 4cd06d61; one candidate)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 017-40 the implicit `lint` check runs on request, and `squeal lint` names its unknown files (0.1.751 trial items 1 and 3; part of `setup-cli-ux-01751`) | running (approved (the human, 2026-12-04, task 3ea875a0); Wave 45 W3, worker a88e4fc1; the human chose option A, `squeal run lint`, 2026-12-04) | (1) `squeal checks` lists the implicit `lint` block (`checks-text.ts` `defaultLintBlock`), yet `squeal run lint --wait` exits 2 (`no group "lint"`) and `squeal lint` only reads state, exiting 0 with pending files. (3) `squeal lint` and `--json` report `unknown: N` without the paths, so a user bisects packages to find what needs `lint.exclude`. D8. | Item 1 as the human decided, with CLI tests; `squeal lint` text and `--json` name the unknown files (bounded list with a count past it); `squeal checks` hints match what runs. |
