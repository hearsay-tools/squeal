# 017 Lint checks: a project's own ESLint as a live check

## Problem

Squeal tells an agent when a test changes state. Since spec 015 it also tells the agent when a function becomes too complex or loses its tests. It tells the agent nothing about the project's linter. An agent can leave an unused variable, a floating promise or a rule the team forbids, every test still passes, and the agent hears about it only at a commit hook or in CI, long after the edit.

The human (2026-10-24) asked for an ecosystem of "all kind of feedback your agent should be getting live. Tests, quality metrics, linters etc." On 2026-10-26, after two experiments, the human chose the first check that is not a test or a code measure: "First check: ESLint (Recommended)".

The research found it feasible on conditions:

- One check per file per tool, holding the file's whole set of findings, with a fingerprint without lines, gave no false notice over seven typical edits with `tsc`, ESLint and Ruff. One check per finding said "fixed" for an unfixed finding in 3 of 7 edits (016 `research/diagnostic-identity.md`).
- Warm ESLint costs a median 48 ms of CPU per one-file edit in the daemon's thread and 51 ms in a worker thread; started fresh per edit it costs 420 ms. In the daemon's thread, a blocking provider stopped the daemon's timers for 3 s and a throwing one ended the daemon; a worker contained both (016 `research/binding-cost.md`).
- A warm worker gives the CLI's results only with three levels of reload, and the computed config plus package versions is not a sound key: it missed 6 of 12 input changes (`research/eslint-provider.md`).
- The check fits spec 015's code path, not the test path. Sent down the test path, a lint result gave false notices, became a known failure and dropped its file from complexity counting (`research/lint-seams.md`).

## Goals

1. Off by default. With `lint.enabled` unset or `false`, Squeal loads no ESLint, creates no lint store, and every delivery, status and exit code is byte-identical to the release before (D1).
2. When it is on, in a project whose own ESLint 9 or 10 is installed with a flat config, every included file has a lint state, `pass`, `fail`, `pending` or `unknown`, with the revision and key it was linted at (D2, D3).
3. An edit that adds a finding to a file is delivered at the next delivery point as one `FAIL lint` line for that file, naming the findings it added. Fixing the last finding is delivered as `PASS`. An edit that moves, renames or reorders code without changing the file's findings delivers nothing (D2, D8).
4. The replay of 016-33's seven edits with ESLint gives the transitions of 016-33's a-set column, and no false notice (D2).
5. Over 017-01's 200-edit replay on ESLint 9 and 10, every result Squeal stores equals a fresh `eslint` CLI run on the same bytes (D4, D5).
6. A project's ESLint, its config or a plugin that blocks, throws or crashes never stops the daemon's timers and never ends the daemon. The affected files read `unknown` with the reason, and status says so (D3, D9).
7. Results are shared between worktrees by key. A second worktree at the same bytes, config and packages lints nothing again (D5, D6).
8. A lint finding never counts in `Known failures` and never denies a tool call. At Stop, a lint change is told once, as a test change is; Stop keeps holding for lint only when `lint.blocking` is `true` (D8; amended 2026-11-01, the human, row 017-23).
9. Cost: a one-file edit in a project without typed or cross-file rules costs at most 60 ms of CPU at the median in the worker, measured beside the host's load and stated with it. A warm worker holds at most about 350 MB (D10).

## Non-goals

- ESLint 8 and eslintrc configs. They are 18.4% of downloads (`eslint-provider.md` Q1). With ESLint 8 found, status says `Lint: off: ESLint 8 is not supported` and nothing runs. A later row may add it with a package-identity key.
- Other linters and type checkers (Ruff, Biome, `tsc`). They follow once this check's store, key and surfaces have held in dogfood. oxlint is D11 (the human, 2026-11-01). `tsc` needs its own cost experiment first (the human's options card, 2026-10-26).
- A public provider API for third parties. Spec 016's public half stays deferred (the human, 2026-10-24). The lint provider is internal; its shape informs that later contract.
- Per-finding checks, autofix, and editor-style squiggles.
- ESLint's own `--cache`. Squeal neither reads nor writes `.eslintcache` (`eslint-provider.md` Q5).
- Running ESLint in the daemon's thread, even as a fallback (D3).

## Design

### D1. Policy

A new section in `squeal.config.json` (011 C10), beside `complexity` and `coverage`, read by `daemon/policy-code.ts`:

| Key | Default | Meaning |
|---|---|---|
| `lint.enabled` | `false` | Run the project's ESLint after each revision. Independent of `complexity.enabled` (`lint-seams.md` Q5). |
| `lint.include` | `["**"]`, which narrows nothing | Globs that narrow the files ESLint's own config lints. ESLint's `files`, `ignores` and `isPathIgnored` decide first (amended 2026-10-26, 017-03). |
| `lint.exclude` | `[]` | Globs. |
| `lint.blocking` | `false` | D8. |
| `lint.maxWorkerHeapMb` | unset: Node's default | The ESLint worker's old-space heap limit. A worker that exceeds it ends alone and its files read `unknown` naming the cap (D9). Added 2026-11-02, the human: "C. A setting, off by default", row 017-28; `research/lint-memory.md`: 1,024 MB cut Svelte's first-pass peak from 1,597 to 1,099 MB with CPU within noise. |

