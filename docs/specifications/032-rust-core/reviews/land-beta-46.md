PASS 0f7c7f71a2dcbe1f5fd1fdcf3b9d8e50722d1cdb

Zero blockers. Merge-only review of published betas 35 through 46 into main. Parents are main `e54b0b7c39361436a9db250ca7dc367ad149f4ff` and beta.46 `96a927d469c14c2441dfb655aa78a262d976601d`; their common base is beta.34 `5ad8603ab9865321cf2057fd9fd54ec2f7e807d5`. Previously reviewed beta behavior was not reviewed again. This PASS does not replace exact-commit CI or authorize publication.

## Verification

Git inspection used `GIT_NO_REPLACE_OBJECTS=1`. HEAD and both parents match the brief. Compared object identities and modes over the union of all four trees. The isolated sandbox reconstructed the exact candidate tree `f315cb7354eb35db30368ebbbfc967588f99c909` and restored the exact candidate as HEAD before checks. An independent source audit also inspected the overlapping resolutions.

Execution used this reviewer's own secret-free boat.dev sandbox. Install and quality checks used Node 26.13.0 and pnpm 12.15.0. Focused tests also used Node 22.19.0. No full suite, Rust rebuild, benchmark, push, live checkout, installation, store or remote pool was used. `rust/` is identical to the already reviewed beta.46 tree.

| Check on the verified candidate | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0; lockfile up to date; 488 supply-chain entries verified |
| `pnpm run build`, then `git diff --exit-code` | Both exit 0; no tracked build drift |
| `pnpm run lint` | Exit 0; 5,580 files; 3 warnings and 2 informational diagnostics; no fixes |
| `pnpm run typecheck` | Exit 0 |
| `pnpm run check:board` | Exit 0; 161 files, 536 open and Triage rows |
| `pnpm run check:private e54b0b7c39361436a9db250ca7dc367ad149f4ff` | Exit 0; 8,130 added lines in 118 files; private denylist unavailable and explicitly skipped |
| Node 26 focused version/installer files | 185 passed, 1 failed in 148.32 s; setup timeout described below |
| Node 26 isolated failing case | 1 passed in 1.94 s; other 89 cases excluded by the name filter |
| Node 22 focused version/installer files | Exit 0; 11 files, 186 tests passed in 164.12 s |
| Final sandbox tracked status | Empty; HEAD and tree still match the candidate |

The focused command was `pnpm exec vitest run --maxWorkers=4` with these explicit paths:

- `test/version-sensitive.test.ts`
- `test/fixed-version.test.ts`
- `test/harness/version.test.ts`
- `test/harness/antigravity/plugin-version.test.ts`
- `test/harness/antigravity/plugin-schema.test.ts`
- `test/harness/codex/packaging/runtime-version.test.ts`
- `test/cli/install-antigravity.test.ts`
- `test/cli/install-sh-codex.test.ts`
- `test/cli/install-sh-loaded-writers.test.ts`
- `test/cli/install-sh-native-stop.test.ts`
- `test/cli/install-sh-rust.test.ts`

Squeal's `checks` reported zero selected test files; registration reported a dormant remote and unlisted tests. There is no affected-test proof from that service for this candidate. The explicit isolated commands supply the evidence above. No new performance path was introduced by the merge; no benchmark was assigned or run.

## Preservation

All 188 paths changed only on main retain main's objects and modes. All 113 paths changed only on beta.46 retain beta.46's objects and modes. All 37,821 paths unchanged on both sides remain unchanged. No one-sided change, deletion or mode was discarded; there is no novel change outside the 26 overlapping paths. The candidate contains 38,148 tracked entries.

The entire `docs/` and `bench/results/` trees equal main. The whole `bench/` tree also equals main. Relative to main, every changed path is explained by beta changes or the declared version/build resolutions.

The complete `rust/`, `src/`, `scripts/` and `.github/` trees equal beta.46. The only `test/` differences from beta.46 are main's eight benchmark paths: `bridge.test.ts`, `edit-limit.test.ts`, `lost-coverage.test.ts`, `sampling.test.ts`, `stores.test.ts`, `used-cell.test.ts`, `used-fixture.ts` and `used-store.test.ts`, all under `test/bench/`. Each equals main. The lockfile equals beta.46, preserving its dependency updates; the root manifest equals beta.46 except the stable version stamp.

## Overlapping files

These are all 26 paths changed on both sides since beta.34. Read their resolutions and their deltas against both parents. No overlapping Rust, source, script, workflow or test file required a combined resolution.

