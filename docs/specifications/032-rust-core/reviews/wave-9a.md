# Spec 032 Wave 9a review: FAIL

**8 proven blockers, 0 should-fix, 0 nits.** Do not land. The graphs lose dependencies, `impact` trusts unfinished compressed data and changes v3 facts, and five new impact tests fail on macOS. These are selection, uncertainty, machine output and test failures, not prose differences under D15.

## Verification

Clean `cez/7c65e7cd`, `GIT_NO_REPLACE_OBJECTS=1`. `git rev-parse HEAD origin/cand/032w9a origin/main`:

```text
8a709de1d4edf7dd5681c64fecf916147b2aaf42
8a709de1d4edf7dd5681c64fecf916147b2aaf42
0a906260b23fda40e7785e71efbb749896f845b4
```

`git diff --stat origin/main HEAD`: 76 files changed, 11286 insertions(+), 7 deletions(-). Commands below ran before writing this review. Cargo ran from `rust/` with `~/.cargo/bin/cargo`.

| Command | Result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0, pnpm 12.15.0 |
| `pnpm run lint` | 5484 files, 3 warnings and 2 infos in unchanged tests, exit 0 |
| `pnpm run typecheck` | Exit 0, no diagnostics |
| `pnpm run check:board` | 161 files, 332 open/Triage, OK |
| `pnpm run check:private` | 11286 added lines, OK; local denylist unset, skipped |
| `cargo fmt --check` | Exit 0, no diff |
| `cargo clippy --locked -j 2 -p squeal-graph -p squeal-impact -p squeal-cli --all-targets -- -D warnings` | Finished in 28.50s, no Clippy or manifest warnings |
| `cargo test --locked -j 2 -p squeal-graph -p squeal-impact -p squeal-cli -- --test-threads=2` | CLI 8 + 16, graph 54, impact 1 + 12: 91 passed, 0 failed, 0 ignored |

`squeal checks` lists no Rust coverage. `squeal status --wait 60000 $(git diff --name-only 0a906260b2 HEAD)` timed out at startup, then returned at revision 0 with one selected test current, no known failures and one unknown overall out of 2892. No local full suite or `pnpm run build`, per brief. No benchmark claim: this range adds graph libraries and a read-only command, not a store, daemon, scheduler, hook or delivery change.

`gh run list --commit 8a709de1d4edf7dd5681c64fecf916147b2aaf42` and `gh run view 49408875338 --log-failed`, attempt 1:

- Rust `49408875338`: **failure**. Ubuntu x64 passed. macOS 26 failed `squeal-impact --test impact` (B2). Ubuntu ARM failed `squeal-daemon --test hook_protocol` (45 passed, 17 failed, 2 ignored). The first panic at `crates/squeal-daemon/tests/dev_hook/mod.rs:151` reports SQLite `FileLockingProtocolFailed`. Attribution to this wave is **unverified**. Resolve the red job separately, not by weakening the impact tests.
- Rust parity `49408875371`: **in progress**, result unverified.
- Private material `49408875443`: **success**.

### Independent comparisons

For each CLI case, create a scratch worktree with `.git/squeal`. From there run `python3 "$repo/rust/crates/squeal-cli/tests/impact/fixture.py" "$repo/test/contracts/store/schema.sql" full`. Compare exit, stdout and stderr of `node --disable-warning=ExperimentalWarning "$repo/plugins/claude-code/dist/cli/squeal.mjs"` and `"$repo/rust/target/debug/squeal"` with isolated HOME. Use fresh fixtures for each mutation below. No live user store was used.

For graph probes, `node --import tsx` loaded the candidate's TypeScript `Graph`, `readLoaderChain`, `createResolver`, `createPytestGraph`, `deriveRoots` and `moduleFacts`. A scratch `rustc --edition 2024` driver linked the tested `squeal_graph` rlib. Both used the same files, cwd at root, JS `--import tsx`, `package.json` with `type: module`, `t.ts` as JS test and `test.py` as Python test, prepend mode without an environment. Comparisons below give TypeScript first. Rust paths are relative to `rust/crates/`.

## Blockers

### B1 (proven, 032-283): incomplete streams become trusted evidence

`squeal-impact/src/walks.rs:58-65` and `src/record.rs:10-12,61-77` use `squeal_store::decode::inflate_raw`, which accepts sync-flushed data. TypeScript requires a finished stream for walks and whole records (`src/core/store/import-graph.ts:125`, `src/core/code/coverage/record.ts:212`, `parts.ts:121`).

