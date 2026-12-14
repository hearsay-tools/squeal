# Spec 032 Wave 9a R2: FAIL

**3 proven blockers, 0 should-fix, 1 nit.** Do not land `e9afa8069715b060185d86c37a480a02eb4b03be`. All eight [original counterexamples](wave-9a.md) now match. The repairs for B4, B6 and B8 still lose dependencies, uncertainty or coverage identity on adjacent inputs. These are D15 differences with observable consequences.

## Verification

Clean `cez/ffc938b4` before writing. `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD origin/cand/032w9a-r2 origin/main`:

```text
e9afa8069715b060185d86c37a480a02eb4b03be
e9afa8069715b060185d86c37a480a02eb4b03be
0a906260b23fda40e7785e71efbb749896f845b4
```

`git diff --shortstat 2042f87b90 HEAD`: 36 files changed, 1537 insertions(+), 312 deletions(-). `git diff --check 2042f87b90 HEAD`: no output. Full wave: 83 files, +12646/-7. Cargo from `rust/` via `~/.cargo/bin/cargo` on Linux.

| Command | Result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Done, pnpm 12.15.0 |
| `pnpm run lint` | 5484 files, 3 warnings and 2 infos in unchanged tests, exit 0 |
| `pnpm run typecheck` | Exit 0, no diagnostics |
| `pnpm run check:board` | 161 files, 332 open and Triage rows, ok |
| `pnpm run check:private` | 12646 added lines in 83 files, ok. Local denylist unset, skipped |
| `cargo fmt --check` | Exit 0, no diff |
| `cargo clippy --locked -j 2 -p squeal-graph -p squeal-impact -p squeal-cli --all-targets -- -D warnings` | Finished in 29.81s, no Clippy or manifest warnings |
| `cargo test --locked -j 2 -p squeal-graph -p squeal-impact -p squeal-cli -- --test-threads=2` | CLI 8 + 20, graph 63, impact 1 + 17: 109 passed, 0 failed, 0 ignored |
| `TMPDIR="$link" cargo test --locked -j 2 -p squeal-impact -p squeal-cli -- --test-threads=2` | Symlink to a scratch directory: 46 passed, 0 failed, 0 ignored |

`squeal checks` lists no Rust coverage. `squeal status --wait 60000 $(git diff --name-only origin/main HEAD)` timed out during the hold. After the hold it exited 3 for unmatched paths. The only selected file, `test/policy/board-layout.test.ts`, was current at revision 0. Its own named wait exited 0. Worktree: 0 known failures, 1 of 2892 unknown. No local full suite or `pnpm run build` per brief. No step 6c benchmark: graph libraries and a read-only command, no change to the store, daemon, scheduler, hooks or delivery.

`gh run list --commit e9afa8069715b060185d86c37a480a02eb4b03be`, `gh run view 49414272380 --log-failed` and `gh run view 49414272433`, attempt 1:

- Rust `49414272380`: **failure**. Ubuntu x64 and ARM passed. macOS 26 failed `matching_resume_offers_stopped_news_on_the_peer_book` in the daemon library (265 passed, 1 failed, 126 ignored). `squeal-daemon/tests/service/fast/peer_fast.rs:141` unwrapped `Err(Unavailable)` during verdict admission. Attribution to this wave is **unverified**. This is not R1's symlink failure. Resolve the red run separately.
- Rust parity `49414272433`: **in progress**, clone daemon on both Node pairings. Final result unverified.
- Private material `49414272393`: **success**.

### Independent comparisons

`node --import tsx` loaded the candidate's `Graph`, `readLoaderChain`, `createResolver`, `createPytestGraph`, `deriveRoots` and `moduleFacts`. A scratch `rustc --edition 2024` driver linked the tested `squeal_graph` rlib. Compared each incremental graph with fresh construction on the same files, cwd at root. JS: `--import tsx`, `package.json` with `type: module`, `t.ts` listed. Python: `test.py` listed, prepend, no environment. The three blockers reproduce with Node 22.19.0 and 26.13.0. Paths below `rust/crates/` omit that prefix.

