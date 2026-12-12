# Golden `path-bounds` cases (spec 032 D13; row 018-111)

`path-bounds.jsonl` holds what TypeScript puts on one command line for a list of paths: git's pathspecs for the `squeal code` keeper's listings and for the remote tree, and pytest's test file arguments per process. A Rust implementation of those sites must reproduce every `output`. `path-bounds.test.ts` regenerates the file in memory and fails on any difference. After a deliberate change, rewrite it and add a `rust-parity` row:

```sh
pnpm exec tsx test/contracts/path-bounds/generate.ts --write
```

Line 1 is the header: `{"contract":"squeal-path-bounds","rows":["018-111"]}`. Every other line is `{"kind","name","input","output"}`, written as `../ci/` writes its lines (`../ci/line.ts`: DEL, C1 and U+2028/U+2029 as `\uXXXX` escapes; other non-ASCII text as is).

## The bound

`COMMAND_LINE_PATH_BYTES` (`src/core/fs/command-line.ts`) is 16 KiB. A path counts its UTF-8 bytes plus one for its separator (`commandLineBytes`). Git's pathspecs also stop at a count: 100 for the keeper's listings (`fitsPathspecs`, row 018-108), 256 for the remote tree (`NARROW_LIMIT`). The bound is a constant no caller injects, so the cases cross it by their paths: each kind has a case whose paths add up to exactly 16 KiB and one a byte past, built of names holding `ż` (two bytes), `日本` and `zażółć`.

## Kinds

| Kind | TypeScript | Input | Output |
|---|---|---|---|
| `listing-pathspecs` | `listingDirectories`, then `listingPathspecs` (`src/core/run-evidence/listings.ts`), as `listingMoves` passes them to its three `git --literal-pathspecs ls-files -z <options>` calls | `listings`: the key listings, each ending in `/`, `./` for the root | `directories`: each listing's directory once, `.` for the root; `pathspecs`: `--` and the directories, or `[]` when they do not fit and git lists the whole worktree |
| `pytest-argv` | `split` with `pytestPath` (`src/runners/pytest/run/batches.ts`), as `runPytest` builds each process's command line | `root`, `cwd` (absolute, POSIX), `batchSize`, `files` (the tier's test files, root-relative, in order), `alone` (files that run in a process of their own) | `batches`: per pytest process, in start order, its test file arguments: paths from `cwd`, `/`-separated, after pytest's other arguments |
| `tree-members` | `treeMembers` (`src/core/runner-host/remote/tree.ts`) over the names git would list, as `treePathsFor` answers (review 0.1.806 B1) | `listedHex`: the names git lists for the whole tree (tracked, and untracked but not ignored), each as its raw bytes in hex; `paths`: the paths asked | `wholeTree`: whether the asked paths are past `treePathspecs` and git lists every name; `members`: the asked paths, in asked order, each once, that a listed name holds byte for byte |
| `tree-paths` | `treePathspecs` (`src/core/runner-host/remote/tree.ts`), as `treePathsFor` passes them to `git ls-files -z --cached --others --exclude-standard --` | `paths`: the changed paths asked | `pathspecs`: each path inside the root once, as `:(literal)<path>`, or `null` past 256 paths or 16 KiB and git lists the whole tree |

### What each site does with the output

- `listing-pathspecs`: past the bound the answer is the same as within it. Git's names are kept below a listing's directory by their bytes (`namesBelow`), with or without pathspecs, so an untracked path outside the listings reaches neither the answer nor `linkedFiles`. `test/run-evidence/listing-moves-many.test.ts` checks the answers on a real repository.
- `pytest-argv`: a batch closes at `batchSize` files or when the next file's argument would take it past the bound. A file `alone` names, or one whose argument alone is past the bound, gets a process of its own. The tier's results, failures and timings merge across its processes as before (spec 007 D6).
- `tree-paths`: past either cap, git lists the whole tree instead of the asked paths. No message of the runner-host protocol changes.
- `tree-members`: within the caps git lists the names equal to or below an asked path's bytes (literal pathspecs); past them, every name. Either way a path is a member only when a name has exactly its UTF-8 bytes, so `members` is the same on both sides of both caps. A directory is no member, and neither is a path no UTF-8 holds (a lone surrogate, `\uD800-valid.txt` beside a listed `\uFFFD-valid.txt`). The listed tracked `bad-<ff>.txt` decodes to the asked `bad-\uFFFD.txt`, which git ignores: decoded before the match, that ignored file became a member past the bound, and `writesFor` sent its bytes to the runner host. `test/runner-host/remote/tree-byte-names.test.ts` checks `treePathsFor` and `writesFor` on a real repository at exactly 16,384 and 16,385 bytes and at 256 and 257 paths.

## What is not here, and why

- **Jest's batches.** Jest's `--runTestsByPath` arguments are the same `splitTier` rule with absolute paths, but Jest stays in the Node runner host and is out of Rust's scope (spec 032's coordinator, 2026-12-12). `test/runners/process/split.test.ts` and `test/runners/jest/run/long-paths.test.ts` check it.
- **A CLI case for `squeal code`.** Its output is the same on both sides of the bound; only a listing set past the system's own limit (about 2 MB on Linux) made it fail, which a CLI fixture cannot build cheaply.
- **Windows.** The drift test is skipped there: `pytestPath` joins by the platform's separator.
