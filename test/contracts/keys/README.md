# Golden key vectors (spec 032 D4)

`vectors.jsonl` holds what the TypeScript key functions give over fixed inputs. `rust/crates/squeal-keys` must reproduce every `output`. `keys.test.ts` regenerates the vectors and fails on any difference. After a deliberate change (spec 032 D3), rewrite the file and add a `rust-parity` row:

```sh
pnpm exec tsx test/contracts/keys/generate.ts --write
```

Line 1 is the header: `keyFormat` and `encodings`, the version tags the keys hold. The unexported ones are read from their declaring source line, keyed `<file>#<NAME>`. Every other line is `{"kind","name","input","output"}`. `kind` names the function. Byte inputs and outputs are lowercase hex. Text stays JSON text, written as raw UTF-8.

What a reader needs to know per kind:

- `hashes`, `blobs`, `outside`: a `hashOf` table. A listed path maps to its hash; `null` or an unlisted path is an absent file.
- `environmentHash`, `environmentRecord`: `format` is the key format to hash under; `ci` enters the descriptor only.
- `checkKey`: `closure` is already sorted, as `assembleClosure` gives it. `keyFromSegments`: `segments` are the encoded segments in hex. `encodeSegment`: output is the segment's UTF-8 bytes in hex.
- `corpusKey`: the validity corpus's `key` cases, with `input` as the corpus writes it. `input.installed` is a file tree to write. Its root is both the project root and the worktree root of `installedDependencies`. `output` holds the installed fingerprint, note and patches hash, the environment's installed input, the test file's dependency segment, and the two keys.
- `gitEntryByKind`, `walkView`: the worktree's `.git` is a directory, a file or absent (`input.kind`, `input.gitEntry`). A `walkView` path missing from `hashes` that is no file on disk is absent (`-`). An unhashed listing path (`lib/`) gives no view (`null`).
- `createLintKeyer`: `output` is the key of each of `input.files`, in order, from one keyer. It equals `lintKey`'s.
- `bodyHash`: `from` and `to` are UTF-16 code-unit offsets into `text`, as JavaScript's `slice` reads them.
- `lineHash`, `bodyHash`: JavaScript's `\s` removes U+FEFF and keeps U+0085.
- `compare`, and every sort inside the keys: UTF-16 code-unit order, not UTF-8 byte order.
- `describeFailure`: the temp roots are `os.tmpdir()`, its real path and `/tmp`. The inputs only use `/tmp` (`input.tempRoots`).
- `failureText`: `storeFailureText`'s id and the row it inserts into `failure_texts`; `errors` is `JSON.stringify` of the input errors in their key order.
- `statMs`: Node's stat time, `sec * 1000 + nsec / 1e6` in f64. `keys.test.ts` checks the formula against a real stat.