CLI: seed a temporary `.git/squeal` with `python3 "$repo/rust/crates/squeal-cli/tests/impact/fixture.py" "$repo/test/contracts/store/schema.sql" full`. Use isolated HOME. Compare `node --disable-warning=ExperimentalWarning "$repo/plugins/claude-code/dist/cli/squeal.mjs"` with `"$repo/rust/target/debug/squeal"`. The 42 cases under What fits matched stdout bytes, stderr bytes and exits in both execution orders on Node 26. The separate B8 count probe below did not.

## Blockers

### R2-B4 (proven, 032-281): a slash after a JSX prop hides imports

`squeal-graph/src/js/parse/recover/lex.rs:71-76,98-100` treats `/` after every `}` as the start of a regular expression. `recover.rs:10-24` discards ESM records on an unterminated one. With empty `x.ts`, put `import "./facade.js"` in `t.ts`. In `facade.js` use:

```js
import "./x.js"; export const view = <div id={id} />
```

TypeScript: `["facade.js","package.json","t.ts","x.ts"]`, no reasons, `affected(["x.ts"]).transitive = ["t.ts"]`. Rust: no `x.ts`, `Parse error facade.js:1:53`, transitive `[]`. Same cold and after `invalidate` from `<div />`. Spread props `<div {...props} />` fail at `1:56`.

A second slash can hide uncertainty instead. With `export const view = <div id={id} />; import(expr); const c = <br />;` TypeScript reports `import() with a computed specifier at facade.js:1:38`. Rust reports no reason and a complete closure. The same loss occurs mid-edit in `t.ts` with `const a=; const b = { if: 1 } / import(expr) / 2;` (reference `1:33`).

Distinguish expression-closing braces from statement blocks when deciding whether a regex can start. Test the one- and two-slash cases against the lexer, including real regexes, reasons, locations and reverse edges. Merely retrying all `.js` as JSX would not cover mid-edit division.

### R2-B6 (proven, 032-282): stricter dates silently remove a dependency from a complete closure

`squeal-graph/src/python/project/atom.rs:93-109` enforces leap years and month lengths. `tests/python/roots.rs:257-259` asserts rejection without comparing the actual oracle. The previous digit-prefix check admitted these inputs. Use R1's `uv_build` fixture, replacing the unused atom:

```toml
[project]
name = "mine"
version = "1.0"
[build-system]
build-backend = "uv_build"
[tool.demo]
number = 2023-02-29
```

`test.py` imports `hidden`, `src/hidden.py` imports `foo`, `foo.py` is empty. `src/runners/pytest/graph/derive-roots.ts:226-230` uses `smol-toml`, which accepts this date and `2024-04-31`. TypeScript derives `src` without a note. Rust gives no root and `Invalid TOML document: invalid date`. Both report complete, but Rust loses `src/hidden.py` and `foo.py` from both test and plugin closures. `affected(["foo.py"]).transitive` changes from `["test.py"]` to `[]` cold and after invalidating `pyproject.toml`.

Match the pinned parser's date acceptance at this boundary, not a calendar validator. Correct the inverse expectations. Pair rollover cases with rejected dates, times and numeric tails and compare notes as well as root selection. For example `1__0` rejects on both but reports `illegal underscore` versus `unfinished numeric value`. Keep the `123blah` rejection in nested metadata.

### R2-B8 (proven, 032-283): the SQLite count lookup conflates two files

`squeal-impact/src/coverage.rs:177-188` passes `path.to_string_lossy()` to `record.rs:35-58`. This is not an OS probe. TypeScript `src/core/reach/read.ts:194-206` looks up the original path via `src/core/code/store/counts.ts:52-61` using `json_each` on a JSON array, not a lossy TEXT bind.

In the full fixture, touch `a�.js` (U+FFFD). For `a.ts`, set `test_files.closure_paths` to the JSON text `["a.ts","a\ud800.js","a�.js","src/x.ts"]`. Set `coverage.record` at key `a.ts` to finished raw deflate of:

```json
{"v":1,"sources":[{"path":"a\ud800.js","blob":"x","lines":"Aw==","covered":"","functions":[[1,0,2,1,1]]}],"unread":[]}
```

Insert only the replacement character file's count into `code.sqlite`, with the fixture worktree id:

```sql
INSERT INTO files VALUES (:id,'a�.js','x','javascript',1,12,1,0);
INSERT INTO counts VALUES ('x','javascript',1,'[]','[]',1);
```