The default stays `false` for everyone: turning it on loads and runs the project's own code, ESLint's plugins among it (vision principle 8), and holds about 300 MB per project while on (D10). A rule between keys gets a key-validity case, because the policy loader is on that path (`lint-seams.md` Q5).

### D2. A lint check and its states

A lint check is one file and one tool: `(path, "eslint")`. It is neither a test `CheckId` nor a 015 `CodeCheckId`, so older readers of those tables never meet it (`lint-seams.md` F2.2, F2.3 row 1).

Its outcome is `pass` when the file has no finding of severity error or warning, `fail` when it has at least one, `pending` while Squeal has not linted the current bytes, and `unknown` when it cannot (D9). Warnings count as findings: an agent should hear about them. A project that wants them silent sets them `off` in its own config.

Its failure fingerprint is the sorted multiset of `rule|message` of every finding, with no line and no column (016-33's a-set). A rule on the provider's short list of messages that name another line (first `react-hooks/exhaustive-deps`, `(at line N)`) has that number replaced before the fingerprint and the match; every other message is compared as written (amended 2026-11-02, row 017-22, dogfood L5; review `reviews/0.1.391.md` B1: a global `line N` rewrite merged two different `no-restricted-imports` findings). The transitions are 015 D5's, plus one:

| Change | Transition | Delivered |
|---|---|---|
| A file linted for the first time, with findings | first-seen fail | yes |
| `pass` to `fail` | `PASS -> FAIL` | yes, with its findings |
| `fail` to `pass` | `FAIL -> PASS` | yes |
| `fail` to `fail`, the fingerprint changed | `FAIL -> FAIL`, changed | yes, with the findings added and removed |
| `fail` to `fail`, the same fingerprint | none | no |
| A file deleted or excluded while `fail` | resolved | yes, once |
| A config or ESLint change | none per file | one summary line (D8) |

A transition compares the new result with the last judged one, which a file keeps through `pending`, `unknown` and `stale`, so `fail`, then `pending`, then `fail` is no first-seen fail. A config, plugin or ESLint change gives no per-file transition; the states still move, and D8's summary line tells it (amended 2026-10-26, 017-03).

The findings added and removed are found in two stages: first by matching the old and new sets on rule, message and the line's text without whitespace, then the findings left over on rule and message alone, so an edit to a failing line's text is not read as one finding removed and one added (amended 2026-10-26, 017-03). The match is evidence only: with two identical findings it can name the wrong one, and the count is still right (`diagnostic-identity.md` Q3). An edit that fixes one finding and adds an equal one in the same file reads as no change (`diagnostic-identity.md` Q3, a known gap).

A finding with no file (a config that does not load, a parser that fails on the config) is no file's check. It makes every file the config covers `unknown` with that reason (D9).

### D3. The provider and its worker

The provider runs in its own `worker_threads` worker, one per project root and resolved ESLint install, started when the first lint is due and kept warm. It never runs in the daemon's thread. A worker that blocks past a guard (5 s per file, then per part; loading ESLint, its config and TypeScript's program has its own start budget of 60 s, so a cold typed start is not a timeout, row 017-18, dogfood L4) is terminated and a new worker starts on the next pass. A worker that throws or exits counts toward 3 failures in 10 minutes, after which the provider stays off with a status line until the next config change.

Amended 2026-12-06 (row 017-41, gh-140; the human: "Finished-first", "Retry once, never turn off", "Both tools"; `research/issue-140-diagnosis.md`; reviews `reviews/0.1.762.md`, `0.1.762-r2.md`). The guard is a timer on the daemon's main thread, which can stall past it. When it fires, pending I/O runs first: an answer the worker (or an oxlint child, D11) already gave is kept, and only a call still running times out. A timeout never counts toward the 3 failures; throws, exits, signals the guard did not send and bad exits still do. A timed-out part's files keep their last judged result as `pending`, with no transition, and lint again in a later part without an edit, restart or config change; a second timeout at the same key reads `unknown` with `timed out`, and a new key retries again. The pass keeps the timed-out keys in the record `lint-timeouts:<scope>`, and the keying drops an entry when it removes, excludes, resolves from a stored result or re-keys its check. A provider load that hits its start budget leaves the tool's `pass` and `fail` checks `pending` and loads again; a second load timeout in a row makes them `unknown` with the reason, as a failed keying, and the load is tried again only on a config or package change or a daemon restart.

Discovery, in the worker (`eslint-provider.md` Q1):

