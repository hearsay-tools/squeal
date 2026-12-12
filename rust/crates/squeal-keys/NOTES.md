# squeal-keys: notes for the next row (032-06, 2026-12-11)

## Where each TypeScript function lives

| Kind in `vectors.jsonl` | TypeScript | Rust |
|---|---|---|
| `compare`, `statMs` | `fs/compare.ts`, Node's `msFromTimeSpec` | `js::compare_utf16`, `js::stat_ms` |
| `bodyHash`, `lineHash`, `lintFingerprint` | `code/count/walk.ts`, `lint/fingerprint.ts` | `text_hash` (`\s` is `js::is_js_whitespace`) |
| `environmentHash`, `environmentRecord` | `keys/environment-hash.ts`, `environment-descriptor.ts` | `environment` |
| `checkKey`, `encodeSegment`, `keyFromSegments`, `runtimeIdentity` | `keys/check-key.ts`, `runtime-files.ts` | `check_key` |
| `blobHash`, `namesHash`, `constant`, `gitEntryByKind`, `worktreeId`, `cloneId` | `hash/blob.ts`, `keys/observed.ts`, `fs/git-layout.ts`, `store-process/paths.ts` | `files` |
| `programSegment`, `lintEnvironment`, `lintKey`, `createLintKeyer` | `lint/pass/keys.ts` | `lint` |
| `walkHash`, `walkView` | `store/list-walks.ts`, `scheduler/walk-view.ts` | `walk` |
| `describeFailure`, `failureText` | `state/fingerprint.ts`, `store/repos/results.ts` | `failure`, `volatile` |
| `corpusKey` | `keys/environment.ts`, the lockfile readers, `keys/dependencies.ts` | `packages`, then `environment` and `check_key` |

No function reads a file, `.git` or the clock: each takes values or a callback (`hash_of`, `blob_of`, `read`). The I/O that TypeScript does inline (`gitEntryByKind`'s stat, `walkViews`' `isFileSync`, `os.tmpdir()`) is the caller's.

## Choices the spec left open