- `install.sh`
- `package.json`
- `plugins/claude-code/.claude-plugin/plugin.json`
- `plugins/claude-code/package.json`
- `plugins/claude-code/dist/cli/squeal.mjs`
- `plugins/claude-code/dist/post-tool-batch.mjs`
- `plugins/claude-code/dist/pre-tool-use.mjs`
- `plugins/claude-code/dist/session-end.mjs`
- `plugins/claude-code/dist/session-start.mjs`
- `plugins/claude-code/dist/stop-slow.mjs`
- `plugins/claude-code/dist/stop.mjs`
- `plugins/claude-code/dist/user-prompt-submit.mjs`
- `plugins/claude-code/dist/waiter.mjs`
- `plugins/opencode/package.json`
- `plugins/opencode/dist/cli/squeal.mjs`
- `plugins/opencode/dist/hooks/after.mjs`
- `plugins/opencode/dist/hooks/before.mjs`
- `plugins/opencode/dist/hooks/end-turn.mjs`
- `plugins/opencode/dist/hooks/end.mjs`
- `plugins/opencode/dist/hooks/prompt.mjs`
- `plugins/opencode/dist/hooks/register.mjs`
- `plugins/opencode/dist/hooks/stop.mjs`
- `plugins/opencode/dist/hooks/wait.mjs`
- `plugins/pi/package.json`
- `plugins/pi/dist/cli/squeal.mjs`
- `plugins/pi/dist/worker.mjs`

`install.sh` equals beta.46 except `SQUEAL_VERSION=0.1.812`. The root manifest likewise changes only its version relative to beta.46. The plugin metadata and generated version substitutions consistently retain stable `0.1.812`. The generated CLI differences also remove the bootstrap `enableOnlyYarn` helper: `src/core/runner-host/remote/providers/bootstrap/node.ts:62` explicitly eliminates it for the frozen stable build. Build reproduction confirms the combined output rather than accepting a hand-edited half of either bundle. `git ls-files -u` is empty; a source/workflow/test conflict-marker scan found no matches.

## Version and installation selection

Root package, installer stamp, Claude Code, OpenCode, Pi, Antigravity and Codex runtime all remain `0.1.812`. The fixed Codex adapter remains `1.0.4`; its historical seed remains `0.1.368`, unchanged from main. They are separate versioned artifacts, not a merge-selected rollback.

The opt-in native pins consistently name `0.2.0-beta.46`: the installer's native fallback, Rust updater default, Codex and Antigravity beta exceptions, builder exception and matching tests. Older nearby beta literals found outside historical documents/results are explicit negative test cases, not active defaults. With no arguments, the installer's final dispatch calls ordinary `install()` with the stable stamp. Only explicit native/prerelease/version options enter native selection. The Rust updater likewise uses latest stable without prerelease and pins beta.46 with `--prerelease`. Existing installer cases exercise both the stable Codex provisioning path and the native beta's stable harness exceptions, including the default prerelease target.

## Notes and remaining gates

N1, proven test-run failure, not a proven merge defect: on Node 26, `test/cli/install-sh-rust.test.ts` case `cleans up a detached store after losing the daemon before ping` timed out at `test/cli/install-ts-writers.ts:182`, waiting five seconds for its test daemon's store socket before invoking the installer. The unchanged helper was outside the merge resolutions. The exact candidate, unchanged, passed that case alone using `--maxWorkers=1 -t 'cleans up a detached store after losing the daemon before ping'`, and passed all 186 selected tests together on Node 22. Retain the initial failed run; the later passes do not establish its cause or prove general reliability. The version assertions themselves passed.

N2, unverified private rule: the secret-free sandbox had no `SQUEAL_PRIVATE_DENYLIST`. The private check passed its public path/transcript rules and warned that it skipped the denylist. Exact CI remains responsible for the complete private-material gate; no secret was forwarded to the sandbox.

At final observation, [bundles 51587062552](https://github.com/hearsay-tools/squeal/actions/runs/51587062552) had passed on the exact candidate. [CI 51587062680](https://github.com/hearsay-tools/squeal/actions/runs/51587062680), [Rust 51587062563](https://github.com/hearsay-tools/squeal/actions/runs/51587062563) and [parity 51587062546](https://github.com/hearsay-tools/squeal/actions/runs/51587062546) were still in progress at that same SHA. They were not awaited. This review claims no full-suite pass. The coordinator must apply the ordinary exact-commit CI landing gate.