1. Resolve `eslint/package.json` from the project root. None found: status `Lint: off: no ESLint installed in <root>`.
2. Version 8: status `Lint: off: ESLint 8 is not supported` (Non-goals). Version 9 or 10: load it through `loadESLint` and construct `ESLint` with `cwd` set to the project root. A worker cannot `chdir`, so before ESLint loads, the worker's `process.cwd()` returns the project root, and the relative paths its observed reads and opens resolve there (amended 2026-11-02, row 017-17, dogfood L3: a resolver that read `tsconfig.base.json` relative to the daemon's directory gave 12 files false findings). Every relative path argument of `fs`, in its sync, callback and promise forms, resolves against the root, through one owner (`provider/rooted.ts`, row 017-27, review `reviews/0.1.391.md` N1); `PROVIDER_VERSION` moves with it.
   When pnpm installed the project's ESLint, the worker puts the `NODE_PATH` folders of pnpm's `eslint` shim first, in the shim's order, before the config loads (row 017-19, dogfood L1).
3. Start the worker with `TSESTREE_SINGLE_RUN=false` and the daemon's `ESLINT_USE_FLAT_CONFIG`, which is part of the key (D5).
4. With ESLint 9 and a nested `eslint.config.*` under the root (a folder walk that skips only repository metadata and dependency folders, so a git-ignored folder counts too; review `reviews/0.1.392.md` B2), add `v10_config_lookup_from_file` to `ESLINT_FLAGS`, so each file uses its nearest config, as ESLint 10 and `nx lint` do. `ESLINT_FLAGS` is a keyed variable (D5). An ESLint 9 that refuses the flag runs without it, with no status line (row 017-24, decision 2). Amended 2026-11-01, the human: "B. Package configs", row 017-24 (dogfood 017-13 L7: the root config alone found 6 files with findings in saas, its 24 package configs 25).

The core declares the provider once, as data: tool `eslint`, its version, the extensions its config lints, whether it reads the whole program (D5), and its config files. The scheduler asks it nothing per edit (`binding-cost.md` finding 3).

### D4. Reload levels

What a revision changed decides how the worker is refreshed before it lints (`eslint-provider.md` Q3):

| Changed | Refresh |
|---|---|
| Only files ESLint lints | none: the kept `ESLint` instance |
| A config file, or an ignore rule or file | a new `ESLint` instance in the same worker |
| A file the config loaded (a local rule, an imported config), an installed package (011 C11's install fingerprint), a tsconfig, or a keyed environment variable | a new worker thread |
| While the root config does not load: the root's `package.json` or a lockfile; and any lockfile change | a new worker thread (row 017-20, dogfood L2: an install did not clear a failed load until a restart) |

The worker records the config's module closure with a resolve hook when it loads the config, as the observed-inputs recorder does for runners (016 D4), and reports it to the core. The core owns that set.

### D5. Keys

A file's lint result is keyed by `checkKey` over a lint environment (011 C3; `lint-seams.md` F2.1):

- the file's blob;
- ESLint's version and Node's major version;
- the computed config for the file (`calculateConfigForFile`, as JSON);
- the hashes of the config's project-file closure (D4);
- the identities of the installed packages the config loaded (011 C11); for now the whole install fingerprint, so any install re-lints every file, too much and never too little (amended 2026-10-26, row 017-05; per-package identities are a later row);
- the keyed environment variables (`ESLINT_USE_FLAT_CONFIG`, `TSESTREE_SINGLE_RUN`, `ESLINT_FLAGS`);
- the provider's own version.

`calculateConfigForFile` alone missed 6 of 12 input changes (`eslint-provider.md` Q2), so the closure and package parts are not optional.

**Whole-program rules.** A file's findings depend on other files when its computed config has typed signals (`parserOptions.project` or `projectService`) or rules of a known cross-file plugin (`import`, `import-x`; the list is the provider's and grows by row). Such a file's key holds one program segment, built once per revision: the sorted paths of the worktree's whole listing; the blob of every listed file with a module extension (`js`, `mjs`, `cjs`, `jsx`, `ts`, `mts`, `cts`, `tsx`, `json`, and any other extension ESLint lints), whatever `lint.include`, `lint.exclude` and ESLint's ignores say; the path and blob of every program file outside the listing; the tsconfig files; and TypeScript's version. The provider reports the complete program, with the files its imports resolve to, and its tsconfig files when it refreshes, before any lint, so a key is the same after a restart and in another worktree. A lint report that names an input the key did not hold stores nothing under that key. (Amended 2026-10-26 twice, rows 017-04 and 017-05 and review `reviews/0.1.348.md` B1 and B3: Squeal's policy, ESLint's ignores and a tsconfig's `include` each left out an imported file, so a changed import target kept an importer's key and a stale pass was shared.) Never a per-file closure of the program, which would be N × N segments (`lint-seams.md` Q3). So any program edit re-keys every such file.

Linting every such file after every edit would cost seconds of CPU per edit on a large program. So, for whole-program files only:

