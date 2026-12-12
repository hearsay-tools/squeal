# Golden `ci` cases (spec 032 D13; rows 018-108, 018-109, 018-110)

`ci.jsonl` holds what TypeScript's `ci` code gives over fixed inputs that the CLI parity harness (`../cli/`) cannot build: an evidence directory, a repository holding names no UTF-8 reads, and a child that fails to start. A Rust `ci` must reproduce every `output`. `ci.test.ts` regenerates the file in memory and fails on any difference. After a deliberate change, rewrite it and add a `rust-parity` row:

```sh
pnpm exec tsx test/contracts/ci/generate.ts --write
```

Line 1 is the header: `{"contract":"squeal-ci","rows":[...]}`. Every other line is `{"kind","name","input","output"}`. DEL, C1 and U+2028/U+2029 are written as `\uXXXX` escapes, like C0, so a reader that splits on more than `\n` still gets one case per line. Other non-ASCII text is written as is.

The rust-parity rows these cases are for: 018-108, 018-109 and 018-110. The CLI cases for the same rows are `cli/ci-export-withheld-shard` and `cli/ci-export-withheld-all` (`../cli/ci-cases.ts`). They are listed in `../binary-gaps.ts` as known gaps for the Rust binary: `ci` commands are not in Rust yet.

## Kinds

| Kind | Row | TypeScript | Input | Output |
|---|---|---|---|---|
| `withheld-record` | 018-110 | `readRecorded(dir)` (`src/core/ci/inputs.ts`), then `withheldLine` (`src/core/ci/withheld.ts`) as `ci record` prints it (`src/cli/ci-parts.ts`) | `files`: the evidence directory's files, by name, as text | `touched` (`"all"` or the sorted paths), `withheld` (`{causes, files, unknownFile}` or `null`), `line`: the stderr line `squeal ci record: ...\n`, or `null` |
| `withheld-export` | 018-110 | `withheldLines`, `countsText`, `nothingText` (`src/cli/ci-export.ts`) | `counts` (every `CiExportCounts` field), `withheld` (the left-out files as `{project, path}`, in the export's order), `file` | `fileLines`, `counts`, `nothing` |
| `git-names` | 018-108 | `trackedRewrites` (`src/core/scheduler/rewritten-reads.ts`) or `listingsBelowHere` (`src/core/ci/inputs.ts`) | `tree`; `call`; `rewritten` (one list per observation) or `directories` and `below` | `pathspecs` (whether the paths went on git's command line, `fitsPathspecs`); `tracked`, or `below`: `below(d)` for each of `below` |
| `end-child-start` | 018-109 | `hashInChild` (`src/core/ci/endpoints-child.ts`) through `test/ci/endpoints-child-start-entry.ts` | `relaunch`: the relaunch executable, a name in a fresh empty directory that is also the root | the entry process's `stdout`, `status` and `stderr` |

### How `ci export` prints `withheld-export`'s texts

`write` in `src/cli/ci-export.ts` prints each of `fileLines` to stderr as `squeal ci export: <line>\n`. With no test file to export, it then prints `squeal ci export: <nothing>; wrote nothing\n` to stderr and exits 1. Otherwise it writes the bundle, prints `<counts>\n` to stdout and exits 0. The CLI cases pin that composition byte for byte on stdout and the exit code.

### `withheld-record` inputs

The evidence lines are written by the hooks in the recorded processes (`src/runners/ci-runtime/evidence.cjs`). A whole-run withhold is `{"w":[],"t":[""],"c":<cause>,"f":<test file or null>}`. Before row 018-110 it was `{"w":[],"t":[""]}`, and `legacy-line` keeps reading it. Only `*.ndjson` files are evidence. `attribution.cjs`'s `who-*.json` records lie beside them and are never read as evidence (`attribution-records-beside`). A line that is no JSON object is skipped (`noise-lines`).

### `git-names` tree

`tree` lists files by their path's bytes as hex (`pathHex`) and whether git tracks them. A Rust test writes each file with the content `x\n` in a fresh repository with one empty commit. It then commits the tracked files and writes the untracked ones after. The tree:

- tracked: `data/x.txt`, `bad-<ff>.txt`, `odd-<ff>/deep/file`, `fixtures/<ff>/x.txt`;
- untracked beside them: `bad-�.txt` and `odd-�/own.txt`, whose names are what the tracked byte names decode to.

The asked lists are written out in full: 2 paths, 100 (on the command line) and 101 (past `PATHSPEC_LIMIT`, so git lists everything). `rewrites-beside-201` gives a second observation of 200 paths. It pins that one observation's answer does not move when another pushes the count past the limit.

## What is not here, and why

- **An injected pathspec limit.** `PATHSPEC_LIMIT` (100 paths, 16 KiB, `src/core/fs/git-names.ts`) is a constant that no caller injects, so these cases cross it by count, at 101 paths. The byte side of the limit (16 KiB and 16 KiB + 1) is checked in `test/ci/inputs-byte-names.test.ts`.
- **The withholding process's attribution.** Which test file a withhold line names (`f`) is decided inside the recorded Node processes: `children.cjs`, `attribution.cjs` and the `/proc` parent chain. Those hooks are runtime files that `ci record` preloads whichever binary starts it, so a Rust `ci record` ships the same files. `test/cli/ci-record-withheld.test.ts` checks them end to end. This contract starts from the line they write.
- **`ci record`'s and `ci export`'s stderr end to end.** The CLI parity harness compares stdout and the exit code only. The stderr lines are pinned here by the functions that make them.
- **Other platforms.** Off Linux, the generator leaves the `git-names` cases out, and the drift test is skipped: macOS and Windows refuse a name that is not UTF-8.