For `test_file_imports.imports` at `path='a.ts'`, replace the blob with the following bytes, commit and run `impact --json`. Repeat independently with `code.sqlite`'s `coverage.record` at `result_key='a.ts'`.

```python
z = zlib.compressobj(wbits=-15)
replacement = z.compress(zlib.decompress(blob, -15)) + z.flush(zlib.Z_SYNC_FLUSH)
# The JSON is intact. Do not append the final 03 00 from z.flush().
```

- Walk: exit 1, `reason: "store-unreadable"`, `Error: unexpected end of file` versus exit 0, `v: 3`, `coverageSource: "current"`.
- Record: `byCoverage.noRecord: 1.125`, `called: 0` versus `noRecord: 0`, `called: 1.125`. Rust credits a call the reference cannot establish.

Require stream end for walks, records and manifests. Keep sync-flush decoding only where shared parts require it. Pin both output branches, including truncation inside JSON: report the inflate failure before attempting JSON parsing.

### B2 (proven, 032-283): a symlinked cwd rejects in-tree names and cuts

`squeal-impact/src/lib.rs:29-48` discovers a canonical root but passes the original cwd to `src/args.rs:129-139,184-186`. Stripping the real root from a lexical path fails. `tests/impact.rs:135-137` passes exactly that kind of cwd on macOS.

On Linux, point `link` at an existing scratch directory and run `TMPDIR="$link" ~/.cargo/bin/cargo test --locked -j 2 -p squeal-impact --test impact -- --test-threads=2`. Result: **7 passed, 5 failed**, matching macOS. Cuts on `a.ts`, `setup.ts` and `t` return `outside the worktree`. `tests/scenarios/mod.rs:26,188` read `Null` instead of `false` and `0` from the unavailable answer.

Resolve the existing cwd once, consistently with root discovery, before joining either kind of argument. Keep normalization lexical for potentially absent targets. Test a symlinked cwd and a genuinely outside path. Do not just change the fixture.

### B3 (proven, 032-281): an extensionless directory index never selects its importer

`squeal-graph/src/js/resolver.rs:38-49,140-159,220-227` takes the resolver's suffixed directory probes without the bare index. For `t.ts` containing `import "./a"` and a directory `a/` with no index, only TypeScript tracks absent `a/index`. Add `a/index` containing `module.exports=1;` and build cold. TypeScript returns `["a/index","package.json","t.ts"]`. Rust still returns suffix probes, omits the real file and reports no incompleteness.

Before and after creation, `affected(["a/index"])` gives `direct: ["t.ts"]` versus `direct: []`, both with empty transitive sets. Match the reference lookup order for bare and suffixed index files. Pin missing, added, competing and deleted targets against both cold construction and `invalidate`.

### B4 (proven, 032-281): full parsing loses an earlier static import

`squeal-graph/src/js/parse.rs:60-99` chooses syntax by suffix and reads static declarations only from the returned AST. With `x.ts` present, `t.ts` importing `./facade.js` and `facade.js` containing `import "./x.js"; export const view = <div />`, the reference includes `x.ts` with no incomplete reason. Rust omits it and reports `Parse error facade.js:1:38`.

This also happens mid-edit without JSX. For `t.ts` containing `import "./x.js"; const a=`, paths are `["package.json","t.ts","x.ts"]` versus `["t.ts"]`. Recover known lexical imports when full parsing fails, including JSX in `.js`. Compare both edges and reasons to the TS lexer. Keep genuine parse-error and computed-specifier diagnostics with their locations.

### B5 (proven, 032-282): valid Python source is treated as unreadable

`squeal-graph/src/python/modules.rs:63-68` requires valid UTF-8. `src/runners/pytest/graph/modules.ts:83` reads with replacement. Let `test.py` import `unicode_dep`, create empty `foo.py`, and write `b"# coding: latin-1\n# caf\xe9\nimport foo\n"` to `unicode_dep.py`.

Paths are `["foo.py","test.py","unicode_dep.py"]` versus `["test.py","unicode_dep.py"]` with `unicode_dep.py: cannot read: stream did not contain valid UTF-8`. The non-ASCII byte is in a comment. Decode bytes as the reference does before tree-sitter, keeping actual I/O failures distinct. Pin the transitive edge and its affected set after reparse.

### B6 (proven, 032-282): malformed TOML silently installs an editable root