1. The changed files are linted at once, after the changed program files are fed to the same worker (`eslint-provider.md` Q3).
2. Every other whole-program file whose key moved reads `stale` and is re-linted when the agent is idle, in parts, as 004's slow tier waits for idle. A `stale` file keeps its last outcome in `squeal lint` and counts in status as stale, never as `pass`.

**The bytes ESLint used.** Every byte ESLint used for a stored result is either text the pass gave the worker or bytes whose blob the worker reports. The worker hashes the raw bytes of every module load and every file read in its thread, held per use: a loaded module, TypeScript's reads, or each other reading source file. Before lookup and after each lint, the pass compares each key input's blob with what the worker holds. A difference refreshes at D4's level, feeds the program file or starts a new worker, and nothing is stored while one remains. A project file the worker read that no key holds joins the closure, listed or not. One that a lint call read first joins the keys from its part on: a check judged before it keeps its key, since no lint before it read the file; a later change to its bytes re-keys every check whose key holds it (amended 2026-11-06, row 017-29). On a provider open with an unchanged cursor (no config or install path changed and every recorded input blob still matches disk), the session joins the cursor's recorded closure (less config files) into the new snapshot so a daemon restart at an unchanged revision keys nothing and writes no spurious `config` keying; held-byte checks before lookup and storage stay unchanged, and inputs first read by lint remain distinct from those loaded at refresh (amended 2026-12-03, the human, row 017-31). A file outside the root is keyed by its path relative to the root and its blob. A tsconfig whose root files change, or a failed import that now resolves, starts a new worker. A path read through an API the worker does not observe makes every key that holds it store nothing. Once ESLint code in the worker starts a worker thread of its own, every later result in that worker reads `unknown`, naming the package, and nothing is stored; a new worker starts clean (row 017-07 observes such threads; eslint-plugin-prettier, eslint-plugin-format and eslint-mdx start one through synckit). `PROVIDER_VERSION` 6 (row 017-17 raised it to 5, row 017-27 to 6, review `reviews/0.1.392.md` B1), `LINT_KEY` `squeal-lint-key/4`. (Amended 2026-10-26, wave 1.7, reviews `0.1.348-r2.md` B2-R and B3-R and `0.1.351.md` B2-R3: a file outside the listing changed between the worker's read and the pass's, so old findings were stored and shared under new bytes.)

Accepted boundaries, 2026-10-26; no known plugin crosses one:

1. A reader is its calling source file, and its latest read of a path is the bytes it uses. One source file that keeps two versions of one input is not seen; two TypeScript copies in one thread are one use. Holding every read for the thread's life would start a new worker after each edit of a file a rule read: 7 to 8.5 s on this repository's program.
2. A check for a file's existence that reads no bytes and is not an import, such as a resolver or rule that stats a path outside the listing.
3. In a typed project, a plugin not on the known cross-file list that reads a listed program file while it lints a file without typed rules.
4. Reads in a child process or in native code.
5. A hand edit inside `node_modules` without an install: the install fingerprint above (row 017-06).
6. A project-local rule written to read project files in a way the worker does not observe. The bar for the worker's observer is ESLint itself and published plugins (the human, 2026-10-26, on review `0.1.353.md`); a published plugin that crosses it is a defect.

### D6. Storage

A separate SQLite file, `<common-dir>/squeal/lint.sqlite`, with its own `user_version`, created only while `lint.enabled` holds (goal 1). It does not touch `code.sqlite`, whose `user_version` change would cost older daemons their complexity store, nor the main store (`lint-seams.md` F4.3).

- `results`, shared by every worktree and keyed by check and key, as the main store's results, so a rule that reads the path never shares across paths: outcome, findings (rule, message, severity, line, column, line-text hash), fingerprint, ESLint version, linted at.
- `states`, `transitions` and `views`, per worktree, as 015 D4's.

### D7. The pass

A lint pass sits beside 015's code pass in the daemon (`daemon.ts:646`) and takes the same nudges: after each batch, after a listing, at start, and soon after results (`lint-seams.md` Q3). It is not a scheduler lane. One pass at a time.

Each pass:

1. Decides the reload level (D4) from the revision's changed paths.
2. Computes the keys of the included files the revision changed, plus every included file when the config or an input changed. Unselected files offered only to learn linted extensions go in the same `provider.inputs` call; shared key parts and config/closure segments are computed once per `Keyer`, and large batches yield to the event loop every 256 files while keeping the store write one atomic transaction. The socket's keying step (`onKeying`) wraps only this local keying and commit work, never async provider waits (amended 2026-11-24, row 017-36, issue #274).
3. Looks each key up in `results`. A hit is stored as the worktree's state with no lint.
4. Lints the misses in parts of at most 16 files, the files the revision changed first. Whole-program files follow D5's order.

