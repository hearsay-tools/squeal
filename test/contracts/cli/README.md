# CLI parity cases (spec 032 D7)

- `cases.ts`: one `CliCase` per command and fixture: `id`, `argv`, `nowMs`, and `recipe()`, which builds the stores with today's fixtures (`test/status/`, `test/code/`) in a fresh temporary repository and returns the directory to run in. A recipe may return a `CliFixture` with a scratch environment, a fresh `reference()` checkout for a writer, and a `verify()` check after each run. The case's contract test id is `cli/<id>`.
- `parity.ts`: the two runs. TypeScript's `main()` in process with `now` pinned; `$SQUEAL_BIN` in a process of its own with `SQUEAL_TEST_NOW_MS` pinned, the same environment otherwise. A case with `locale` sets exactly those of `LC_ALL`, `LC_MESSAGES`, `LANG` on both sides (`""` is set but empty) and runs TypeScript's `main()` in a Node process of its own, `ts-main.ts` through tsx: ICU reads the default locale once when Node starts, so the in-process run keeps this process's. `differences` gives one line per failed assertion: `exit code: ...` and `stdout: differs at byte N ...`. `compareStderr` adds the same byte check for stderr, including quiet JSON aliases and usage refusals.
- `status-cases.ts`, `status-recipes.ts` (row 032-08): pathless `status --json` in each worktree state: empty, unregistered, outside, no store, newer and older store, a daemon lock this process holds, a dead daemon's marks, failures with frames, a recovered store, daemon notes, code and lint, config problems, an unknown key, two `LC_ALL` locales, a harness session, `shared.ref`, older code and lint stores, an unreadable `HEAD`, a run whose `test_files` is not JSON (also a lone emoji, whose V8 message quotes a lone surrogate), a dropped `runs` table, a renamed `runs` column, an unknown revision trigger, and a locked lint or code store. A case with `ownProcess` runs TypeScript in a process of its own like a locale case: the test process reports the fixed test version (`test/fixed-version.ts`), the binary `package.json`'s. A case with `hold` (timing) locks a store before each side's run and releases it after: `status-holds.ts` takes the lock from a process of its own and drops it 4 s after this process acknowledges it, between the 1 s busy timeout and the 5 s retry. Each side must leave the locked section out and end before that release; one that ends after it fails as `fixture-inconclusive` with the timings.
- `public-cases.ts` (032-309a): both version flags in fresh processes, top-level help, `impact` and `reach` over overlapping closures, edits and coverage, named pagination, group simulation and missing stores. The repository-only `ps --locks --json` listing reads a scratch main store with no code store. `ps --json --repo` compares the outside-git refusal, including stderr. Even `--repo` snapshots include live host CPU and measured sample time, so two successful live snapshots are not a byte contract.
- `pool-cases.ts` (032-309a): `pools` and `remote` list, prune dry-run and untracked sleep refusal. Each uses a private home and XDG paths. After each run the registry must still have its original bytes.
- `ci-read-cases.ts` (032-309a): `ci proof` with an ignored edit and an export-guarded edit, and `ci select` keeping one test and selecting another from a local export. Neither changes Git refs, config or `FETCH_HEAD`.
- `ci-cases.ts` (032-309a): `ci record` preserves the child's stdout and nonzero exit. `ci publish` writes the exact export to separate local bare origins. `ci export` runs in independent clones at the same path (printed on stdout) and checks the written bundle or absence of output.
- `ci-cases.ts` (rows 018-108, 018-109 and 018-110 for spec 032 D13): `ci export` of parts that `ci record` wrote in the recipe with TypeScript's CLI from source. In `ci-export-withheld-shard`, shard 1/2 exports `a.test.ts` and shard 2/2 is withheld whole. In `ci-export-withheld-all`, one command withholds both files, so stdout is empty and the exit code is 1. Their stderr lines, and the setups this harness cannot build, are in `../ci/`. The self-check needs a bundle with the runtime folders the recipe's parts name (`dist/ci`, `dist/observe`, ...); without them the export refuses the parts as another environment.
- `checks-cases.ts` (row 005-164 for spec 032 D13): `checks` with a config whose `checks` groups were rejected: `checks-rejected-only` (an invalid `at: "on-demand"` and a non-object entry, so the defaults) and `checks-rejected-mixed` (an accepted group beside an invalid `at` and an unknown pytest project). Row 005-174 adds `checks-rejected-jest`: the hint names the top-level `jest` list beside an accepted sibling. The absent, empty and malformed files are in `../../cli/checks-config.test.ts`.
- `cli.parity.test.ts`: every case; skipped when `SQUEAL_BIN` is unset. A failure is judged by `../binary-gaps.ts`, which lists gaps per binary (`SQUEAL_BIN_KIND`: `typescript` for a wrapper around the bundle, else `rust`).
- `gaps.test.ts`: the gap list's verdicts (a listed gap that passes reads `UNEXPECTED PASS` and fails) and that every listed id names a case.
- `test-clock.test.ts`: `SQUEAL_TEST_NOW_MS` moves `status --json`'s clock fields.
- `squeal-ts.sh`: the TypeScript bundle as a binary, for the self-check. `SQUEAL_TS_BUNDLE` names another build of `squeal.mjs`.

No expected stdout is stored: the fixtures live in temporary directories whose paths appear in the output, and TypeScript in process is the reference on every run.

## Self-check, row 032-04 (2026-12-11)

Against the committed bundle (0.1.799, built before `SQUEAL_TEST_NOW_MS` existed):

```
SQUEAL_BIN=$PWD/test/contracts/cli/squeal-ts.sh SQUEAL_BIN_KIND=typescript \
  pnpm exec vitest run test/contracts/cli/cli.parity.test.ts
 × cli/status-json
FAIL cli/status-json × typescript
stdout: differs at byte 1141 (line 60, 3070 vs 3246 bytes): expected "  \"dirty\": true,", got "  \"dirty\": null,"
 Tests  1 failed | 1 passed (2)
```

`code-json` passed byte for byte. `status-json` differed only in clock-derived fields (`dirty`, `dirtyObservedAt`, `daemon.state` alive vs down, `runsOpen`, `outstanding`'s no-daemon standing): that bundle ignores the variable and reads the real clock. It passes once the plugin bundles are rebuilt with this row.

Against this branch bundled into a scratch directory outside the worktree (`esbuild` with `bundleOptions` of `src/harness/claude-code/build.ts`):

```
SQUEAL_TS_BUNDLE=<scratch>/dist/cli/squeal.mjs SQUEAL_BIN=$PWD/test/contracts/cli/squeal-ts.sh \
  SQUEAL_BIN_KIND=typescript pnpm exec vitest run test/contracts/cli/cli.parity.test.ts
 Test Files  1 passed (1)
      Tests  2 passed (2)
```
