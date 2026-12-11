PASS a1db50861b24a59d388200cb262e65a2b388a86c

Zero blockers. B1 is resolved. N1's original omissions are repaired, with one remaining nonblocking input noted below. N2's worker-owned documentation is resolved. Reviewed only `21e36346d1..a1db50861b`: four repair commits, nine files, on fresh branch `review/032w2-r2`. The earlier review is commit `0fb789b3d07d1fbe114acec3ad5c52bc47bc5776`, `reviews/wave-2.md`.

## Verification

Checks ran at the exact candidate. Install and build left the tracked tree clean. Rust commands ran from `rust/`, on the pinned toolchain through `~/.cargo/bin`, with `nice -n 10`, `--locked` and `-j 2` where applicable. In the table, `squeal` means `~/.codex/plugins/data/squeal-hearsay/bin/squeal`. Explicit parity runs were required by the brief; local bundles and the built Rust binary required `squeal hold --`. No local full Vitest suite or benchmark ran. External probes and the copied test used `/tmp/032r2-probes/`; they were removed before completion. Product code was not edited.

| Actual command | Actual result |
|---|---|
| `git fetch origin cand/032w2`; `git switch -c review/032w2-r2 a1db50861b24a59d388200cb262e65a2b388a86c`; `git rev-parse HEAD`; `git status --short`; `git log --oneline 21e36346d1..HEAD` | Exact requested candidate; clean tree; four repair commits |
| `pnpm install --frozen-lockfile` | Exit 0; lockfile current, 38 ms |
| `pnpm run lint`; `pnpm run typecheck`; `pnpm run build`; `git status --short` | All exit 0; no tracked build drift. Biome checked 5,200 files: three warnings and two informational diagnostics outside this repair |
| `nice -n 10 ~/.cargo/bin/cargo build --locked -p squeal-cli -j 2` | Exit 0; rebuilt the repaired debug binary, 1.30 s |
| `nice -n 10 ~/.cargo/bin/cargo fmt --all -- --check`; `nice -n 10 ~/.cargo/bin/cargo clippy --locked -p squeal-code -p squeal-cli --all-targets -j 2 -- -D warnings` | Both exit 0 |
| `nice -n 10 ~/.cargo/bin/cargo test --locked -p squeal-code -j 2` | Exit 0; five unit tests and both 1,200-string corpus tests pass |
| `SQUEAL_BIN=$PWD/rust/target/debug/squeal squeal hold -- timeout 600 pnpm exec vitest run test/contracts/cli/ --maxWorkers=2` | Node 26.13: exit 0, four files, 59 tests pass, including all 46 parity cases; 12.71 s |
| Same command with `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH` | Node 22.19: exit 0, four files, 59 tests pass; 14.01 s |
| `SQUEAL_BIN=$PWD/test/contracts/cli/squeal-ts.sh SQUEAL_BIN_KIND=typescript squeal hold -- timeout 600 pnpm exec vitest run test/contracts/cli/ --maxWorkers=2` | Exit 0; four files, 59 tests pass; 18.29 s. The committed bundle and source oracle agree, including the six locale cases |
| `SQUEAL_BIN=$PWD/rust/target/debug/squeal squeal hold -- timeout 600 pnpm exec vitest run --config /tmp/032r2-probes/vitest.config.mjs /tmp/032r2-probes/locale.test.ts /tmp/032r2-probes/mutation.test.ts -t 'independent locale matrix\|subprocess is\|cli/code-locale-empty-lc-all$' --maxWorkers=2` | Exit 0; three selected tests pass, 45 skipped. Independent store: 21 environments × two Nodes × text/JSON = 84 byte/exit matches. Also verifies source subprocess/in-process equivalence and environment isolation. Restored locale case passes |
| Same external configuration, copied parity test only, `-t 'cli/code-locale-empty-lc-all$'`, with its expected first byte changed `C` → `D` | Exit 1; one failure, 45 skipped: byte 0, expected `"Domplexity: 2 functions over 20"`, got `"Complexity: 2 functions over 20"`, both 134 bytes. Removing the one-character output mutation gives the passing run above |
| `strace -f -e trace=openat -o /tmp/032r2-probes/parity-config.trace env SQUEAL_BIN=$PWD/rust/target/debug/squeal squeal hold -- timeout 600 pnpm exec vitest run test/contracts/cli/cli.parity.test.ts -t 'cli/code-locale-empty-lc-all$' --maxWorkers=2` | Exit 0; one passes, 45 skipped. Trace records a successful read of the candidate's root `tsconfig.json`; neither path filter includes that file |
| `ps -eo pid,ppid,args` filtered for `ts-main.ts` and esbuild `--service` after the runs | No matching processes remain |
| `squeal checks`; `squeal status --wait 60000 rust/crates/squeal-code/src/collate.rs test/contracts/cli/cli.parity.test.ts test/contracts/cli/parity.ts test/contracts/cli/ts-main.ts test/contracts/cli/cases.ts test/contracts/cli/code-recipes.ts` | Status exit 3 because Rust has no test closure. Four selected TypeScript test files have current results and no known failures. Worktree: zero known failures, one of 2,820 files unknown. Background parity without `SQUEAL_BIN` is not proof of binary parity; the explicit runs above supply it |
| `gh run list --branch cand/032w2 --limit 8 --json databaseId,headSha,name,status,conclusion`; `gh run view 48863228937 --json headSha,status,conclusion,jobs`; `gh run view 48857882954 --json headSha,status,conclusion`; `gh run view 48863228937 --job 150259511728 --log-failed` | Exact candidate: Rust [48863228883](https://github.com/hearsay-tools/squeal/actions/runs/48863228883), Rust parity [48863228987](https://github.com/hearsay-tools/squeal/actions/runs/48863228987) and Private material [48863229097](https://github.com/hearsay-tools/squeal/actions/runs/48863229097) completed success. CI [48863228937](https://github.com/hearsay-tools/squeal/actions/runs/48863228937) completed failure; details below. Earlier CI 48857882954 now completed success |
| `git diff --check`; `pnpm run check:private -- a1db50861b24a59d388200cb262e65a2b388a86c`; `git diff a1db50861b..HEAD --name-only`; `git status --short` | Exit 0; only this review file differs from the candidate; clean tree after commit. Private-material check passes, with its local private-denylist rule skipped because the environment value is empty |

CI's only failed job is Node 22 shard 1/6: `test/runner-host/remote/providers/agent37-git-sync.test.ts:157`, “follows an amend, a branch switch, a detached HEAD and a history it never had”, timed out at 5,000 ms. The shard reports 4,472 passed, one failed, two expected failures and 14 skipped. All other active jobs passed. This file and its production mechanism are unchanged by the four repair commits. The timeout's cause is **unverified**, not a proven regression or an additional blocker in this bounded re-review. The failure remains unresolved; there is no passing full-suite CI result for this candidate. The earlier `run-triggers.test.ts` failure is resolved by the successful rerun on `21e36346d1`. A release still requires passing exact-commit CI.

An initial external matrix run lost its shared fixture after the first test because the imported helpers clean up after each test. It reported spawn `ENOENT` for the removed working directory. Keeping the matrix within one test corrected the probe; the successful run above checks every row. That probe error was not a candidate failure.

## Per-finding verdicts

### B1: resolved, proven

`rust/crates/squeal-code/src/collate.rs:41` now selects the first **present** value of `LC_ALL`, `LC_MESSAGES`, `LANG`. An empty value selects `und`; an absent value falls through. The corrected unit test and six new text/JSON parity cases exercise both empty overrides and the Polish control. This meets D10's ICU sorting rule and the pathless byte-parity goal for the reported failure.

I rebuilt the original reproduction independently, using `seed({})`, `codeStore`, `putFile`, `fn("f", 21, 1)` and `measured` to write failures at threshold 20, `changedAt: 2`, for `ss.ts` and `ś.ts`. Both stores were closed before reading; session variables were removed and `SQUEAL_TEST_NOW_MS` pinned to `NOW`. The Rust binary and committed TypeScript bundle agree in text and JSON, exit 0, on Node 22.19 and 26.13.

The full `NOTES.md` locale table was reproduced on both Nodes:

| Environment family | Node locale and observed ordering; Rust output agrees |
|---|---|
| All three absent | `en-US`; `ś.ts` before `ss.ts` |
| Present-empty `LC_ALL`, `LC_MESSAGES` or `LANG`, including empty `LC_ALL` over Polish `LC_MESSAGES` | `und`; `ś.ts` before `ss.ts` |
| Polish `LANG`, `LC_MESSAGES` or `LC_ALL`; Polish `LC_ALL` over English `LANG` | `pl-PL`; `ss.ts` before `ś.ts` |
| English `LC_ALL` over Polish `LC_MESSAGES`; `C`, `POSIX`, `C.UTF-8` overriding Polish `LANG`; `LANG=C` | `en-US`; `ś.ts` before `ss.ts` |
| `LC_COLLATE`, `LC_CTYPE`, `LANGUAGE` alone; English or empty `LC_COLLATE` beside Polish `LANG` | Those variables are ignored; absent base is `en-US`, Polish base stays `pl-PL` |
| `LC_ALL=zz_ZZ.UTF-8` | `zz-ZZ`; root ordering |
| `LC_ALL=pl_PL@euro` | Node resolves `pl-PL-x-lvariant-euro`; Rust drops the modifier and uses `pl-PL`. Both order this fixture Polish, as the notes claim |

The modifier check proves this documented case, not every POSIX modifier. No broader collation claim is added by this re-review.

### N1: original omissions resolved; one residual nonblocking note

Both workflow path lists now include all of `test/**`, the dependency manifests/lockfile, Vitest configuration, the workflow itself, `src/**` and `rust/**`. This closes the omissions named in the first report. The separate parity workflow remains a sound D2/D7 integration choice.

**R2-N1 [proven omission, nonblocking]:** `.github/workflows/rust-parity.yml:10` and `:20` still omit root `tsconfig.json`. The traced parity invocation reads it successfully; it is an input to TypeScript transformation and module handling. A change confined to that file skips parity. Add `tsconfig.json` to both lists. No resulting stdout regression is demonstrated, so this is not a blocker. The build-only `tsconfig.build.json` is not needed by this source-based parity job.

### N2: scoped documentation resolved

`rust/crates/squeal-code/NOTES.md:3` correctly names `rust-parity.yml`, its actual triggers and 46 cases. Its locale table agrees with the independent experiment. Coordinator-owned spec, board and status updates are explicitly excluded from this candidate and this verdict, per the re-review brief.

## Repair seams and regressions

- `parity.ts` and `ts-main.ts` import the same `src/cli/main.js`. Both supply the same arguments, stdout capture, ignored stderr, cwd, environment and pinned `now`. Only locale cases switch to a child process, allowing ICU to initialize from the child's environment. Other cases retain the original in-process path. The probe directly compared those paths on one ordinary store and obtained identical bytes and exit code.
- `caseEnv` clones `process.env`, clears all three ICU locale variables for a locale case, and applies that case's values. Sequential Polish/empty-override calls leave the parent environment unchanged, and an ordinary case afterwards retains its inherited locale. There is no shared-environment mutation.
- Spawn errors and signals are reported; `cli.parity.test.ts:30` rejects an oracle error before judging differences. Each new recipe returns nonempty successful output with both paths. The actual case's one-character red/green proof rules out a vacuous pass. The six cases are outside the gap list. `spawnSync` waits for the child, applies the existing 30-second limit and reaps it; no leftover child or esbuild service was observed.
- The repair changes only locale selection, its tests/harness, workflow triggers and documentation. No store write path, migration, socket, frozen surface or product subprocess was added. The subprocess belongs only to the parity oracle. Earlier settled store, policy, dependency and size findings are not reopened.

## Inputs for Wave 2b

The interfaces and budgets in the first review still apply to 032-11 (extend policy in place), 032-12 (presence/liveness), 032-13 (short snapshot section reads) and 032-08 (status assembly after those seams settle). Reuse `Collation::from_env` for default-locale ordering. Add future CLI parity cases to the existing fixture/clock/session harness; give a case `locale` when ICU initialization must vary. Carry R2-N1 into the next workflow edit, and fold the coordinator-owned D2/D7/D12, board and status wording as planned. No repair is required before accepting B1's fix.