Amended 2026-11-28 (row 017-37, gh-238; reviews `reviews/0.1.666.md`, `0.1.666-r2.md`, `0.1.668.md`): a pending file that a first or config keying left quiet, and that the revisions since the cursor changed, lints in an edit's part (`TierCapacity.running(1)`, outside the background ceiling) and records no transition. The pass keeps those paths in the record `lint-edited:<scope>` until they lint or the next first or config keying, so a pass the pool refused does not forget them. In a config keying, the changed included files lint in their own edit part before the backlog part.

A worktree's first pass looks up every included file and lints the misses, in parts, changed files first, while the agent works. Status shows `Lint: linting, 340 of 600 files.` until it ends.

The worker's CPU takes one slot of the user's run pool (011 C10) while it lints, so lint and tests never together exceed the pool. A part is a one-worker tier: an edit's own files lint under `TierCapacity.running(1)`, the first pass and the idle re-lint under `take(1, "slow", 1, "backlog")`, each released at the part's end (amended 2026-10-26 with 011's coordinator, open question 2).

Amended 2026-11-19 (row 017-33, gh-238): while the pool refuses a part's backlog lease, the pass records the wait with what the pool read: the busy CPUs it counted and the background limit (spec 021 D18). It writes the record at the first refusal and at most every 10 s while refusals go on, and drops it at a grant; a record not written for 30 s is not a wait. Status and registration then read `Lint: linting, 0 of 3,457 files; waiting for CPU (21 busy, limit 18).`, and `--json` adds `linting.cpuWait: { since, busy, limit }` (`busy` null when the host was not read). The wait changes no scheduling. `squeal lint` text does not show it; its JSON carries it.

Amended 2026-11-28 (row 017-37): a refused part's record names the cause the pool gave: `ceiling` (the CPU gate left fewer than one permit), `share` (the worktree's fair share or the project cap) or `queue` (permits held or kept for older waiters). Only `ceiling` is a wait for CPU. Status and registration read `waiting for CPU (21 busy, limit 18)` for `ceiling`, `waiting for this worktree's share of the worker pool` for `share` and `waiting in line for a free worker of the pool` for `queue`, the last two with no CPU numbers. JSON adds `linting.cpuWait.cause` and keeps `busy` and `limit` for every cause. The daemon log still names only ceiling refusals.

### D8. What the agent sees

The lines follow 015's code form, after every test block, with 015's cap of 5 entries and `and N more lint changes; squeal lint --changed lists them.` A test failure is always listed first.

```text
FAIL lint: src/a.ts: 2 findings, +1 no-unused-vars ('count' is assigned a value but never used.)
FAIL lint: src/b.ts: 1 finding, +1 @typescript-eslint/no-floating-promises, -1 no-console
PASS lint: src/a.ts: no findings
```

