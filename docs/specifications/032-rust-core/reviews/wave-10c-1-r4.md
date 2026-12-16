# Wave 10c-1 R4: 032-315 through 032-318

**FAIL 4a04fd82bfd81efbefcf82f4e311feeb9fe293ed**. One proven blocker (R4-B1), zero should-fix, zero nits. Narrow [R3](wave-10c-1-r3.md) re-review. R3-B1 is closed for oxlint, not for ESLint. When the flat config loads TypeScript, ESLint can cache a missing nested config before Rust records that folder. Both a shared hit and a fresh run missed `no-debugger` on both Nodes.

## Verification

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD` returned the pinned SHA above locally and on Linux x64 boat.dev. `git status --short` empty before and after builds. `git diff --shortstat 58ea964c5f..HEAD`: `17 files changed, 575 insertions(+), 124 deletions(-)`. `git diff --check` and `git diff --check 58ea964c5f..HEAD` silent on both Nodes.
- `git diff --name-only 58ea964c5f..HEAD -- src plugins ':(glob)**/Cargo.toml' ':(glob)**/Cargo.lock'` and `git diff --name-only --diff-filter=A 58ea964c5f..HEAD | grep -E '/tests/[^/]+\.rs$'`: no matches. `rg unsafe_code rust/Cargo.toml`: `unsafe_code = "deny"`.
- `pnpm install --frozen-lockfile` on both checkouts. Locally, for `v` in `26.13.0 22.19.0`, `export PATH=$HOME/.nvm/versions/node/v$v/bin:$PATH; node -v; pnpm -v`: `v26.13.0`, `v22.19.0`, pnpm `12.15.0` both. Per Node, exit 0: `pnpm run lint` checked 5500 files, 3 warnings, 2 infos; `pnpm run check:board` 161 files, 331 open and Triage rows, ok; `pnpm run check:private` 8882 added lines in 142 files, ok (empty local denylist skipped); `pnpm run typecheck`; `pnpm run build`.
- `squeal checks`; `squeal status --wait 60000 $(git diff --name-only 58ea964c5f..HEAD)` exit 3, no matching closures. `squeal status --wait 60000` returned on quiet at revision 20: 0 known failures, 0 running, 0 queued, 1 unknown of 2893 (`test/checkout/left-under.test.ts`, lookup-only). No full local Vitest run.
- `gh run list -c $(git rev-parse HEAD)` and `gh run view 49858524822 --json jobs`: Rust 49858524822 passed on Ubuntu x64, Ubuntu ARM and macOS 26. Private material 49858524815 passed. Rust parity 49858524729 in progress at inspection. No TypeScript full-suite result listed.

From `rust/` on boat.dev, Cargo 1.100.1, same Node order on PATH. `SQUEAL_NODE=$(command -v node)`, `SQUEAL_PEER_NODE` the opposite executable, `SQUEAL_REAL_HOSTS=1`, `SQUEAL_BIN=$PWD/target/debug/squeal`. All commands exited 0 per Node:

```sh
C=~/.cargo/bin/cargo; S=--test-threads=1; T="$C test --locked -j 2"
D="$T -p squeal-daemon --features daemon-allocator"
node ../node_modules/oxlint/bin/oxlint --version    # Version: 1.90.0
node ../node_modules/eslint/bin/eslint.js --version # v10.13.0
$C fmt --check                                     # no output
$C tree -p squeal-cli > /tmp/tree; wc -l /tmp/tree # 519 /tmp/tree
$C clippy --locked -j 2 --features squeal-daemon/daemon-allocator --all-targets -- -D warnings
$C build --locked -j 2 -p squeal-cli --bin squeal
$T -p squeal-lint -- $S                         # 2 unit + 70 integration passed, 0 ignored
$D --test store_and_engine -- --ignored analysis:: $S     # 4 passed, 175 filtered out
$D --test hook_process -- --ignored native::analysis:: $S # 5 passed, 85 filtered out
```

`grep -E 'squeal-(daemon|engine|code-pass|lint)|openssl|native-tls|aws-lc-rs|tokio|reqwest|hyper' /tmp/tree` found nothing. The first external driver failed to link from `target/debug/deps`. Linking the candidate rlibs from `target/debug/build/*/*/out` worked. No checkout changes.

## R4-B1. Proven: ESLint can look up the folder before the snapshot (032-316)

The [repair brief](../tasks/wave-10c-1.md) requires proof of absent ancestors across lookup and publication. Under `rust/crates/squeal-lint/src`, `pass/session.rs:94-103` opens the provider and refreshes it before keying. `provider/eslint/mod.rs:123-135,171-204` prepares and verifies only the root (`&[]`) around that work. But the worker already calls `refreshed()` and, if TypeScript loaded, `typedTsconfigs()` calls `configOf` for files named by tsconfigs (`src/core/lint/provider/session.ts:185-201,401-415`). ESLint can cache the lookup for `sub/deep/a.js` then. At `inputs`, `provider/eslint/configs.rs:31-44` records the **new** file as its first observation. All later checks agree with the new disk bytes while the worker still uses the **old** root config. Neither `pass/rekey.rs:183-195` nor `pass/parts.rs:97-134` rejects it.

### Independent reproduction

Use distinct roots A and B sharing a fresh `LintStore::open_scratch`. Each gets a new `LintPass` and the real `EslintProvider` with the committed `plugins/claude-code/dist/cli/lint-worker.mjs`. Give each root `package.json` (`{}`) and `node_modules` links to installed `eslint` and the lockfile's `.pnpm/typescript@6.0.3/node_modules/typescript`. Use this TypeScript version, not the top-level 7.0.2. Include only `sub/deep/a.js` in lint policy. List these four files at revision 0 with SHA-1 blobs, same install fingerprint and Node major:

```text
sub/deep/a.js      debugger;
eslint.config.mjs  import 'typescript'; export default [{rules:{'no-debugger':'off'}}];
tsconfig.json      {"compilerOptions":{"allowJs":true},"files":["sub/deep/a.js"]}
rules.mjs          export default [{rules:{'no-debugger':'error'}}];
```

1. Seed A normally, or skip A for a cold store. In B, time an ordinary regular-file creation by forwarding all `LintProvider` methods to the real provider, including `verify_configs`. In `refresh`, after the first `let s = real.refresh(level)?;` (`level=None`) and before returning `Ok(s)`, do `fs::copy(root.join("rules.mjs"), root.join("sub/eslint.config.mjs"))` once. The returned closure was `["eslint.config.mjs"]`. No plugin, JS instrumentation or altered answer is needed.
2. Compare `node node_modules/eslint/bin/eslint.js --format json -- sub/deep/a.js` before and after. Leave the copy in place. Reuse B's pass with the new path listed and changed at revision 1. For a control remove only `import 'typescript';` from both roots and repeat with a fresh seed.
3. External `rustc --edition 2024` drivers linked `squeal_lint`, `squeal_keys` and `tempfile`. For each Node, `/tmp/timed "${v%%.*}"`, `COLD=1 /tmp/timed "${v%%.*}"` and `PLAIN=1 /tmp/timed "${v%%.*}"` gave the same results. Tuples are `(hits, linted, outcome, SELECT count(*) FROM results)`. All reports had `failed=None`. Direct exit 1 reported `no-debugger`.

| B schedule | Direct B | B revision 0 | B revision 1 |
| --- | --- | --- | --- |
| TypeScript, A seeded `(0,1,Pass,1)` | 0 -> 1 | **(1,0,Pass,1)** | (0,1,Fail,2) |
| TypeScript, cold | 0 -> 1 | **(0,1,Pass,1)** | (0,1,Fail,2) |
| No import, A seeded | 0 -> 1 | (0,1,Fail,2) | (1,0,Fail,2) |

`/tmp/early "${v%%.*}"` also reproduced the seeded stale hit on both Nodes with an unwrapped provider: use the same tsconfig and import, but time the copy in the flat config's `ignores` callback for `a.js`, as in `tests/lint/pass/configs/flat.rs`. A later revision repairs B, but the edit already persisted before lookup and lint. This is a D15 missed failure, not a Node quirk.

**Repair target:** Pin the nested candidates before the worker can populate its directory cache, including initial open and instance refresh. Carry those observations through `inputs`, hit acceptance and publication. If the chain changed or cannot be proved, invalidate the instance and re-key from fresh inputs. Add the seeded and cold TypeScript cases above: no stale hit or published Pass, then regular-file recovery. Keep the existing key bytes and do filesystem work outside SQL.

## What fits and next inputs

- Oxlint `ConfigSet` pins inventory hashes, `extends` and all missing candidate names through the root. `inputs` still serializes only the nearest-config chain. `run.rs:158-174` checks before and after the child. ESLint records six optional hashes per prepared folder. Both use `pass/source.rs` descriptor-relative non-following reads. `prove_configs` runs after store reads and again after lint, before commit, including late hits after admission. `unavailable` closes the provider and clears the cursor. The defect above is when the first observation is taken, not the later comparisons.
- `/tmp/probe "${v%%.*}"` passed all 16 ordinary cases: two Nodes, two providers, two timings, link or copy. Used R3's two-root oxlint `--format` and `--debug` wrappers, and ESLint `sub/deep/a.js` with `DebuggerStatement` and `ignores` callbacks creating `sub/eslint.config.mjs`. No TypeScript import in these cases. `node node_modules/oxlint/bin/oxlint --format json --threads 1 -- sub/a.js` and direct ESLint confirmed the rule changes. Publication: direct A 1 -> 0, B 1 -> 1; A `(0,0,Unknown,0)`, B `(0,1,Fail,1)`. Lookup: direct A 0 -> 0, B 0 -> 1; A `(0,1,Pass,1)`, B `(0,0,Unknown,1)`. The rejection named the nested path. With regular files at revision 1 the edited root returned `(0,1,Pass,2)` for publication or `(0,1,Fail,2)` for lookup.
- Do not land. Apply the repair budget in `docs/process.md` step 6 before another repair. No benchmark run here. Slice 10c-2 owns the paired boat.dev comparison of TS 0.1.812 (`ace84ed8f3`) with the repaired candidate on `ref`, `wt-3`, `wt-6` and `size-l`.
