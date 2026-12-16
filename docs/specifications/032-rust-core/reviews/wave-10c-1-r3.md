# Wave 10c-1 R3: 032-315 through 032-318

**FAIL 58ea964c5fc2536cb12b652e737033b476bbb5d7**. One proven blocker (R3-B1), zero should-fix, zero nits. Narrow [R2](wave-10c-1-r2.md) re-review. R2-B1 remains open: a nested oxlint config appearing during provider work can both poison the shared cache and let a worktree consume a stale Pass. Both schedules missed `eslint(no-debugger)` on both Nodes.

## Verification

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD` returned the pinned SHA above locally and in a Linux x64 boat.dev checkout. `git status --short` empty before and after builds. `git diff --shortstat 1e39646370..HEAD`: 21 files changed, 846 insertions(+), 164 deletions(-). `git diff --check` and `git diff --check 1e39646370..HEAD` clean.
- `git diff --name-only 1e39646370..HEAD -- src plugins ':(glob)**/Cargo.toml' ':(glob)**/Cargo.lock'` and `git diff --name-only --diff-filter=A 1e39646370..HEAD | grep -E '/tests/[^/]+\.rs$'`: no matches. `rg unsafe_code rust/Cargo.toml`: `unsafe_code = "deny"`.
- `pnpm install --frozen-lockfile` (pnpm 12.15.0). `PATH=$HOME/.nvm/versions/node/v$v/bin:$PATH`, `node -v`: `v26.13.0`, then `v22.19.0`. Per Node, all exit 0: `pnpm run lint` checked 5500 files, 3 warnings, 2 infos; `pnpm run check:board` 161 files, 331 open and Triage rows, ok; `pnpm run check:private` 8409 added lines in 138 files, ok (empty local denylist skipped); `pnpm run typecheck`; `pnpm run build`.
- `squeal checks`; `squeal status --wait 60000 $(git diff --name-only 1e39646370..HEAD)` exit 3, no matching test closures. `squeal status --wait 60000` returned on quiet at revision 16: 0 known failures, 0 running, 0 queued, 1 unknown of 2893 (`test/checkout/left-under.test.ts`, lookup-only). No full local Vitest run.
- `gh run list -c $(git rev-parse HEAD)`: Rust 49850244297 and Private material 49850244117 passed. Rust parity 49850244205 in progress at inspection. No TypeScript full-suite result listed.

From `rust/` on boat.dev, Cargo 1.100.1, same Node order on PATH, `SQUEAL_NODE=$(command -v node)`, `SQUEAL_PEER_NODE` the opposite executable, `SQUEAL_BIN=$PWD/target/debug/squeal`, `SQUEAL_REAL_HOSTS=1`. Per Node, all exit 0:

```sh
C=~/.cargo/bin/cargo; S=--test-threads=1; T="$C test --locked -j 2"
D="$T -p squeal-daemon --features daemon-allocator"
node ../node_modules/oxlint/bin/oxlint --version    # Version: 1.90.0
$C fmt --check                                     # no output
$C tree -p squeal-cli > /tmp/tree; wc -l /tmp/tree # 519 /tmp/tree
$C clippy --locked -j 2 --features squeal-daemon/daemon-allocator --all-targets -- -D warnings
$C build --locked -j 2 -p squeal-cli --bin squeal
$T -p squeal-lint -- $S                            # 2 unit + 63 integration passed, 0 ignored
$D --test store_and_engine -- --ignored analysis:: $S        # 4 passed, 175 filtered out
$D --test hook_process -- --ignored native::analysis:: $S    # 5 passed, 85 filtered out
```

`grep -E 'squeal-(daemon|engine|code-pass|lint)|openssl|native-tls|aws-lc-rs|tokio|reqwest|hyper' /tmp/tree` found nothing. The first scratch driver build looked in `target/debug/deps`; relinking from `target/debug/build/*/*/out` resolved that harness error without a checkout change.

## R3-B1. Proven: a missing nested config is keyed but not rechecked (032-316)

Spec 017 D11 keys on “each folder's config, or none, between the file and the root”. Under `rust/crates/squeal-lint/src`, `provider/oxlint/configs.rs:36-67` captures `sub` with no config in the chain. `provider/oxlint/provider.rs:40-80,82-87` samples that chain before `--debug files` and checks names before lint. But `run.rs:158-178` rechecks only `ConfigSet::verify` and observed reads. `configs.rs:282-293` verifies known hashes and absent **root** names, not absent names in `sub`. A new nested JSON config is not a JS held read. `pass/proof.rs:27-67` cannot see the missing observation either. So `pass/rekey.rs:187-191` accepts the old hit and `pass/parts.rs:115-120,249-252` can store a new verdict under the wrong key.

**Independent reproduction.** Two external `rustc --edition 2024` drivers linked the candidate `squeal_lint`, `squeal_keys` and `tempfile` rlibs. Ran `/tmp/probe "${v%%.*}"` and `/tmp/lookup "${v%%.*}"` for each Node. To repeat using `tests/lint/pass/configs.rs::two_roots`:

1. Use distinct A and B roots, a fresh shared `LintStore::open_scratch` per case and fresh `LintPass::new` per root. Link the same installed `node_modules`. Include only `sub/a.js` (`debugger;`). In both roots list that file, `.oxlintrc.json` and `rules.json` with their SHA-1 blobs, revision 0, same installed fingerprint and Node major. Start with no config in `sub`. Each rules file is `{"rules":{"no-debugger":"error"}}` or the same with `off`.
2. **Publication:** root config `error`, `rules.json` `off`. Only in A, set `OxlintOptions.node` to the wrapper below with `FLAG=--format`. This inserts an edit after the preflight but before real oxlint reads the config. Leave the new config in place. Run A then unchanged B.
3. **Lookup:** reverse the settings (root `off`, `rules.json` `error`). Seed A normally. Only B gets the wrapper with `FLAG=--debug`. This changes the input while gathering file eligibility, before the shared lookup. In both schedules repeat with `cp rules.json sub/.oxlintrc.json` instead of `ln`.

```sh
#!/bin/sh
if [ "$2" = "$FLAG" ]; then ln -s ../rules.json sub/.oxlintrc.json; fi
exec node "$@"
```

`node node_modules/oxlint/bin/oxlint --format json --threads 1 -- sub/a.js` gave the direct exits below. Exit 1 reported `eslint(no-debugger)`, exit 0 had no such diagnostic. The wrapper only times the edit, not the result. The regular-file copy reproduced the same error without any symlink.

| Schedule | Direct A | Direct B | A (hits, linted, state, result rows) | B (hits, linted, state, result rows) |
| --- | --- | --- | --- | --- |
| Publication, link or copy | 1 then 0 | 1 | 0, 1, Pass, 1 | **1, 0, Pass, 1** |
| Lookup, link or copy | 0 | 0 then 1 | 0, 1, Pass, 1 | **1, 0, Pass, 1** |

Both B reports had `reason=None`. In the first schedule B never changed, so a later watcher event in A cannot make B's hit valid. This is a D15 missed failure, not a Node quirk.

**Repair:** Have one owner retain the positive and negative folder observations for the paths being keyed. Recheck the same chain without following links across eligibility calls, hit acceptance and lint completion, before caching or publishing. A changed or unverifiable chain must discard the answer, invalidate the snapshot and re-key from fresh inputs. Add both timings above: no shared row from contaminated A, no hit in changed B, then regular-file recovery. Keep the existing key format and keep filesystem checks outside SQL.

## What fits and next inputs

- The original R2 repros now fail closed. For `a.js` with `debugger;`, A `off` and B `error`, direct oxlint exited 0 then 1. `../rules.json` extends and `.oxlintrc.json -> rules.json` each gave both roots `hits=0 linted=0 Some(Unknown) rows=0`, with the unavailable path and no lint invocation. Replacing B's config with a regular root config at revision 1 gave `0, 1, Fail` in each. Regular in-root `extends` gave `0, 1, Pass` then `0, 1, Fail`.
- Swapping the existing root config or its regular `rules.json` to a link after the real child returned, before the wrapper exited, gave A `Unknown` with zero result rows. With no config in either root, A linted and B hit the same result. The linked ESLint flat config never wrote its load marker in either root, both `Unknown` with zero rows. Same observations on both Nodes.
- `pass/source.rs` preserves descriptor-relative non-following opens, regular-file checks, nonblocking leaf reads and optional `NotFound` handling. The checked-in missing, dangling, directory, held-read, queue substitution and unobserved-read guards passed. No reopening of R2's source, B2, B3 or B4 findings.
- Repair R3-B1 before landing. No benchmark run here. Slice 10c-2 (032-319 through 032-321) still owns warm inheritance and the boat.dev comparison of TS 0.1.812 (`ace84ed8f3`) against the repaired Rust candidate on `ref`, `wt-3`, `wt-6` and `size-l`.
