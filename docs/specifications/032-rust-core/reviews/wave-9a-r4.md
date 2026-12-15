# Spec 032 Wave 9a R4: PASS

**0 blockers, 0 should-fix, 0 new nits. One out-of-scope parity note.** [R3-B4](wave-9a-r3.md) closes on `ba2b358e8dcf5b17391945292c5f33edbcfbf756`. The recovery cases agree with TypeScript. This is not a clean CI result or permission to land.

## Verification

Clean `cez/4fd45dc5` before writing. `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD origin/cand/032w9a-r4 origin/main`:

```text
ba2b358e8dcf5b17391945292c5f33edbcfbf756
ba2b358e8dcf5b17391945292c5f33edbcfbf756
0a906260b23fda40e7785e71efbb749896f845b4
```

`git diff --shortstat dd4c5e720f HEAD`: 8 files changed, 739 insertions(+), 330 deletions(-). Full wave from `origin/main`: 90 files, +13551/-7. `git diff --check` over both ranges: no output. Linux, `~/.cargo/bin/cargo` from `rust/`, Clippy and tests under `squeal hold` to retain local probe inputs.

| Command | Result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Done, pnpm 12.15.0 |
| `pnpm run lint` | 5484 files, 3 warnings and 2 infos in unchanged tests, exit 0 |
| `pnpm run typecheck` | Exit 0, no diagnostics |
| `pnpm run check:board` | 161 files, 332 open and Triage rows, ok |
| `pnpm run check:private` | 13551 added lines in 90 files, ok. Local denylist empty, skipped |
| `cargo fmt --check` | Exit 0, no diff |
| `cargo clippy --locked -j 2 -p squeal-graph -p squeal-impact -p squeal-cli --all-targets -- -D warnings` | Finished in 26.72 s, no Clippy or manifest warnings |
| `cargo test --locked -j 2 -p squeal-graph -p squeal-impact -p squeal-cli -- --test-threads=2` | CLI 8 + 21, graph 68, impact 1 + 18: 116 passed, 0 failed, 0 ignored |

`squeal checks` lists no Rust suite. After remote discovery, `squeal status --wait 60000 $(git diff --name-only dd4c5e720f HEAD)` exited 3: no test closure holds any repair path. The full-wave wait timed out once, then selected only `test/policy/board-layout.test.ts`. Its named wait returned current at revision 0, no known failures. Worktree: 1 of 2892 unknown (`test/checkout/left-under.test.ts`), none running or queued. The review file itself selected no test. No local full suite or `pnpm run build` per brief. No step 6c benchmark trigger in the repair.

### Exact candidate CI

`gh run list --commit ba2b358e8dcf5b17391945292c5f33edbcfbf756`, `gh run view <id> --json headSha,name,status,conclusion,attempt,jobs` and `gh api repos/{owner}/{repo}/actions/jobs/<id>/logs --allow-escape-sequences` for jobs `152132938113` and `152132938514`. All three head SHAs matched.

- Rust `49424425308`, attempt 2: in progress on ARM and macOS, Ubuntu x64 green. Attempt 1 failed in two unchanged daemon targets. Attribution to this wave **unverified**.
  - Ubuntu ARM failed `squeal-daemon --test hook_protocol` with `daemon-allocator`: 44 passed, 18 failed, 2 ignored. First panic in `registered_waiter_refuses_a_launch_without_a_socket` at `rust/crates/squeal-daemon/tests/dev_hook/mod.rs:151`, SQLite `FileLockingProtocolFailed` (15). The other 17 reported `PoisonError`. Same site as R3.
  - macOS 26 failed `squeal-daemon --lib` with `daemon-allocator`: 264 passed, 2 failed, 126 ignored. `slow_enters_during_fast_record_grace_before_end` got `Unavailable` at `tests/launch/steps.rs:71`. `slow_record_cannot_invalidate_fast_during_git` missed the eligible Prelude assertion at `tests/launch/entry.rs:120`.
- Rust parity `49424425481`, attempt 1: in progress, clone daemon on both Node pairings. Final result unverified.
- Private material `49424425339`, attempt 1: success.

## Blockers, should-fix and nits

None in the repair. No change to R3's disposition of B1, B2, B3, B5, B6, B7 or B8.

## What fits

