# Spec 032 Wave 9a R3: FAIL

**1 proven blocker, 0 should-fix, 0 new nits.** Do not land `82a7a954f36c40cd4661181731f50fadc47ee33f`. All named [R2](wave-9a-r2.md) examples now match. The new B4 rule regresses a real regex after a statement block: the graph loses a dependency and the test affected by it. B6 and B8 close.

## Verification

Clean `cez/6b108d3f` before writing. `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD origin/cand/032w9a-r3 origin/main`:

```text
82a7a954f36c40cd4661181731f50fadc47ee33f
82a7a954f36c40cd4661181731f50fadc47ee33f
0a906260b23fda40e7785e71efbb749896f845b4
```

`git diff --shortstat 117b9f1fca HEAD`: 12 files changed, 418 insertions(+), 123 deletions(-). Full wave from `origin/main`: 86 files, +13057/-7. `git diff --check` over both ranges: no output. Cargo from `rust/` via `~/.cargo/bin/cargo`, Linux. Local tests under `squeal hold` to retain the ignored build outputs for probes.

| Command | Result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Done, pnpm 12.15.0 |
| `pnpm run lint` | 5484 files, 3 warnings and 2 infos in unchanged tests, exit 0 |
| `pnpm run typecheck` | Exit 0, no diagnostics |
| `pnpm run check:board` | 161 files, 332 open and Triage rows, ok |
| `pnpm run check:private` | 13057 added lines in 86 files, ok. Local denylist empty, skipped |
| `cargo fmt --check` | Exit 0, no diff |
| `cargo clippy --locked -j 2 -p squeal-graph -p squeal-impact -p squeal-cli --all-targets -- -D warnings` | Finished in 26.82s, no Clippy or manifest warnings |
| `cargo test --locked -j 2 -p squeal-graph -p squeal-impact -p squeal-cli -- --test-threads=2` | CLI 8 + 21, graph 67, impact 1 + 18: 115 passed, 0 failed, 0 ignored |
| `TMPDIR="$link" cargo test --locked -j 2 -p squeal-impact -p squeal-cli -- --test-threads=2` | Symlink to scratch: 48 passed, 0 failed, 0 ignored |

`squeal checks` lists no Rust tests. `squeal status --wait 60000 $(git diff --name-only 117b9f1fca HEAD)` timed out during discovery, then exited 3 twice: no test closure holds any repair path. Full wave selected only `test/policy/board-layout.test.ts`. Its named wait returned current at revision 0, no known failures. Worktree: 1 of 2892 unknown (`test/checkout/left-under.test.ts`). The review file selected no tests. No local full suite or `pnpm run build` per brief. No step 6c benchmark: graph libraries and read-only impact, no store, daemon, scheduler, hook or delivery change.

### Exact candidate CI

`gh run list --commit 82a7a954f36c40cd4661181731f50fadc47ee33f`, `gh run view <id> --json headSha,attempt,status,conclusion,jobs` and `gh api repos/{owner}/{repo}/actions/jobs/152118088086/logs`, attempt 1:

- Rust `49420142024`: in progress. Ubuntu x64 passed, macOS 26 running allocator tests. Ubuntu ARM failed `squeal-daemon --test hook_protocol`: 45 passed, 17 failed, 2 ignored. First panic in `waiter_excludes_a_competitor_through_grace_and_pins_the_real_open_through_vote`, `tests/dev_hook/mod.rs:151`, SQLite `FileLockingProtocolFailed` (15). The other 16 reported `PoisonError`. Attribution to this wave **unverified**. Resolve the red job separately.
- Rust parity `49420142014`: in progress, clone daemon on both Node pairings. Final result unverified.
- Private material `49420142069`: success.

### Independent comparisons

`node --import tsx` on Node 22.19.0 and 26.13.0 loaded the candidate's `Graph`, `readLoaderChain`, `createResolver`, `createPytestGraph` and `deriveRoots`. Both Nodes agreed on 112 observations. A scratch `rustc --edition 2024` driver linked the tested `squeal_graph` rlib. The first link command looked under `target/debug/deps` and failed. Linking from `target/debug/build/*/*/out` worked. For each edit, compare a content `invalidate` with cold construction on the same files: paths, complete flag, reasons including locations, direct and transitive hits. Python also compared plugin closures, derived paths and notes. Cold and incremental agreed within each implementation. Rust matched 54/54 Python and 32/58 JS observations. All 13 differing inputs concern B4.

## Blocker

### R3-B4 (proven, 032-281): the new brace rule reads a regex as code

`squeal-graph/src/js/parse/recover/lex.rs:72-83,110-162` under `rust/crates/`. Set root and cwd equal, `package.json` to `{"type":"module"}`, `--import tsx`, `x.ts` empty and only `t.ts` listed. Put `import "./facade.js"` in `t.ts`. In `facade.js`:

```js
import "./x.js"; export const view = <div />; foo()
{} /["]/.test(s);
```

The newline ends the call by automatic semicolon insertion. The standalone block closes before the regex. JSX in `.js` takes the recovery path. Both cold and after changing `facade.js`:

