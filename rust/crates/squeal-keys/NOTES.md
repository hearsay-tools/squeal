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
| `corpusKey` (pending, row 032-09) | `keys/environment.ts`, the lockfile readers | none yet |

No function reads a file, `.git` or the clock: each takes values or a callback (`hash_of`, `blob_of`, `read`). The I/O that TypeScript does inline (`gitEntryByKind`'s stat, `walkViews`' `isFileSync`, `os.tmpdir()`) is the caller's.

## Choices the spec left open

- **`stripVTControlCharacters` differs by Node version.** Node 22.19 and 24.15 have one pattern; 24.21 and 26.13 have another (OSC sequences, `:` in parameters). The TypeScript fingerprint therefore depends on the Node that runs the daemon. `volatile.rs` uses Node 26's pattern, the one `.node-version` pins. The vectors' escapes (`ESC[31m`, `ESC[39m`) strip the same under both.
- **JavaScript regex semantics.** `\d`, `\w` and `\b` are ASCII without the `u` flag, and `/i` folds ASCII only. The patterns spell each as an explicit ASCII class, `\b` as a one-sided lookaround, and `\s` as JavaScript's set. `fancy-regex` supplies the lookarounds.
- **Re-serializing a resolved config** (`configFieldHash`): `json::parse` puts array-index keys first, as JavaScript does, and `json::number_text` writes numbers as ECMAScript does. This is a private copy for the keys only. Row 032-05's `squeal-json` owns the general writer, and this copy can move there once that row lands. Two inputs JavaScript reads but serde_json refuses: lone-surrogate escapes and numbers beyond f64. Rust then hashes the whole config as `(config)`. No real runner config is known to hold either.
- **A cut inside a surrogate pair** (`cap`, `bodyHash`'s `slice`) is U+FFFD here and a lone surrogate in JavaScript. The UTF-8 bytes a hash reads are the same. `JSON.stringify` of a stored summary would differ (`\ud83d` against the raw U+FFFD bytes).
- **`programSegment`'s comparator** (`a.path < b.path ? -1 : 1`) is inconsistent for equal paths. Here it is a stable UTF-16 sort, the same for unique paths, which a listing has.

## Contract gaps (reported, not edited)

- No `walkView` vector hashes a file line. The first list stops at `data/`, a listing path with no listing view, so its output is `null` before `src/a.ts` counts. The second list has the same shape, and the third is empty. `walk::tests::file_lines_as_typescript_hashes_them` pins one value from TypeScript's `walkViews` instead. A vector whose list holds only files and `.git` would cover it in the contract.
- `failureText` takes errors as JSON values, in their own key order. The Rust type that a runner fills comes with the wire rows.

## The test

`tests/vectors/main.rs` dispatches each vector by `kind`. A kind with no reader fails. `PENDING` holds `corpusKey` with row 032-09; a pending kind whose every vector matches fails as an UNEXPECTED PASS (`a_pending_kind_that_passes_fails`). `a_changed_output_fails` flips one character of an output and expects exactly one failure.

A manual run of the same check, 2026-12-11: `lineHash "plain"`'s output `e20f8fec2450dd92` was edited to `X20f8fec2450dd92`. `cargo test -p squeal-keys --test vectors reproduces_every_vector` then printed `1 vectors differ: line 76 lineHash "plain": expected "X20f8fec2450dd92" actual "e20f8fec2450dd92"` and `FAILED`. `git checkout` restored the file, sha256 `b94e79bc…bb923` before and after.
