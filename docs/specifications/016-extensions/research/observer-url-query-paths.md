# Observed `?query` paths and the browser file left `unknown`

Researcher bca686cf, 2026-12-06. Code read at origin/main 0.1.760; the incident ran 0.1.759 (no change to the files below between them). Evidence: the cezar store (read-only, `node:sqlite` `readOnly`), its daemon log for worktree `a4a50e0b85347e4a`, cezar at `1045694ef` (task fa40ed98), Vite 8.1.4 as cezar installs it. Probe: a throwaway script outside the repository (below), Node 26.

Owning spec: the rule that flags the file is 011 C4 ("Scheduler and result validity", the paragraph on observed paths, task 001-134; the same text is 001 D5 as amended). The observed-path pipeline is 016 D4. Filed here as the brief asks.

## Answers

| # | Question | Answer | Tag |
| --- | --- | --- | --- |
| a | Which observer recorded the paths; where a URL became a path | Squeal's runtime recorder, in the Vite dev-server child the test spawns. Vite, not Squeal, turned the request URL into a filesystem path: `getHtmlFilename` joins the raw URL, query included, to its root and calls `fs.existsSync` on it. The recorder records that string as a read. Squeal's own URL-to-path seams already drop `?query` and `#hash`. | verified by experiment (recorder); read in source code (Vite) |
| b | How run-varying paths flag the file | The paths never exist on disk. Each run names a new directory (`completion-<pid>`), so each is first hashed after its run began: `firstSeen`. The result is stored under no key, and at the third such run in a row the file is `unknown`. No existing exclusion applies: the paths are not git-ignored, not written, not under a written directory, and `runtimeFiles` takes exact paths only. | read in source code; read in logs/store |
| c | Effect on `squeal run browser <file> --wait` | The file ends as "ran, nothing recorded" with this reason, and the checkpoint counts it failed. Before the mark, every run of the file already stored nothing. That is the full cause of zero local results for the three Vite-fixture browser files. It is not the cause for the other browser files. | read in source code; read in logs/store |

## (a) The observer and the URL-to-path seam

1. The test spawns the server. `vite-fixture.ts` `spawnViteFixture` runs `node e2e/fixtures/vite-server.mjs <tmp dir> completion-<pid>` (cezar, `packages/web/e2e/vite-fixture.ts:31-37`; name at `completion-controls.e2e.ts:15`). The recorder puts itself into every child's `NODE_OPTIONS` and names the test file in `SQUEAL_OBSERVE` (`src/runners/observe/recorder.cjs:15-19`, `spawn.cjs`). So the Vite server's own `fs` calls are recorded for `completion-controls.e2e.ts`. `read in source code`.
2. The fixture plugin serves `/.e2e-fixtures/<name>/index.html` from a temp folder. It passes the raw `req.url`, query included, to `server.transformIndexHtml(req.url, …)` (`e2e/fixtures/vite-server.mjs:43-45`). Stock Vite's own middleware passes `cleanUrl(req.url)` instead (Vite 8.1.4 `dist/node/chunks/node.js:25046`, `:25086`). `read in source code`.
3. Vite builds the filename from that URL and stats it. `getHtmlFilename` does `decodeURIComponent(normalizePath(path.join(root, url.slice(1))))` (`node.js:24884-24887`), and `devHtmlHook` calls `fs.existsSync(filename)` (`node.js:24929`). Result: an `existsSync` on `<root>/packages/web/.e2e-fixtures/completion-228594/index.html?view=automation-edit`. `read in source code`.
4. The recorder wraps `existsSync` as a read, `f` (`src/runners/observe/fs.cjs:234`). For a string argument, `toPath` is `path.resolve(p)` (`recorder.cjs:147-148`): a string's `?` is a legal POSIX filename character, so it is kept. A `URL` argument goes through `fileURLToPath` (`recorder.cjs:149`), which drops the query. Module resolution strips the query too (`withoutQuery`, `recorder.cjs:276`, used at `:289`, `:298`). `observedInputs` (`src/runners/observe/inputs.ts:56`) keeps the path: it is a project path, not written, and not a directory. `read in source code`.
5. Probe. A parent process runs under `node --require src/runners/observe/recorder.cjs` with `SQUEAL_OBSERVE={"out","root","file"}` and spawns a child. The child does what Vite does for two URLs, then an `existsSync(new URL("file://…/viaurl/index.html?view=x"))`. The recorded line, for the parent's test file: `.e2e-fixtures/completion-111/index.html`, `.e2e-fixtures/completion-111/index.html?view=automation-edit`, `viaurl/index.html`. The string keeps its query. The `URL` loses it. `verified by experiment`.