| Observation | TypeScript | Rust |
| --- | --- | --- |
| `closure("t.ts").paths` | `facade.js, package.json, t.ts, x.ts` | `facade.js, package.json, t.ts` |
| Complete, reasons | `true, []` | `false, ["facade.js does not parse as a module: Parse error facade.js:2:18"]` |
| `affected(["x.ts"])` | direct `[]`, transitive `["t.ts"]` | both `[]` |

`statement_body` sees `)` but not a control header. `declaration_body` finds no function or class. The scanner treats `/` as division, then `"` as an unterminated string. `recover.rs:10-24` discards the import. A scratch scan of `git show 117b9f1fca:rust/crates/squeal-graph/src/js/parse/recover/lex.rs` returned the whole regex as one token and no error. This regression changes selection, not just a diagnostic: `src/runners/node-test/adapter-project.ts:164-176` forwards affected sets and supplies the import walk only when complete.

Other cuts of the same rule, with identical cold and incremental results:

- Replace the regex with `/[}]/`: Rust loses the same edge at `2:7`. With `/import(fake)/` the edge remains but Rust invents a computed import at `2:5`. TypeScript has neither reason.
- In `t.ts` alone, `import "./x.js"; const a=; interface C {} /["]/.test(s);` loses the direct hit in Rust (`1:57`), as does `export interface C {}` (`1:64`). The two-line `foo()` case after `const a=;` also loses the direct hit.
- The new `tests/js/parse.rs:245-265` expects a reason for all seven divisions. Only the object case agrees with the oracle. For `const a=; const b = function f() {} / import(expr) / 2;` Rust reports `t.ts:1:39` while TypeScript reports complete. The other five function and class variants also differ. Replacing `import(expr)` with `require(expr)` in the object case gives Rust alone a reason at `1:33`. TypeScript uses a separate `codeAt` scan for computed CommonJS calls (`src/runners/js-graph/parse.ts`, `code-ranges.ts`), not the ESM lexer. These differences affect the supplied walk even when paths agree. They are not D15 prose exceptions.

**Repair:** one JS recovery owner. Match the pinned ESM lexer's slash decision at the opening brace context, including a block after `)` and TS declarations. Keep the independent CommonJS code ranges distinct. Use oracle-backed fixtures rather than assuming a syntactically sensible division always matches the lexer. Pin both regex character classes, fake calls, expression controls, and cold and invalidated reverse hits in `tests/graph.rs`'s existing modules. Do not revert to treating every `}` as a regex prefix.

## Should-fix and nits

None new. R2 N1 (repeated cwd canonicalization) is outside the repair delta. No reopening of R2's settled B1, B2, B3, B5 or B7.

## What fits

- **B4, named cuts:** `id={id}`, `{...props}` and both together kept `x.ts` and transitive `t.ts`, complete. Between self-closing tags the computed import returned `facade.js:1:38`. Object division returned `t.ts:1:33`. Nine regex controls after control flow, declarations and explicit blocks retained the import and no spurious reason.
- **B6 closed (`587b6eb920`):** R2's `uv_build` fixture, prepend, no environment, `test.py` imports `hidden`, `src/hidden.py` imports `foo`. Both `2023-02-29` and `2024-04-31` in `[tool.demo]` gave `src`, no notes, both dependencies in test and plugin closures and `affected(["foo.py"]).transitive = ["test.py"]`. `123blah` (also nested) and `1__0` removed the root and hit. The `Invalid TOML document:` notes ended in `illegal character in numeric literal` and `illegal underscore` respectively. All 27 atoms matched, including rejected dates and times, offsets, bases and exponents.
- **B8 closed (`490f355010`):** separate scratch `.git/squeal` and HOME per `fixture.py` mode, frozen `test/contracts/store/schema.sql`. Compared `rust/target/debug/squeal impact --json` with `node --disable-warning=ExperimentalWarning plugins/claude-code/dist/cli/squeal.mjs impact --json` on both Nodes. All three returned identical 9237-byte v3 stdout, empty stderr and exit 0. For `a\ud800.js`, with and without a count for `a\ufffd.js`, `(unknown, loadedOnly) = (1.125, 0)`. For U+FFFD with its own count: `(0, 1.125)`. `coverage.rs:183` now passes the JS key directly. `record.rs:35-58` caches by `JsString` and binds only an exact string. SHA-256 of both SQLite files stayed unchanged across each Rust call. No live store used.
- Largest changed Rust file: 289 lines. No added Rust `unsafe`, TS edits, manifest changes in the repair or extra integration binaries. Entry points remain `tests/graph.rs`, `tests/impact.rs` and `tests/cli.rs`.

## Inputs for the next wave

Keep graph consumers gated on the JS repair. Before a third repair on this mechanism, record the single-owner replacement decision and why it covers the gap (process step 6). Re-review the new SHA and check its CI. Preserve impact's order: resolve options, read Main, release it before optional Code, prepare and rank before paging. Keep the 5 s retry budget and 1 s busy timeout. No accepted parity gap.
