# Wave 10c-1 R5: 032-315 through 032-318

**FAIL 2bddf350ce9fa6726f0856ebd64c73d3f1110d67**. One proven blocker (R5-B1), zero should-fix, zero nits. [R4-B1](wave-10c-1-r4.md) is closed: neither a stale ESLint hit nor a contaminated result survived. The repair now walks the whole revision's folder set four times per 16-file lint part, even for an untyped root-only config. This is a measured regression in the changed code, not a JS parity quirk or a timing-only CI failure.

## Verification

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD`: pinned SHA above locally and on Linux x64 boat.dev. `git status --short` empty before and after builds. `git diff --shortstat 4a04fd82bf..HEAD`: `8 files changed, 441 insertions(+), 35 deletions(-)`. `git diff --check` and `git diff --check 4a04fd82bf..HEAD` silent on both Nodes.
- `git diff --name-only 4a04fd82bf..HEAD -- src plugins ':(glob)**/Cargo.toml' ':(glob)**/Cargo.lock'` and `git diff --name-only --diff-filter=A 4a04fd82bf..HEAD | grep -E '/tests/[^/]+\.rs$'`: no matches. `rg unsafe_code rust/Cargo.toml`: `unsafe_code = "deny"`.
- `pnpm install --frozen-lockfile` locally and on boat.dev. For `v` in `26.13.0 22.19.0`, `export PATH=$HOME/.nvm/versions/node/v$v/bin:$PATH; node -v; pnpm -v`: `v26.13.0`, `v22.19.0`, pnpm `12.15.0` both. Per Node, exit 0 locally: `pnpm run lint` checked 5500 files, 3 warnings, 2 infos; `pnpm run check:board` 161 files, 331 open and Triage rows, ok; `pnpm run check:private` 9291 added lines in 144 files, ok (local denylist empty, rule skipped); `pnpm run typecheck`; `pnpm run build`.
- `squeal checks`; `squeal status --wait 60000 $(git diff --name-only 4a04fd82bf..HEAD)` exit 3, initially dormant, then no matching closures. `squeal status --wait 60000` returned on quiet at revision 19, 0 known failures, 0 running, 0 queued, 1 unknown of 2893 (`test/checkout/left-under.test.ts`, lookup-only). No full local Vitest run.
- `gh run list -c $(git rev-parse HEAD)`; `gh run view <id> --json jobs,attempt` and `gh run view <id> --attempt <n> --log-failed`. Private material 49865436872 passed. Rust 49865437192 Ubuntu x64 and ARM passed. macOS 26 failed attempt 1 in `launch::entry::steps::slow_enters_during_fast_record_grace_before_end`, attempt 2 in `ps::a_docker_child_holding_stdout_does_not_hold_the_command` and `remote::pools::daemon_owns_sleep_until_settled_and_only_none_falls_back`. Rust parity 49865436876 attempt 1 failed in `hook_read::first::fresh::final_refusal_rolls_back_the_real_pin_and_view` (`DatabaseBusy`, `journal.rs:157`). These failures are outside the delta, not attributed to this repair. No TypeScript full-suite result listed for this SHA.

From `rust/` on boat.dev per Node, same PATH order, Cargo 1.100.1, `SQUEAL_NODE=$(command -v node)`, `SQUEAL_PEER_NODE` the opposite executable, `SQUEAL_REAL_HOSTS=1`, `SQUEAL_BIN=$PWD/target/debug/squeal`. All commands exited 0:

```sh
C=~/.cargo/bin/cargo; S=--test-threads=1; T="$C test --locked -j 2"
D="$T -p squeal-daemon --features daemon-allocator"
node ../node_modules/oxlint/bin/oxlint --version    # Version: 1.90.0
node ../node_modules/eslint/bin/eslint.js --version # v10.13.0
node -p 'require("../node_modules/.pnpm/typescript@6.0.3/node_modules/typescript").version' # 6.0.3
$C fmt --check                                     # no output
$C tree -p squeal-cli > /tmp/tree; wc -l /tmp/tree # 519 /tmp/tree
$C clippy --locked -j 2 --features squeal-daemon/daemon-allocator --all-targets -- -D warnings
$C build --locked -j 2 -p squeal-cli --bin squeal
$T -p squeal-lint -- $S                                  # 2 unit + 78 integration passed, 0 ignored
$D --test store_and_engine -- --ignored analysis:: $S     # 4 passed, 175 filtered out
$D --test hook_process -- --ignored native::analysis:: $S # 5 passed, 85 filtered out
```

`grep -E 'squeal-(daemon|engine|code-pass|lint)|openssl|native-tls|aws-lc-rs|tokio|reqwest|hyper' /tmp/tree` found nothing. All ten `lint::pass::configs::flat::` cases passed per Node, including both fresh refresh levels, unprepared lookup, scope growth and rejection before Node starts.

## R4-B1 closed: provenance and recovery

Under `rust/crates/squeal-lint/src`, `pass/session.rs:93-105` calls `prepare_configs` with all revision files before opening or settling a warm provider. `provider/eslint/configs.rs:39-59` includes the root, and a folder without a pin forces a thread refresh. `provider/eslint/mod.rs:76-95,184-226` pins six optional hashes per folder before open, instance refresh or thread restart. A retained instance compares the original observations instead of adopting new disk state. The post-load check covers `typedTsconfigs()` and `configOf` in `src/core/lint/provider/session.ts:185-201,401-415`. Unpinned paths fail closed.

`inputs` and `lint` check both sides of their calls. `pass/rekey.rs:183-195` checks after reading hits; `pass/parts.rs:95-132` repeats after admission and late reads, then after lint before publication. Filesystem work remains outside SQL. `pass/proof.rs` closes the provider and clears the cursor on unavailable input. The pins are not key inputs. No key encoder, provider version, schema, wire or Oxlint change.

Independent scratch driver, not a checkout edit: `$C build --locked -j 2 -p squeal-lint` at R4 and R5, `~/.cargo/bin/rustc --edition 2024` linking each build's `squeal_lint`, `squeal_keys` and `tempfile` rlibs. `/tmp/probe-r4 "${v%%.*}"` and `/tmp/probe-r5 "${v%%.*}"` repeated the [R4 reproduction](wave-10c-1-r4.md#independent-reproduction) on both Nodes, forwarding `prepare_configs` at R5. Same four SHA-1 files, `allowJs`, TS 6.0.3, real bundle, fresh shared scratch store per schedule. External copy after the first real `refresh(None)` returned closure `["eslint.config.mjs"]`; the early case used an unwrapped provider and `ignores` callback. Direct `node node_modules/eslint/bin/eslint.js --format json -- sub/deep/a.js` went from exit 0 to exit 1 with `no-debugger` in every case.

Identical on both Nodes. Tuples: `(hits,linted,outcome,SELECT count(*) FROM results)`. Every seed A was `(0,1,Pass,1)`.

| B schedule | R4 revision 0 | R5 revision 0 | R5 revision 1, same pass |
| --- | --- | --- | --- |
| Typed, seeded | (1,0,Pass,1) | (0,0,Unknown,1) | (0,1,Fail,2) |
| Typed, cold | (0,1,Pass,1) | (0,0,Unknown,0) | (0,1,Fail,1) |
| Typed, seeded, early callback | (1,0,Pass,1) | (0,0,Unknown,1) | (0,1,Fail,2) |
| No TS import, seeded | (0,1,Fail,2) | (0,0,Unknown,1) | (0,1,Fail,2) |

Every R5 rejection named `lint input unavailable: sub/eslint.config.mjs (cannot prove its in-worktree bytes)`. Listing the new regular file as changed at revision 1 gave `failed=None`. The untyped control also conservatively rejects the changed chain rather than using a newly observed config mid-pass. No stale judgment or new D15 exception.

## R5-B1. Proven: repeated full-tree verification in ESLint (032-316)

`provider/eslint/configs.rs:61-73` checks requested folders, then reads **every** pinned folder regardless of `paths`. Each read tries six names, walking from the root for each (`pass/source.rs`). Even after a single verified `inputs` batch, both `pass/parts.rs:97-100,118-121` and `provider/eslint/mod.rs:235-239` do this on both sides of each 16-file call. With D directories and P miss parts, that loop alone makes 24 × D × P optional file probes. R4 rechecked the part's ancestor chains. R5 now has quadratic filesystem work for projects with a bounded number of files per folder. A warm one-file edit also pays for unrelated directories repeatedly.

### Reproduction and observed cost

Same boat.dev sandbox, same debug profile, real ESLint, unwrapped `EslintProvider`, `LintPass::run`, fresh scratch store. No TS import or typed rules. Use the plain R4 config, include `**/*.js`, list the config and N ordinary `src/components/widget{i}/index.js` files containing `const x={i};`. Run revision 0, replace just the first file with `const y=4;`, then run revision 1. Time only `run`, not fixture creation or hashing. Both builds linted N then 1 with zero hits and `failed=None`.

`/tmp/probe-r4 "${v%%.*}" "$n"` and `/tmp/probe-r5 "${v%%.*}" "$n"`, milliseconds **first / edit**. R5 ran first on Node 26 and second on 22.

| N | 26 R4 | 26 R5 | 22 R4 | 22 R5 |
| ---: | ---: | ---: | ---: | ---: |
| 256 | 389 / 10 | 793 / 65 | 453 / 9 | 912 / 70 |
| 512 | 619 / 9 | 2411 / 127 | 698 / 7 | 2597 / 136 |
| 1024 | 1275 / 11 | 8068 / 278 | 1341 / 11 | 8248 / 250 |

Independent of timing, `strace -c -e openat /tmp/probe-$i 26 $n` on the Rust process only, first plus edit: 64 folders, R4 11001 calls vs R5 51153; 128 folders, R4 21441 vs R5 150825. No tracing in the timing runs.

Checked against this repository's layout too. `pnpm exec tsrs --fast -p tsconfig.build.json`; `{ find dist -name '*.js' | sort; git ls-files test | grep -E '\.ts$' | grep -v '^test/fixtures/'; } > /tmp/layout`. Copy into scratch, mapping `dist/` to `src/`, plus the same root config. 5275 files in 236 folders, policy `src/**/*.js`. `/tmp/layout-r4 "${v%%.*}" 1` and `/tmp/layout-r5 "${v%%.*}" 1`: 1641 files linted, then five distinct one-file edits to the first JS path, one lint each. First pass and median edit in ms: Node 26 **4008 / 11 to 7035 / 73**; Node 22 **4324 / 11 to 7197 / 67**. These are pass wall times, not a release benchmark or Node worker CPU figures.

### Repair and next inputs

Keep the full pre-load pins, growth restart and proof across any load that can populate the cache. Separate those checks from ordinary calls. Verify the exact pinned ancestor chains for the paths requested, including exclusions, late hits and publication, plus any actual cross-folder dependencies. Do not repin on first use or skip failed observations. Test a read-count bound with unrelated sibling folders and multiple parts, and retain all four schedules above on both Nodes. Keep the 16-file bound, key bytes and SQL boundaries. The target is to remove the directory-count multiplier per part, not to relax the safety checks.

Do not land. Apply `docs/process.md` step 6 before another repair. No `bench/` run here. Slice 10c-2 owns the paired boat.dev comparison of TS 0.1.812 (`ace84ed8f3`) and the repaired candidate on `ref`, `wt-3`, `wt-6` and `size-l`.
