# Wave 10c-1 R6: 032-315 through 032-318

**PASS 2c43164ea934b27a7c334b4127d367af45f53d4f**. Zero blockers, zero should-fix, zero nits. [R5-B1](wave-10c-1-r5.md) is closed. Doubling unrelated folders no longer increases config opens on a warm edit. All four R4-B1 schedules still reject the changed chain and recover on the next revision. Narrow re-review of `2bddf350ce..2c43164ea9` only.

## Verification

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD`: SHA above locally and on Linux x64 boat.dev. `git status --short`, `git diff --check` and `git diff --check 2bddf350ce..HEAD` silent. Clean after each build. `git diff --shortstat 2bddf350ce..HEAD`: 6 files, +265/-21. Under `rust/`: 4 files, +172/-21. The other two are the R5 review and repair brief.
- `git diff --name-only 2bddf350ce..HEAD -- src plugins ':(glob)**/Cargo.toml' ':(glob)**/Cargo.lock'` and `git diff --name-only --diff-filter=A 2bddf350ce..HEAD | grep -E '/tests/[^/]+\.rs$'`: no matches. `rg unsafe_code rust/Cargo.toml`: `unsafe_code = "deny"`.
- `pnpm install --frozen-lockfile` succeeded locally and on boat.dev. On boat.dev with Node `v26.13.0` then `v22.19.0` first on PATH, pnpm `12.15.0`: `pnpm run lint` checked 5506 then 5502 files, 3 warnings and 2 infos each; `pnpm run typecheck` and `pnpm run build` exited 0 on both. ESLint `10.13.0`, Oxlint `1.90.0`, TypeScript `6.0.3` for the worker fixtures.
- `squeal checks`; `squeal status --wait 60000 $(git diff --name-only 2bddf350ce..HEAD)` repeatedly exited 3 at revision 0: remote dormant, selection unknown. Pathless `squeal status --wait 60000` returned on quiet, 0 known failures, tests not listed. No affected Vitest verdict or local full suite. Rust checks below are separate.
- `gh run list -c $(git rev-parse HEAD)` and `gh run view <id> --json headSha,status,conclusion,attempt,jobs`: exact SHA, attempt 1. Rust `49881507837` succeeded (Ubuntu x64, Ubuntu ARM and macOS 26). Private material `49881507834` succeeded. Rust parity `49881507005` was `in_progress` at 2026-12-16 20:29 CET (Europe/Warsaw), step `Clone daemon on both Node pairings`. Its final result is unverified. No TypeScript full-suite run listed for this SHA.

From `rust/` on boat.dev, Cargo `1.100.1`, `SQUEAL_NODE` the selected executable, `SQUEAL_PEER_NODE` the other, `SQUEAL_REAL_HOSTS=1`, `SQUEAL_BIN=$PWD/target/debug/squeal`. Each exited 0 on both Nodes:

```sh
cargo fmt --check                                      # silent
cargo tree --locked -p squeal-cli > /tmp/tree$n         # 519 lines each
cargo clippy --locked -j 2 --features squeal-daemon/daemon-allocator --all-targets -- -D warnings
cargo build --locked -j 2 -p squeal-cli --bin squeal
T='cargo test --locked -j 2'; S=--test-threads=1
D="$T -p squeal-daemon --features daemon-allocator"
$T -p squeal-lint -- $S                                  # 2 unit + 81 integration passed, 0 ignored
$D --test store_and_engine -- --ignored analysis:: $S     # 4 passed, 175 filtered out
$D --test hook_process -- --ignored native::analysis:: $S # 5 passed, 85 filtered out
```

`grep -E 'squeal-(daemon|engine|code-pass|lint)|openssl|native-tls|aws-lc-rs|tokio|reqwest|hyper' /tmp/tree$n` found nothing. All 13 `pass::configs::flat::` cases passed per Node.

## R5-B1 closed: filesystem work

Rebuilt R4 `4a04fd82bf`, R5 `2bddf350ce` and R6 `2c43164ea9` in the same sandbox. `cargo test --locked -j 2 -p squeal-lint --test lint --no-run --message-format json` supplied each build's `squeal_lint`, `squeal_keys` and `tempfile` rlibs. The external `rustc --edition 2024` driver needed `-Ldependency` for Cargo's per-crate output folders, not `target/debug/deps`. No checkout instrumentation.

Repeated the [R5 component and layout probes](wave-10c-1-r5.md#reproduction-and-observed-cost) with the real provider, plain root config, fresh scratch store and one retained `LintPass` per run. Timed only `run` in the debug profile, without tracing. Order R5/R4/R6 on Node 26, R6/R4/R5 on 22. `/tmp/probe-r$i $n $size` with `n` the Node major. First pass / one-file edit in ms, N `src/components/widget{i}/index.js` files. Every run linted N then 1, zero hits, no failure or off reason.

| N | 26 R4 | 26 R5 | 26 R6 | 22 R4 | 22 R5 | 22 R6 |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 256 | 377 / 7 | 792 / 71 | 383 / 7 | 438 / 7 | 857 / 68 | 443 / 7 |
| 512 | 538 / 7 | 2311 / 130 | 582 / 9 | 667 / 7 | 2407 / 129 | 643 / 8 |
| 1024 | 949 / 7 | 8052 / 253 | 1070 / 9 | 1151 / 7 | 8404 / 256 | 1159 / 9 |

**Independent of timing**, `strace -c -e openat /tmp/probe-r$i $n $size` (Rust process only, first plus edit) gave identical counts on both Nodes. Separately, `strace -e openat -o <trace>` at N=32 and 64 isolated the edit: count opens with a basename argument starting `eslint.config.` after the second `O_TRUNC` of `widget0/index.js`. This excludes fixture setup, first pass and full-path reads for revision hashes.

| Opens, both Nodes | R4 | R5 | R6 |
| --- | ---: | ---: | ---: |
| All `openat`, N=64 → 128 | 11001 → 21441 | 51153 → 150825 | 15873 → 31065 |
| Edit only, config names, N=32 → 64 | 170 → 170 | 1904 → 3632 | 194 → 194 |

R6 retains the cost of pre-load pins and the full load proof. Its first-pass filesystem work scales like R4 here, without R5's `24 × D × P` term. The constant edit count is for config I/O, not total CPU: `Configs::prepare` still builds the folder set from the revision inventory.

`pnpm exec tsrs --fast -p tsconfig.build.json`; `{ find dist -name '*.js' | LC_ALL=C sort; git ls-files test | grep -E '\.ts$' | grep -v '^test/fixtures/'; } > /tmp/layout`. Mapped `dist/` to `src/` and added the root config: 5275 files, 236 folders. `/tmp/probe-r$i $n layout` linted 1641 under `src/**/*.js`, then one per edit to `src/cli/antigravity/init.js`, zero hits. Wall ms:

| Node | Build | First | Five warm edits | Median |
| --- | --- | ---: | --- | ---: |
| 26 | R4 | 3881 | 11, 11, 10, 10, 10 | 10 |
| 26 | R5 | 6493 | 72, 72, 73, 71, 71 | 72 |
| 26 | R6 | 3872 | 14, 13, 14, 13, 15 | 14 |
| 22 | R4 | 4321 | 10, 10, 9, 10, 11 | 10 |
| 22 | R5 | 6852 | 71, 71, 76, 72, 71 | 71 |
| 22 | R6 | 4090 | 14, 13, 13, 15, 15 | 14 |

R6 was 4 ms above R4's warm median on this layout, not identical to R4. The trace and the poison-sibling test distinguish that difference from repeated sibling scans.

## Provenance and retry paths

`/tmp/probe-r$i $n` repeated the [R4 reproduction](wave-10c-1-r4.md#independent-reproduction) on both Nodes and all three builds. Four SHA-1 files, `allowJs`, shared scratch store per schedule, committed `lint-worker.mjs`. The wrapper forwarded `prepare_configs` where present and copied `rules.mjs` to `sub/eslint.config.mjs` after the first real `refresh(None)` returned closure `["eslint.config.mjs"]`. Early `ignores` used the unwrapped provider. Direct `node node_modules/eslint/bin/eslint.js --format json -- sub/deep/a.js` changed from exit 0 to exit 1 with `no-debugger` throughout.

Both Nodes agreed. Tuples: `(hits, linted, outcome, SELECT count(*) FROM results)`. Each seed A was `(0,1,Pass,1)`.

| B schedule | R4 revision 0 | R5 and R6 revision 0 | R5 and R6 revision 1 |
| --- | --- | --- | --- |
| Typed, seeded | (1,0,Pass,1) | (0,0,Unknown,1) | (0,1,Fail,2) |
| Typed, cold | (0,1,Pass,1) | (0,0,Unknown,0) | (0,1,Fail,1) |
| Typed, seeded, early callback | (1,0,Pass,1) | (0,0,Unknown,1) | (0,1,Fail,2) |
| Untyped, seeded | (0,1,Fail,2) | (0,0,Unknown,1) | (0,1,Fail,2) |

Every R6 rejection named `lint input unavailable: sub/eslint.config.mjs (cannot prove its in-worktree bytes)`. No stale hit or new result. Listing that regular file as changed at revision 1 on the same pass produced `failed=None`, `off=None` and the real failure.

`/tmp/probe-r6 $n extra` independently got the same refusal on **both Nodes** for each case below:

- Write the nested config during root load, then exit 19. One worker start, no retry past the failed proof.
- Exit 19 once without editing. The replacement writes the nested config during load. Two distinct PIDs.
- Throw on initial config load. Repair via `Instance` refresh and write the nested config only in the replacement after `moved`. Observed PID sequence A, A, B.
- Import TypeScript only in `other/eslint.config.mjs` via `inputs` for `other/b.js`. Change the sibling before `refresh(None)`, without an intervening lint. The first typed snapshot caught it.
- After a successful `inputs` for `sub/deep/a.js`, add its parent config. Retained root refresh succeeded; the next `inputs` for the file refused it.

## What fits and next inputs

`provider/eslint/configs.rs:40-113` keeps growth detection and pins before fresh loads. `verify` compares only requested ancestors including root, never adopting an unpinned folder. `verify_snapshot` matches `program.ts`'s TypeScript package basename test. A lint reply alone does not mark the `session.ts:193-201` `relevant ??=` walk complete. Fresh, failed and first typed snapshots check all pins. `provider/eslint/mod.rs:151-195,283-286` discards `moved`, clears the declaration on close and recomputes freshness inside the retry loop, including respawn from `ask`. The bounded tests cover both plain and typed retained workers, poisoned siblings, and respawn inside `inputs`.

Keep the 16-file bound and the ancestor proofs around inputs, after hit reads and after lint before publication (`pass/rekey.rs:183-195`, `pass/parts.rs:95-132`). No D15 exception, key, provider version, SQL boundary or wire change. No `bench/` run. Slice 10c-2 owns the paired boat.dev comparison of TS 0.1.812 (`ace84ed8f3`) and the selected candidate on `ref`, `wt-3`, `wt-6` and `size-l`. This review is not landing or release approval.