`impact --json` exits 0 on both. For `a\ud800.js`, v3 `files[].coverage` changes from `unknown: 1.125, loadedOnly: 0` to `unknown: 0, loadedOnly: 1.125`. Without the count both say unknown. Change the source to U+FFFD and both say loaded only. Rust used a different file's count to settle an ambiguous hit.

Keep JS identity in the count cache and lookup. Use the same JSON path lookup as TypeScript or return no count when an exact TEXT key cannot be represented. Pin all three outcomes with separate fixtures.

## Should-fix and nits

No should-fix. **N1 (proven, 032-283):** `squeal-impact/src/lib.rs:33-35` resolves the cwd once for all arguments, but `squeal-store/src/layout.rs:14-19` canonicalizes the resulting directory again during discovery. No observed output difference. If consolidating this, let root discovery accept an already resolved directory. Keep absent targets lexical.

## What fits

- **B1:** 14 comparisons. For test and environment walks, intact JSON with `Z_SYNC_FLUSH`, a half stream and a missing final byte all returned exit 1, `store-unreadable`, `Error: unexpected end of file`. Finished controls returned v3. The same three whole-record failures gave `noRecord: 1.125, called: 0` instead of the finished control's `called: 1.125`. A sync-flushed shared part earned credit only with a finished manifest.
- **B2:** Five CLI comparisons from a symlink: in-tree and missing targets exited 0, a real outside sibling exited 1 by name and 2 at either end of a cut. The library test exercises an explicitly symlinked cwd, not only the shell's physical cwd. Both suites passed with symlinked `TMPDIR`.
- **B3:** Missing `a/index` was among 20 closure paths and directly selected `t.ts`. Add bare, add `index.ts`, delete bare, restore bare, delete suffix, delete bare: cold and invalidated paths and affected sets agreed at all seven states. Bare won when both existed. Only the suffix-only state omitted the direct hit.
- **B4:** Bare `<div />` and `import "./x.js"; const a=` retained `x.ts` without reasons. A trailing `import {` reported `1:26` after the same import. On a second line `"😀"; import(x); require(y)` reported `2:7` and `2:18`.
- **B5:** Latin-1 cookie and `# caf\xe9` preserved `foo.py` through `unicode_dep.py`. Changing its import to `bar` moved the test and plugin edges and transitive hit to `bar.py`. No old hit or decoding note. Removing the file before a content-change reparse still produced Rust's distinct `cannot read` reason. TypeScript omitted that reason. The I/O error branch predates the repair (`squeal-graph/src/python/modules.rs:63-72`), not a new decoding regression.
- **B6:** `123blah` alone and nested gave zero roots, `illegal character in numeric literal` and only the absent probes and test. Signed, underscored, hex and exponent numbers, leap day, local time and UTC and offset datetimes restored the root and edges.
- **B7:** Eleven v3 `src/index.ts` variants matched at `savedEditSeconds: 1.125`. Value re-export plus exported type, side-effect import plus exported interface and inline `export {type T}` all gave `barrel: true`. Declaration-level type-only re-export and executable controls gave false.
- **B8:** Twelve comparisons including `reach --json` without `code.sqlite`. Original `absent: 1`, `sources: 4` matched. With six distinct JS names the report gave 6 absent then 0 with bytes, 9 sources both times. UTF-16 order was D800, D801, emoji, DFFF, E000, FFFD between `a` and `.js`. Named, paged, walk, cut, text and unambiguous coverage controls agreed.
- Full wave: largest changed Rust file 293 lines. No added `unsafe`, TS edits or extra integration binaries. `tests/graph.rs`, `tests/impact.rs` and `tests/cli.rs` remain the entry points. No live user store used by probes. Scratch SQLite file hashes were unchanged across Rust calls. Missing code store stayed absent.

## Inputs for the next repair

Keep three owners: JS recovery, Python atom compatibility and impact count identity. Add the comparisons to the existing binaries. Keep paths and reasons together across cold construction and invalidation. Resolve names and cuts before the main read, release it before the optional code read, then prepare and rank before paging. Retain the 5 s retry budget and 1 s per-attempt busy timeout. Recheck the new SHA and CI under the process repair budget before downstream graph consumers rely on it.