`3c0f6a18f1` runs `calls::scan` once after ESM, including after a lexer error. Literal `require` remains conservative even in comments. Computed calls use their own code ranges. `ba2b358e8d` records slash context when a group opens, before its contents can affect the decision. Opaque TS declarations leave a statement boundary. The tests exercise both scans and check reverse hits, not just parsed tokens.

Independent scratch probes: `node --import tsx` on Node 22.19.0 and 26.13.0 loaded `Graph`, `readLoaderChain`, `createResolver` and `parseModule` from this checkout. `rustc --edition 2024` linked the tested `squeal_graph` rlib. Root = cwd, package type module, `--import tsx`, empty `x.ts`, only `t.ts` listed. For facade cases `t.ts` imports `./facade.js`. Compare a fresh graph with one whose index was read before replacing `import(seed);` in the target and calling `invalidate` with `change`. Checked sorted paths, completeness, ordered reasons with positions, direct and transitive `affected(["x.ts"])`, plus parser specifiers, kinds and `unnamed`.

Both Nodes agreed. Cold and incremental agreed within each implementation. Rust matched **486 of 498 cases**, including all 37 named recovery combinations. The 12 differences are confined to the separate clean-parse control below.

| R3-B4 input | Both implementations, cold and after invalidation |
| --- | --- |
| `import "./x.js"; export const view = <div />; foo()` then a newline and `{} /["]/.test(s);`, also `/[}]/` and `/import(fake)/` | `facade.js, package.json, t.ts, x.ts`, complete, no reasons, only transitive `t.ts` |
| `import "./x.js"; const a=;` then `interface C {}`, `export interface C {}` or `foo()` plus newline and `{}`, each with those three regexes | `package.json, t.ts, x.ts`, complete, no reasons, only direct `t.ts` |
| Facade imports `./x.js`, JSX with `id={id}`, `{...props}` or both | Same complete facade paths and transitive hit |
| `export const view = <div id={id} />; import(expr); const c = <br />;` | `facade.js, package.json, t.ts`, incomplete only for computed `import()` at `facade.js:1:38`, no hit |
| `const a=; const b = { if: 1 } / import(expr) / 2;` | `t.ts` only, incomplete only for computed `import()` at `t.ts:1:33`, no hit. `require(expr)` and `require.resolve(expr)` instead: complete, no reasons |
| Same initializer error and division with the six function or class expressions in `tests/js/parse.rs` | `t.ts` only, complete, no reasons or hits for all three calls |

Largest changed Rust file: `tests/js/incremental.rs`, 298 lines. No added Rust `unsafe`, TS edits, new test binaries, manifest edits in the repair or store access from the changed scanner. Fixtures write temporary sources only. Integration entry points remain `tests/graph.rs`, `tests/impact.rs` and `tests/cli.rs`.

## Note outside R3-B4: clean Oxc expressions (proven, 032-281)

`rust/crates/squeal-graph/src/js/parse.rs:69-75,101-112`. Remove `const a=;` from the expression controls. Oxc succeeds and bypasses recovery. A scratch build of `parse_module` from `git show dd4c5e720f:...` produced the same Rust records for all 12 differences. This is not a regression in the bounded delta.

- `const b = function f() {} / import(expr) / 2;`: TypeScript reports complete. Rust reports a computed import at `t.ts:1:29`. Both have only `t.ts` and no hit.
- Replace `expr` with `"./x.js"`: TypeScript reports `t.ts does not parse as a module: Parse error t.ts:1:50`, only `t.ts`, no hit. Rust reports complete, `package.json, t.ts, x.ts` and direct `t.ts`.

The other five bodies show the same split. `src/runners/node-test/adapter-project.ts:164-176` forwards affected sets and supplies the walk only when complete. This is not a D15 wording exception. Track separately: one JS owner should pin clean and recovery pairs for computed and literal imports, align clean ESM slash decisions with the oracle and retain the object-division and independent CommonJS controls.

## Inputs for the next wave

Verify green exact-SHA runs before landing. Keep the clean-parse note open; no parity waiver. Follow process step 6 before any fourth repair on the same mechanism. Build the graph before `invalidate`, then read closure and affected sets. Preserve impact's order: resolve options, read Main, release before optional Code, prepare and rank before paging. Keep the 5 s retry budget and 1 s busy timeout.