`squeal-graph/src/python/project.rs:211-224` accepts any atom beginning with a digit or sign. That bypasses the note and early return in `src/python/derive.rs:82-94`. Use this `pyproject.toml`:

```toml
[project]
name="mine"
version="1.0"
[build-system]
build-backend="uv_build"
[tool.demo]
number = 123blah
```

`deriveRoots` returns no paths and a note ending `illegal character in numeric literal`. Rust returns `src` and no notes. For `test.py` importing `hidden`, `src/hidden.py` importing `foo`, and empty `foo.py`, Rust adds `src/hidden.py` and `foo.py` to the reference's absent probes and test. Validate complete TOML atoms even in unused sections. Pair this case with valid numeric and date values. Assert the warning, roots and resulting closure.

### B7 (proven, 032-283): barrel classification changes a ranked cut

`squeal-graph/src/barrel.rs:23-45` rejects exported type declarations alongside a value dependency and checks individual specifiers rather than declaration-level `typeOnly`. `src/core/reach/modules.ts:23-27` uses the lexer facade and record flags. Replace `src/index.ts` in the full fixture with each of these separately:

```ts
export * from "./x.js"; export type T = number;
import "./x.js"; export interface Y {}
export {type T} from "./x.js";
```

All three `impact --json` reports change `barrel: true` to `false` for the node with `savedEditSeconds: 1.125`. Match the lexer on mixed declarations and inline specifiers. Keep negative controls for `export type {T} from "./x.js"` and executable statements. Check the v3 field, not just the helper.

### B8 (proven, 032-283): an escaped JS string disappears from a stored closure

`squeal-impact/src/model.rs:15-18,38-49` uses `filter_map(Value::as_str)` before interning. Set `test_files.closure_paths` for `a.ts` to the JSON text `["a.ts","a\ud800.js","src/x.ts"]` with a literal backslash escape. `impact --json` changes `absent` from 1 to 0 and the 1.125-second test's `sources` from 4 to 3. `reach --json` also loses the path with `code.sqlite` absent.

Preserve JS string code units in path identity, sorting and JSON. Convert for filesystem probes only at the OS boundary. Assert both counts and distinct names for escaped surrogates versus the replacement character.

## Should-fix and nits

None. One scope clarification: `src/core/reach/read.ts:84-117` gates stale closures and walks on promotion, not coverage. `squeal-impact/src/coverage.rs:50-94` agrees. Move coverage key `a.ts` to `b.ts`, set the listed key for manual `b.ts` to `other` and leave its result. Without `--group`, both CLIs report `mixed`, stale closures and walks 0, stale coverage one file at 50. Pin this distinction. Extending the promotion gate to coverage would change the reference contract, not repair a Rust-only mismatch.

## What fits

- Twelve unmodified-fixture CLI comparisons matched, including `impact --json`, `reach --json --offset=1 --limit=3`, `reach src --limit=1`, help, node and edge cuts, combined `--group nightly=edit --cut src/index.ts --without-input '*.json'`, and bad paths/options (exits 1 and 2). The alias warning appeared on text and not JSON. `reference/commands.json:206` describes the public read-only command, not the hidden alias.
- SHA-256 hashes of the scratch SQLite files were unchanged across Rust calls. Missing `code.sqlite` stayed absent. The read path uses separate read-only snapshots, with no migration or checkpoint. No TypeScript edits or added unsafe code. Largest added Rust file: 280 lines. The three integration binaries remain consolidated.
- Both graph implementations intern paths as `u32`. Local integration tests exercised loader chains, manifests, globs, pytest plugins, ancestor inputs, search modes and invalidation. The counterexamples above are missing parity cases, not covered by the green default run.

## Inputs for the repair wave

Repair before downstream graph consumers rely on these keys. Split JS resolution and parsing (B3/B4), Python source and project reading (B5/B6), and impact decoding, cwd, barrel and path handling (B1/B2/B7/B8). Keep cases in the existing test binaries. Compare `closure`, preload or plugin closure and `affected` before and after `invalidate` against a fresh graph. Keep incompleteness alongside paths.

For impact, resolve options, read the main snapshot, release it before the optional code read, then prepare and rank once before paging. Keep the 5 s retry budget and 1 s per-attempt busy timeout. Recheck exact stdout, stderr and exits on a clean new SHA, including symlinked temp roots and the failed CI jobs. Re-review these findings and the delta under the process repair budget.
