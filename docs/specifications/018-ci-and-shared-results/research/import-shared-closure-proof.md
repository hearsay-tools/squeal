# The Squawk check of row 018-79, before and after (0.1.753 and 0.1.754)

Brief: `tasks/wave-26.md`, "018-79 proof". Researcher task f5c26811, 2026-12-05, 07:30Z to 08:10Z. Squeal pinned by the released plugin bundles at `squeal--v0.1.753` and `squeal--v0.1.754` (`plugins/claude-code` taken with `git archive` from each tag). Squawk's checkout was only read: its git objects (to clone), its `squeal.config.json`, `.gitignore`, the list of its worktrees. Probes: `probes/import-shared-closure-proof/`.

## Result

A worktree at Squawk main commit `cbeda929`, dormant as Squawk's worktrees are, imports CI's export of that commit while another worktree's lists are in the store. Test files current from the import, per project (out of the files the export holds):

| setup | Squeal | e2e (114) | server (1,489) | web (460) | contract (39) | root:test:unit (148) | test:unit (8) | api-client (1) | all (2,259) |
|---|---|---|---|---|---|---|---|---|---|
| 1. B deletes the two fixtures; A has no `.ai/qa/test-env.json` | 0.1.753 | 0 | 1,486 | 460 | 39 | 148 | 8 | 1 | 2,142 |
| | 0.1.754 | 0 | 1,486 | 460 | 39 | 148 | 8 | 1 | 2,142 |
| 2. as 1, with `.ai/qa/test-env.json` in A | 0.1.753 | **0** | 1,486 | 460 | 39 | 148 | 8 | 1 | 2,142 |
| | 0.1.754 | **114** | 1,486 | 460 | 39 | 148 | 8 | 1 | **2,256** |
| 3. C based 10 main commits earlier (`41e867837`); test-env file in A | 0.1.753 | **0** | 922 | 423 | 39 | 148 | 8 | 1 | 1,541 |
| | 0.1.754 | **114** | 927 | 423 | 39 | 148 | 8 | 1 | 1,660 |

All verified by experiment, counted after A's second start (see "Fresh store" below for why). Each count equals the `currentFiles` that `squeal status --full --json` gave for the import (`results/*.json` hold both).

What it shows:

- **The fixture case is fixed** (setup 2): 0.1.753 adopts 0 of 114 browser specs, as Squawk saw on 2026-12-04; 0.1.754 adopts 114 of 114. The 3 left are `server` files whose closure holds `.git` (`unproven`, row 018-75).
- **The older-base case is fixed only for `e2e`** (setup 3): 0.1.754 refuses 559 `server` and 37 `web` files for "list lacks an exported input" (`import_rekeys.refused = 'list'`). A dormant worktree keys a file by the stored list, which here is C's, written at an older commit; 018-79 re-keys from A's own list, but that list is C's until A walks the file. This is the adjacent finding of `import-shared-closure.md` (proposed row `start-borrowed-closure-list`). 0.1.754 adopts 5 more `server` files than 0.1.753 (927 against 922); inferred: files whose declared inputs, taken from A's own tree, add the missing paths.
- **Status reasons** (verified, `squeal status --full`): 0.1.753 names every refused file "environment differs (only in fields an imported pass may differ in, but the import kept the export's keys)" (117 in setups 1 and 2, 718 in setup 3); 0.1.754 names them "closure list differs" (117, 3, 599). D10 finds no blocking difference for any project (`environmentDifferences: []`), although the local `e2e` environment hash differs from CI's.
- **Nothing ran.** Every store held only the import's results (`results.worktree_id = import:…`); the one baseline per store, the writer's lookup-only one, ended `abandoned`; A stayed `remoteState: "dormant"` with 0 running throughout.

## What limits the result

1. **Browser specs need `.ai/qa/test-env.json` in a dormant worktree, in both versions** (verified by experiment). Squawk's `runtimeFiles` select it for `packages/web/e2e/*.e2e.ts`. A dormant listing keys a runtime-selected file only when that file exists as a regular file (spec 026 D28.3 as amended 2026-12-03, `runtime-files.ts` `regularFileReason`); its content enters no key. Without it, A holds no `e2e` key, and 0.1.754's own re-key of all 114 (`import_rekeys`, not refused) adopts nothing (setup 1). The file is git-ignored and written by Squawk's test environment: 9 of 28 Squawk worktrees held it on 2026-12-05 (read). So in a new Squawk worktree at main, the browser specs stay `unknown` until a wake, under 0.1.754 too. In that state 0.1.754's status still reads "closure list differs" for them; the real cause is the missing key (inferred from `import_rekeys` and the key table).
2. **Fresh store: the first start adopts 174 of 2,259 in both versions** (verified by experiment). A dormant start keys before the import; the import stores CI's observed entries; A's keys are not computed again until its next start, so 1,968 files read "content differs" (`server` 0, `web` 0 at the first start, `results/*-first.json`). After one restart A's keys include the observed entries and the counts above hold. Squawk's store already held observed entries for these files from earlier runs and imports, and its daemons restart on idle exit, so the restarted counts are the ones that match Squawk. A brand-new clone of a project with `shared.ref` meets the first-start gap (open question 1).
3. **One branch shape per setup, one importer order.** The writer (B or C) never imported (its fetch was redirected to a missing path), so A imported first in every run, as Squawk's `0df31283` did. "B imports first" was not run. 0.1.754's restart re-keyed "0 of 3" (setup 1) and "6 of 9" (setup 3) files whose list changed; a walk by A, which only a wake gives, was not run.
4. **Pool setup differs from Squawk's.** A was dormant on a `local`-only stack in an isolated `XDG_CONFIG_HOME`, so no Proxmox or Agent37 machine could be leased. Squawk's stack has no `local` pool and keys with `remote-key` against its recorded machine (Node v26.13.0, linux, x64: the same triple as this host). Inferred: the keys are the same.