- **`stripVTControlCharacters` differs by Node version** (review wave 1 B4). Node 22.19 and 24.15 have one pattern; 24.21 and 26.13 have another (any OSC sequence, `:` between parameters). The TypeScript fingerprint, summary and failure-text id therefore depend on the Node that ran the daemon: `A ESC[38:2:1:2:3m B` is `A:2:1:2:3mB` on Node 22.19 and `AB` on Node 26.13. Both patterns are here, and `describe_failure` and `strip_vt_control` take the one to use as a `VtPattern` argument (`Node22`, `Node24_21`), with no default. The vectors' escapes (`ESC[31m`, `ESC[39m`) strip the same under both, and the vector test reads every `describeFailure` vector under both.
- **Which pattern the Rust daemon uses is not decided here.** It goes to the human before the daemon wave: a fixed pattern (and which), or the pattern of the Node that wrote a store's existing fingerprints, and how a store written under the other one is treated at cutover (a changed fingerprint reads as a changed failure).
- **JavaScript regex semantics.** `\d`, `\w` and `\b` are ASCII without the `u` flag, and `/i` folds ASCII only. The patterns spell each as an explicit ASCII class, `\b` as a one-sided lookaround, and `\s` as JavaScript's set. `fancy-regex` supplies the lookarounds.
- **JSON is `squeal-json`'s** (review wave 1 N1, JSON half): the keys' private `json.rs` is gone. `configFieldHash` re-serializes a resolved config through `squeal_json::parse` (array-index keys first, a lone-surrogate escape kept, `1e400` as `Infinity`, all as `JSON.parse`) and `squeal_json::to_string` (ECMAScript number text, a lone surrogate written `\ud800`). `resolved_config = {"argv":["\ud800"]}` keeps its `argv` field, as TypeScript does (`environment::tests`).
- **JavaScript strings** are `squeal_json::JsString`: UTF-16 code units, a lone surrogate kept. A `String` while well-formed, code units otherwise; see its module for why not WTF-8. The failure summary is one: its caps cut code units, so an emoji across the 300-unit cap leaves the lone high half, and `JSON.stringify([summary, ...])`, the failure-text id's input, writes it `\ud83d` (review wave 1 B3, `failure_tests.rs`). It becomes UTF-8 lossily, each lone half as U+FFFD, only where Node encodes: a hash of the string itself (`bodyHash`'s `slice`) and a SQLite TEXT binding (the store's).
- **`CheckError`'s fields are Rust strings.** A runner's message cannot carry a lone surrogate into `describe_failure` yet. TypeScript's would, and its summary keeps it. The wire rows that fill `CheckError` (a later wave) decide whether those fields become `JsString`; the fingerprint's regex steps (`volatile.rs`) run on `&str` and would then need a path that keeps the halves.
- **`programSegment`'s comparator** (`a.path < b.path ? -1 : 1`) is inconsistent for equal paths. Here it is a stable UTF-16 sort, the same for unique paths, which a listing has.

## Contract gaps (reported, not edited)

- No `walkView` vector hashes a file line. The first list stops at `data/`, a listing path with no listing view, so its output is `null` before `src/a.ts` counts. The second list has the same shape, and the third is empty. `walk::tests::file_lines_as_typescript_hashes_them` pins one value from TypeScript's `walkViews` instead. A vector whose list holds only files and `.git` would cover it in the contract.
- `failureText` takes errors as JSON values, in their own key order. The Rust type that a runner fills comes with the wire rows.

## The test

`tests/vectors/main.rs` dispatches each vector by `kind`. A kind with no reader fails. `PENDING` is empty after row 032-09; a pending kind whose every vector matches fails as an UNEXPECTED PASS (`a_pending_kind_that_passes_fails`). `a_changed_output_fails` flips one character of an output and expects exactly one failure.

A manual run of the same check, 2026-12-11: `lineHash "plain"`'s output `e20f8fec2450dd92` was edited to `X20f8fec2450dd92`. `cargo test -p squeal-keys --test vectors reproduces_every_vector` then printed `1 vectors differ: line 76 lineHash "plain": expected "X20f8fec2450dd92" actual "e20f8fec2450dd92"` and `FAILED`. `git checkout` restored the file, sha256 `b94e79bc…bb923` before and after.

## Dependency features (row 032-10, review wave 1 N4 and N1, 2026-12-11)

`sha1` and `sha2` take no default features: `alloc` (boxed digests) and `oid` (OID metadata) were unused, and `const-oid` leaves `Cargo.lock`. `fancy-regex` takes its defaults except `variable-lookbehinds`, since every lookbehind in `volatile.rs` is fixed width: `perf`, `std` and `unicode` stay (the patterns match non-ASCII code points such as `\x{2028}` and use `.` and negated classes over any scalar). `regex-automata`'s `dfa-search` stays enabled: fancy-regex's own dependency on it turns it on, not the feature.

`cargo tree --locked -e features`, before (303c011086) and after, for `squeal-keys` and `squeal-store`:

| Crate | Features before | Features after |
|---|---|---|
| `sha1` 0.11.0 | `default`, `alloc`, `oid` (digest `alloc`, `oid`; `const-oid` 0.10.3) | none (digest `default`, `block-api`) |
| `sha2` 0.11.3 | `default`, `alloc`, `oid`, used by `squeal-keys` and `squeal-store` | none, used by `squeal-keys` only |
| `fancy-regex` 0.21.0 | `default`, `perf`, `std`, `unicode`, `variable-lookbehinds` | `perf`, `std`, `unicode` |
| `squeal-store` | `sha2` `default` | `squeal-keys` (the ids' one owner, N1) |

`cargo tree --locked -i sha2` lists `squeal-keys` and `squeal-store` before, `squeal-keys` alone after (with `squeal-store` under it). `squeal-store` now compiles `fancy-regex` and `sha1` too, through `squeal-keys`: the cost of one owner for the ids. The linker drops what a binary does not call.

## Installed dependencies (032-09, 2026-12-12)

- `packages::installed_dependencies(source, project)` takes a worktree-scoped `InstallSource` and a normalized project directory relative to it (`""` for the root). Supply `readIfFile` bytes, immediate dirents, `lstat` times (`js::stat_ms`) and link targets. The source owns filesystem access and worktree boundaries. A missing directory is `NotFound`, not an empty listing: the scans treat unreadable packages as runtime and opaque. No store or process state is involved.
- `npm.rs` and `pnpm/mod.rs` check folder and link observations before trusting a graph. `folders.rs` implements the two stale fallbacks: npm sorts all paths together, pnpm walks sorted roots depth first. The note is a `JsString` because an escaped missing path can hold an unpaired surrogate. `pnpm/lock.rs` recognizes the same limited text layout as `pnpm-lockfile.ts`, not general YAML. Unknown layouts keep the normalized whole fingerprint without a graph.
- Save the note and patches if needed before consuming the reading with `read.dependency_keys(environment)`. Put `keys.environment` in the core environment, `keys.of(test_packages)` in each check, and use `keys.installed` for whole-install comparisons. `None` and a known empty package list differ. Reuse the reader for files of this project and observation only. The closures and lazy package scans live with it, not in a global cache.
- `tests/vectors/corpus.rs` follows `corpus-vectors.ts` over an in-memory tree. The 16 cases compare every intermediate value and both keys. `tests/vectors/packages.rs` also pins TypeScript `installedDependencies` and `dependencyKeys` readings on scratch trees with real symlinks, patches and malformed inputs. Node 22.19.0 and 26.13.0 agreed. Two snapshot ids mapping to the same virtual folder must resolve in JS Map insertion order, not Rust hash iteration order.
- Manual check against this worktree's pnpm install: a scratch filesystem adapter and the TypeScript readers produced identical whole fingerprint (`2b60a68e…233d`), null note, empty-import environment, and five segments from `test` (`acorn`, `chokidar`, `smol-toml`, `@parcel/watcher` as whole, `missing`). No generated contract changed.