The Vite package lookups add more paths of the same kind: `.e2e-fixtures/completion-<pid>/package.json`, `.e2e-fixtures/package.json`, and a listing of `.e2e-fixtures/`. Vite reads these for the virtual module ids that `resolveId` returns under `packages/web/.e2e-fixtures/<name>/` (`vite-server.mjs:34`). `read in logs/store`; the Vite call site is `inferred`.

So no Squeal seam turns a URL into a path without stripping the query. Stripping `?…` from string paths in the recorder would mis-key a real file whose name holds `?`. It would also not fix the incident: the `index.html` sample, which has no query, fails the same way.

## (b) How these paths flag the file

Chain, for each run (`src/core/scheduler/observed.ts`, `observedGrowth`):

1. The paths reach `inputsOfReads`. `checkIgnored` says none is ignored: cezar's `.gitignore` has no rule for `.e2e-fixtures` (`git check-ignore` exits 1). `scratchOf` drops only git-ignored paths below a written directory (`observed.ts:185-197`), and nothing was written under `packages/web/` (the files are in `tmpdir`). So all the paths are kept as `add`. `read in source code`.
2. `keys.track` hashes them, as absent (`keying.ts:1189-1205`, `#seed` `:1320-1327`). Each one was first hashed after `beginRun` (`:1219-1238`), because its pid directory never existed before. So every growth path is `firstSeen` (`observed.ts:96-102`). `read in source code`.
3. `storeDecision` returns `first-seen` (`store-decision.ts:174-176`): nothing is stored. The paths still join the shared observed set (`writeSeen` in `record-tier.ts` `endRecord`). `rerunFirstSeen` raises `discards` (`ledger.ts:689-704`). At `MAX_DISCARDS = 3` (`ledger.ts:80`) the file is `unknown` with "3 runs in a row read paths no earlier run had read". The next run uses a new pid, so it can never succeed. `read in source code`.
4. The store matches this. `unknown-files:a4a50e0b85347e4a` holds the file at revision 6 with the three `completion-228594` samples; it was written at 21:58:33Z, the end of run `0fa56aa5`. Five runs of the file completed in a row at revision 6 (21:54:01Z to 21:58:33Z), and none stored a result. `observed.e2e` holds 80 `.e2e-fixtures` paths for three files: 44 with `?`, and 10 pid directories for `completion-controls` alone. `read in logs/store`.
5. The trigger came from cezar. Commit `965c4e576` (2026-12-05 00:01Z, #4921) moved the fixture files out of `packages/web/` into `tmpdir`. Before that, the run wrote the files itself, so they were "written" and left out of the inputs. Local (non-import) results before and after that commit: `completion-controls` 168 then 0, `completion-strip` 269 then 0, `run-header-ci-wait` 193 then 0. These are the three files that use `spawnViteFixture`. `read in logs/store`.
6. The current rule is meant to work this way. Spec 011 C4 says "at the third in a row the file is `unknown` until its key changes, so a file that reads a new path every run cannot re-run forever". `test/scheduler/first-observation.test.ts` (`NEW_PATH_TEST`, lines 43-50 and 183-205) pins the same case: an `existsSync` of `data/new-${Date.now()}.txt` gives three passes, nothing stored, then this reason. `read in source code`.

Existing rules that look relevant, and why none applies:
- Row 026-107 / spec 026 D8.5: this is placement (where a file runs), and only for a git-ignored path that exists here. These paths are neither ignored nor present. `read in source code`.
- `runtimeFiles`: takes exact paths and rejects `?`, `*` and other glob characters (`src/core/keys/runtime-files.ts:9-24`), so it cannot name a pid-varying path. It applies and protects named files; it does not exclude them. `read in source code`.
- `observe.runtimeInputs: false`: a policy for the whole repository (`types/policy.ts:80`). It would drop observed inputs for every project. `read in source code`.
- Git-ignoring `.e2e-fixtures/` would not help. Ignored paths are kept as extra files and are still `firstSeen` when first hashed during a run (`observed.ts:40-46`). `inferred` from source code.

Counter detail not determined: five runs completed before the mark, not three. A `discard` whose key moved resets the count to 0 (`ledger.ts:658`), which may have happened. Telling which runs counted needs the run logs, which were not read.

## (c) Effect on `squeal run browser … --wait`

`Ledger.markUnknown` (`ledger.ts:598-638`) discharges the file, removes it from the queue, marks it failed in the open checkpoint, and ends it. `unknownFileText` (`src/core/status/unknown-files.ts:213-219`) prints `e2e: packages/web/e2e/completion-controls.e2e.ts: ran, nothing recorded: 3 runs in a row read paths no earlier run had read (paths: …)`. The file stays `unknown` until its key changes; the agent gets no pass, even though every run passed. Before the mark, each first-seen run also stored nothing, so a `--wait` that ends earlier reads the file as running or not run. `read in source code`; the outcome per run is `inferred` from step (b)3.

Interaction with `research/browser-group-zero-results.md` (another researcher's file, not read here): this cause explains zero local results for the three Vite-fixture files only. `composer.e2e.ts` does not use the fixture and also has 0 local results after 2026-12-05 00:01Z (175 before). `activity.e2e.ts` has 20. So a second cause exists, and that file should own it.

## Fixes

1. **cezar-side, no Squeal change (recommended first).** In `e2e/fixtures/vite-server.mjs:45`, pass `new URL(req.url ?? '/', 'http://fixture').pathname` to `transformIndexHtml`, as stock Vite does. That removes the `?view=` paths. Also drop `process.pid` from the fixture names (`completion-controls.e2e.ts:15`, and the same pattern in `completion-strip` and `run-header-ci-wait`). Nothing is written under `.e2e-fixtures/<name>/` any more, so a fixed name cannot collide across worktrees. With fixed names, the first run is `firstSeen` and the next run stores, because the absent paths now have pre-run evidence. The 80 stale pid paths stay in `observed.e2e`. They are absent everywhere, so they key consistently, but nothing removes them (not determined: whether any observed-set pruning exists). No spec change.
2. **Squeal: a reason that names the cause (small; no semantics change).** When every `firstSeen` sample was absent at the record and the run wrote none of them, add to the reason that the paths did not exist and that a name changing every run (a pid, a time) is a new input each run. Spec 011 C4's reason text changes, plus the pinned regex in `first-observation.test.ts:200-203`. The agent can act on this (hook-text rule).
3. **Squeal: absent non-ignored paths get pre-run evidence (changes 011 C4 / 001 D5; needs the human).** The stat cache holds every file git sees (`#declarable`, `keying.ts:1176-1178`). So a non-ignored path that is absent from it at `beginRun`, with no revision adding it during the run, was known absent before the run. It need not be `firstSeen`. The `appear` case (absent at read, created during the run) stays `firstSeen`, because the path is present at the record. This contradicts `NEW_PATH_TEST`, which pins the opposite. On its own it trades `unknown` for churn: each run adds new pid paths to the shared set and moves the key of every worktree. So fix 1 is still needed (`inferred`). Not recommended without the human's call on that tradeoff.
4. **Not recommended: strip `?…`/`#…` from string paths in the recorder.** This is the brief's suggested seam. It mis-keys real files whose names hold `?`, and it leaves the `index.html` and `package.json` paths, which fail the same way.

Failing-test idea, for fix 2 or 3, in the existing harness `test/scheduler/first-observation.test.ts` (`openHarness` from `vitest-harness.ts`, `OBSERVING` policy). Add a test file that spawns a child `node -e` whose script calls `existsSync(join(root, \`fx-${process.pid}/index.html?view=a\`))`. Expect, for fix 2, the reason to name the paths as absent; for fix 3, a stored pass at the second run. For the recorder alone, `test/runners/observe/read.test.ts` (helpers in `helpers.ts`) can assert that a string path keeps `?view=a` and a `URL` drops it. That pins the current behaviour, so a later "strip" change is a visible decision.

## Open questions

- Should absent observed paths enter the shared observed set at all, and is the set ever pruned? 80 dead pid paths now key three files in every worktree. Not determined.
- Why five runs, not three, before the mark (above).
- Fix 3's residual: a path present at read and deleted by another actor before the record. Does the watcher's revision during the run always catch it? `inferred` yes for watched (non-ignored) paths, not verified.

## Sources

- Squeal 0.1.760: `src/runners/observe/{recorder.cjs,fs.cjs,inputs.ts}`, `src/core/scheduler/{observed.ts,keying.ts,ledger.ts,store-decision.ts,record-tier.ts}`, `src/core/keys/runtime-files.ts`, `src/core/status/unknown-files.ts`, `test/scheduler/first-observation.test.ts`; specs 011 C4, 001 D5, 016 D4, 026 D8.5.
- cezar `1045694ef`: `packages/web/e2e/{completion-controls.e2e.ts,vite-fixture.ts,fixtures/vite-server.mjs}`, `.gitignore`, `squeal.config.json` (`runtimeFiles`, `remote.alwaysLocal`), commit `965c4e576`.
- Vite 8.1.4, `node_modules/.pnpm/vite@8.1.4…/dist/node/chunks/node.js` lines 24860-24935 and 25041-25086.
- cezar store: `meta` keys `unknown-files:a4a50e0b85347e4a` and `observed.e2e`; tables `runs`, `results` and `checks`; daemon log `daemon-a4a50e0b85347e4a.log` 21:54-21:58Z.