- **Registration.** One line, only when the feature is on: `Lint: 12 files with findings; squeal lint lists them.` While the first pass runs: `Lint: linting, 340 of 600 files.` When off for a reason: `Lint: off: <reason>.`
- **A config or ESLint change.** The tools share one keying record, so a config keying of either tool cuts earlier finding evidence and Stop evidence of both (row 017-15, conservative). One summary line once the pass that follows ends: `Lint config changed: 14 files with findings now; squeal lint lists them.` The views are re-seeded by count, as 015 D6's summary. Finding evidence from before the latest first/config keying is not delivered beside the new state; only transitions after that keying supply per-file news. An earlier edit remains represented by the summary count (amended 2026-10-27, review 0.1.360 B1). Amended 2026-12-03 (the human, row 017-39, gh-284): a completed `first` or `config` keying whose consumer view had 0 failing files and whose result has 0 failing and 0 stale files (`0 -> 0`) emits no summary on any hook; it advances the consumer's keying mark, clears deferred entries and reseeds silently. A completed keying that clears previously told findings to 0 (`N -> 0`, 0 failing and 0 stale) emits its summary once at a non-blocking boundary; at Stop it rides along when Stop already speaks for other news and otherwise defers without advancing the mark, so Stop never forces an extra turn for a clean summary. Non-clean summaries (`failing > 0` or `stale > 0`), post-keying per-file transitions and D9 `failed` / `off` notices keep their rules. Delivery acknowledges lint news with at least `STATUS_BUSY_TIMEOUT_MS` so Stop's clamped read timeout does not drop lint mark writes under cross-worktree contention.
- **Status.** One line under the code lines: `Lint: 12 files with findings, 2 since this session started, 40 stale; squeal lint lists them.` `--json` adds `lint: { v: 1, files, failing, sinceRegistration, pending, stale, unknown, off? }`.
- **Commit report** (amended 2026-11-19, row 017-32, the human: "Name tool + coverage"; gh-170, gh-219, gh-237). The lint part of a commit report (019 D5) names each tool that checked a file the commit changed and counts files: `lint (oxlint): 0 findings in 7 of 7 files`. The tool name is its scope; another lint command (ast-grep, a project's `lint` script) stays unsupported and is never implied. The finding count leads only when every file is complete; otherwise the files still running or not determined lead: `lint (oxlint): 4 of 7 files still running, 0 findings in the other 3`. A changed file the tool's pass has not yet listed at the report's revision leads as not listed, and the counts name the listed files: `lint (eslint): 2 changed files not listed yet, 0 findings in 1 of 1 listed file`; the report's one update reads it after listing (review `../011-core/reviews/0.1.570.md` B1). Two tools give two parts. When lint is on and no tool checked a changed file, the part says so with the reason: `lint not run (off: <reason>)`, `lint not run (the lint pass has not listed the changed files yet)` or `lint not run (no changed file is linted)`.
- **Named wait** (amended 2026-11-28, row 017-37, gh-238). `squeal status --wait <ms> <path>...` waits, after its test files decide and before its deadline, for the lint of the named paths that the pass lints now (`linting`, `backlog`) or has not keyed yet (`keying`). Text adds `Lint of the named files: 2 checks, 1 linted, 1 with findings, 1 pending; squeal lint lists the findings.` and one line per check with no clean verdict, at most 10. JSON adds `selection.lint` and `wait.lint`: counts `done`, `pending`, `failing` (part of `done`), `unknown`, and `files[]` with `path`, `tool`, `outcome` and, where they apply, `reason`, `waits`, `cpuWait`, `findings`; `unavailable` when the lint store cannot be read. The field is absent when lint is off or includes no named path. At the deadline the test files decide the exit code and the verdict alone; the lint field keeps its pending checks. A named path's saved verdict counts only when its tool keyed the wait's latest revision and the verdict was judged at the file's bytes now; else the check is `pending` with `waits: "keying"` and the reason. An unchanged file keeps an older valid verdict. An off or failed tool gives `unknown` with the reason and does not hold the wait. The states, the cursor and the off and hold facts are read in one lint-store read transaction. `squeal status <path>...` without `--wait` does not read lint yet.
- **Details.** A new command, `squeal lint [<path>...] [--changed] [--json]`: with no path, every file with findings, newest first, with each finding's rule, message, line and severity; with paths, those files' findings. It reads the store and needs no daemon, as `squeal code` does. `--changed` labels a historical transition with its revision. Each changed line then states the current outcome, count, judged revision and validity independently. Equal revisions do not identify results: an unlisted config input can change between passes within a revision. A stale result is qualified even when the historical change was a pass. The JSON adds `judgedAt` for this distinction (amended 2026-10-27, review 0.1.360 B2).
- **At Stop** (amended 2026-11-01, the human: "Yes, like tests", row 017-23; amended 2026-12-03, the human, row 017-39, gh-284). A lint change not yet told (per-file transitions, D9 `failed` / `off` notices, or a non-clean keying summary with `failing > 0` or `stale > 0`) is news at Stop by itself, as a test change is: Stop holds once, tells it and never repeats it. A clean keying summary (`failing === 0 && stale === 0`) never forces a Stop continuation on its own (`0 -> 0` advances silently everywhere; `N -> 0` rides on other Stop news or defers to the next non-blocking boundary). A lint result not stored at Stop is not waited for; it is told at the next boundary. This replaces 017-10's rule that lint was told at Stop only beside other news (dogfood 017-13 L6: the last edit's result was lost in 2 of 10 sessions).
- **Blocking.** A lint failure never denies a tool call and never counts in `Known failures`. With `lint.blocking: true`, Stop's completion check (011 C8) also counts each file that went to `fail` since the consumer registered, as 015 D7 does for complexity. The file must currently fail and its transition into fail must follow the last first/config keying. A config keying can change states without a file transition, so earlier failure history is not Stop evidence (amended 2026-10-26, wave 2).
- **On request** (amended 2026-12-04, the human, row 017-40, option A). `squeal run lint [--wait]` runs the implicit lint check, the tools no declared lint group owns (`namedGroup`, `lintGroupTools`), as a declared lint group runs (019 D6): exit 0 clean, 1 with findings, 3 with no verdict; 2 when no tool is left to it. A group the project declares named `lint` wins. `squeal checks` names `squeal run lint --wait 60000` under the implicit lint block. `squeal lint` names its unknown files: text lists the first 20 by path with the reason (with no paths given), `--json` adds `unknownFiles: [{ path, tool?, reason }]` within `v: 1`.
- **Evals.** `evals/lib/squeal-text.mjs` reads lint lines as code lines, never as test failures. A test feeds it lines from the real formatter, plain and hook JSON, as `test/evals/code-lines.test.ts` does (memory of 0.1.197's B2).

Wave 2 presentation boundary (2026-10-26): `squeal lint` reads without waiting for a daemon sync. It compares each listed judged file with its bytes on disk after the store read, for both text and JSON, including `--changed`. Changed or missing bytes read pending; unreadable bytes read unknown. The saved findings and revision remain provenance. With no paths it lists failures, so it does not check unlisted passing files on disk. Before the first keying, an unknown path reads waiting rather than not linted. Delivery acknowledges lint news only after its main-store transaction commits.

### D9. Errors

| Case | State | Told |
|---|---|---|
| No ESLint installed, or ESLint 8 | lint off | status and registration `Lint: off: <reason>.` |
| The config does not load (syntax, missing plugin) | every file it covers `unknown` | one line per pass while it lasts: `Lint: unknown: eslint.config.js does not load: <message first line>.` |
| A parse error in one file | that file `fail` with ESLint's fatal message as its finding | as a finding |
| The worker throws or exits | the part's files `unknown` | status names the reason and count |
| A part times out (row 017-41) | its files `pending` for one retry; a second timeout at the same key `unknown` | the second: status names `timed out` and the count |
| The provider load times out twice in a row (row 017-41) | every `pass` and `fail` check of the tool `unknown` until a config or package change or a restart; after the first, `pending` | `Lint: unknown: timed out after 60 s building <what>.` while it lasts |
| 3 worker crashes in 10 minutes (timeouts not counted, row 017-41) | lint off until the next config or package change | status `Lint: off: the ESLint worker failed 3 times; <last reason>.` |
| The pool refuses a part's backlog lease (CPU above the background limit) | the part's files stay `pending` | status and registration name the wait: `linting, N of M files; waiting for CPU (21 busy, limit 18)`, JSON `linting.cpuWait` (row 017-33) |
| The pool refuses a part's backlog lease for the worktree's share or for older waiters (row 017-37) | the part's files stay `pending` | `waiting for this worktree's share of the worker pool` or `waiting in line for a free worker of the pool`, no CPU numbers; JSON `linting.cpuWait.cause` |

### D10. Cost

Measured beside the host's load (`binding-cost.md` Q2; `eslint-provider.md` Q3):

- A one-file edit, warm: about 51 ms of CPU in the worker at the median (p10 to p90: 29 to 99 ms) for ESLint's core rules on one file of 236 lines. Larger files and heavier plugins cost more; dogfood states it.
- A config change re-lints every included file: about 10 to 12 s of CPU for 200 files.
- A new worker thread (D4 level 3) pays ESLint's load again: about 360 to 390 ms of CPU, plus the config's plugins.
- Memory, measured on the dogfood repositories with 0.1.391 (`research/lint-memory.md`, row 017-26, amended 2026-11-02): lint adds about 335 MB at rest without typed rules and about 610 MB with them (TypeScript's program about 380 MB of that). A first full pass adds 1.0 to 1.2 GB for about 2 minutes, most of it garbage before V8 collects; the worker's heap reaches 3 to 4 times its live set. Goal 9's "about 350 MB" holds at rest without typed rules only.

### D11. oxlint, a second tool

Approved 2026-11-01 (the human: "Approve"), from `research/oxlint-provider.md` (017-12). oxlint is a second lint tool beside ESLint: a check `(path, "oxlint")`, with D2's states, fingerprint and transitions, D6's store (its `tool` column) and D8's surfaces. Only the provider differs.

- **Policy.** `lint.enabled` turns on every supported tool the project has installed. A new key `lint.tools`, default `["eslint", "oxlint"]`, narrows the list. A project with both tools gets two checks per file. While one tool lints, another tool that is not installed gives no status line; the policy cannot tell a written `lint.tools` from the default (row 017-15, decision 4). With no tool installed, ESLint's off line shows, as before. Status counts checks (file and tool) and words them as files.
- **Discovery.** Resolve `oxlint/package.json` from the project root. None: off, `no oxlint installed in <root>`. Below 1.65: off, `oxlint 1.65 or later is needed`, because 1.65 added `--debug files`. With `VP_VERSION` set (Vite+ mode, whose config lives in `vite.config.*`): off, `oxlint in Vite+ mode is not supported yet` (review `reviews/0.1.391.md` N3).
- **Running.** No worker thread and no reload levels (D3 and D4 do not apply): oxlint's native code writes to the process's stdout and reads the process's working directory. Each part of at most 16 files is a fresh child process: `<node> <root>/node_modules/oxlint/bin/oxlint --format json --threads 1 <files>`, with the working directory set to the project root, in its own process group. D3's guard (5 s per child: a part, `--debug files`, `--print-config`), its finished-first reading and timeout retry, and the limit of 3 failures in 10 minutes, which counts no timeout, apply (amended 2026-12-06, row 017-41); a timed-out `--debug files` run tries once more before the keying fails. A kill ends the whole group, because tsgolint outlives a kill of oxlint's process alone. Before each part, `--debug files` names the files oxlint lints; an ignored file has no check, never `pass`. Keying batches `--debug files` by argv bytes (128 KiB on POSIX, 24 KiB on Windows) with JS observation kept on, memoizes per-folder config chains within one `inputs` call (while `missed()` still reads disk for row 017-30), and yields every 256 files (amended 2026-11-24, row 017-35, issue #274).
- **Key.** D5's shape with oxlint's parts: the file's blob; oxlint's version, tsgolint's with type-aware rules, Node's major with JS plugins or a TS config; the root config and its `extends` closure; each folder's config, or none, between the file and the root; `.eslintignore` and `oxlint-suppressions.json`; `OXLINT_TSGOLINT_PATH` and `VP_VERSION`; the provider's version. With the import plugin or type-aware rules on in any config, add D5's program segment. With JS plugins or a TS config, add the bytes the JavaScript side read, recorded by a `--import` preload in the oxlint process and handled as D5's held bytes. This key had no miss in 440 replayed edits; a key of the file and its config alone missed 150 times. Nested configs are found by a walk that skips `node_modules`, `.git` and every folder git ignores whole (one `git ls-files --others --ignored --exclude-standard --directory` per walk), so a config there is no key input; without git's list the walk keeps every folder. A file whose nearest config the last read did not find, such as one force-added into an ignored folder, makes the provider read its configs again before it lints (amended 2026-11-06, row 017-30).
- **Output.** `code` (`plugin(rule)`, as oxlint prints it) is the rule; `message`, `severity` and `labels[0].span` give the rest. oxlint's column counts UTF-8 bytes, and Squeal converts it to ESLint's UTF-16 column. A finding with no `code` is a parse error (`rule: null`). The suppressions finding with an empty `filename` is dropped.
- **`unknown`, not keyed** (D9): a config above the root applies; the run printed text, not JSON (a config does not load: every file it covers); the exit code is not 0 while no finding is an error, or stderr holds an uncaught exception; a finding reads `Error running JS plugin.`; the JavaScript side read through an API the preload does not observe, or started a thread or a process (row 017-07's rule).
- **Lines.** ESLint's lines stay byte-identical. An oxlint line names the tool after the path: `FAIL lint: src/a.ts (oxlint): 1 finding, +1 eslint(no-unused-vars) (...)`. `squeal lint` and `--json` name the tool per file.
- **Type-aware rules.** Every type-aware run costs 3.5 to 3.9 s of CPU on an 855-file program, for 1 file or 16, against about 80 ms per file without them; tsgolint rebuilds the program on each run, and `--lsp` does too. The first version does not run them (the human, 2026-11-01: "Not in first version"). A root config with `options.typeAware` on turns oxlint off for that root: `Lint: off: oxlint with type-aware rules is not supported yet.` ESLint, when installed, still runs. Row 017-16 measures a larger program and proposes how they run.
- **Cost.** Without type-aware rules: about 80 ms of CPU for a one-file part and 140 ms for 16 files, about 90 MB of RSS per run, nothing kept between runs (load 16 to 20).
- **Dogfood.** A clone of Vitest (one config, native rules). Vite (type-aware rules, JS plugins) if type-aware rules run.

## Testing

- Unit: the fingerprint, the transitions and the added/removed match, on the replay of 016-33's seven edits (goal 4).
- Integration, with ESLint 9 and 10 installed as dev dependencies for tests only (the coordinator's call; they are not runtime dependencies): the 200-edit replay of 017-01 compared with a fresh CLI run at each step (goal 5); each D4 reload level; each D5 key part re-keys its file; the D9 cases; a plugin that blocks, throws and exits (goal 6).
- Off by default: with no `lint` section, a session's deliveries, status and exit codes are byte-identical to the release before, and no `lint.sqlite` appears (goal 1).
- Two worktrees: the second lints nothing at the same key (goal 7).
- The evals parser on real formatter output (D8).
- End to end: a real session in the e2e suite with a fixture project that lints with ESLint 10.
- Dogfood: a repository that lints with ESLint 9 or 10 and has typed rules (open question 5), with the cost per edit and per worker stated with the host's load (goal 9).

## Open questions

1. How much of a warm worker's memory comes from TypeScript's project service, and whether a project without typed rules needs much less. Owner: the dogfood row.
2. Resolved 2026-10-26 with 011's coordinator: a lint part is a one-worker tier of the user's pool (`tasks/wave-1.md`, 017-05). No bound of its own.
3. Which plugins besides `import` and `import-x` read other files (Vue, Next, route plugins). Owner: a research row before the list grows.
4. In a monorepo with several ESLint installs, whether one worker per install is right, and its memory. Owner: the dogfood row.
5. Which repository dogfoods it: this one lints with Biome. Owner: this spec's coordinator, before the proof wave.

## References

- The human's decision: `status.md`, 2026-10-26.
- Research: `research/eslint-provider.md` (017-01), `research/lint-seams.md` (017-02); 016 `research/diagnostic-identity.md` (016-33), `research/binding-cost.md` (016-34), `research/check-protocol-judgment.md`, `research/plugin-mechanisms.md`.
- Specs: 011 C3, C4, C5, C8, C10, C11, C14; 015 D1 to D7; 016 D4; 004 (the slow tier's idle wait).