## Setup

| item | value |
|---|---|
| Export | `refs/squeal/cbeda929d7d4138c12a8f7408503abcbcc47d866` on GitHub (tree commit `d8eef468`), CI run 47440609716, written by Squeal 0.1.641, key format 21 (both pinned versions have key format 21). Import id `2f1b05aa66f82b8f` in every run, the id Squawk's store gave the same export on 2026-12-04, so the same bytes and environments. 39,553 results, 2,259 test files. |
| Clone | `git clone --no-hardlinks` of Squawk's objects into the scratch folder, `origin` set to `https://github.com/hearsay-tools/squawk.git`, `origin/main` fetched from GitHub (`0c3172d9`), `origin/HEAD` set. Its own `.git/squeal` store. Deleted at the end. |
| A | Worktree detached at `cbeda929`, `pnpm install --frozen-lockfile` (pnpm 12.11.2 from `packageManager`), Node 26.13.0 (`.node-version`). Dormant: `remote.json` `{"stack": ["local"], "start": "on-demand"}` for Squawk's URL. Setups 2 and 3 add `.ai/qa/test-env.json` holding a one-line placeholder (no copy of Squawk's, which holds credentials), written while A's daemon was stopped. |
| B (setups 1, 2) | Branch at `cbeda929` plus one commit deleting `packages/web/e2e/fixtures/appearance-action-proof.md` and `settings-mounted-proof.md` (both under `e2e`'s declared input `packages/web/e2e/fixtures/**`). Same install. |
| C (setup 3) | Branch at `41e867837`, 10 first-parent main commits before `cbeda929`, unchanged. 581 exported `server` files read a path `cbeda929` has and `41e867837` lacks (counted over the trees, `results/` README). |
| Writer daemon | No pool (eager), so its lookup-only start walks every test file and stores its lists: 2,285 `test_files` rows, all 121 `e2e` rows lacking both fixtures (B). `GIT_CONFIG_*` rewrote `https://github.com/` to a missing path, so it could not list `refs/squeal` (its log says so). Stopped once its lists were stored. |
| Steps per version | Fresh store; writer start, stop; A start (dormant listing in about 1.5 s, import about 12 s later); A stop and start; `squeal status --full --json` until 3 equal reads. `cycle.sh` for setup 3; setups 1 and 2 ran the same steps by hand. |
| Load | 2.6 to 10.3 on 16 CPUs, read before each step. |

## Open questions

1. A new clone's first dormant start adopts 174 of 2,259 here; the other 1,968 wait for the next start. Should the import's observed entries count as a list change for the 0.1.754 re-key trigger, so the first start adopts them? Not determined: the 0.1.754 code path was not read for why it does not.
2. Setup 3's 559 `server` files need A's own walk. Whether a dormant start should walk a file whose stored list came from another commit is the proposed row `start-borrowed-closure-list`.
3. Browser specs in a dormant worktree without `.ai/qa/test-env.json` (19 of 28 Squawk worktrees): is the regular-file rule (026 D28.3) meant to block an adopted CI pass when the runtime file is absent? Today the file is created only by a browser run.

## Sources

- Squeal `src/core/keys/runtime-files.ts`, `src/core/scheduler/bootstrap.ts` at `squeal--v0.1.754`; spec 026 D25 to D29; spec 018 D10, D11, D14 (amended 2026-12-05).
- Squawk: `squeal.config.json` (`runtimeFiles`, `inputs`, `shared.ref`), `.gitignore` line 55 (`.ai/qa/**`), `git ls-remote origin 'refs/squeal/*'` (193 refs on 2026-12-05).
- `~/.config/squeal/remote.json` (read: Squawk's stack is `proxmox`, `agent37-squawk`).
- Probes: `probes/import-shared-closure-proof/` (`env.sh`, `cycle.sh`, `store.mjs`, `count.mjs`, `results/`).
