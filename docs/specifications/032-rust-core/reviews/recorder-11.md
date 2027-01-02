# The raise to recorder 11: copied and moved folders, names in `node_modules` (032-1424, 032-1437)

Commits `4611a6cac8`, `4cb06870f2`, `10c35341e4`, `ee8900609c`, `4f9102c822`, `8a035ee246`. Everything ran on `4f9102c822`; `8a035ee246` changes only tests and was read. **FAIL so far: one blocker.** The cost is at the end.

## Blocker

**A copy with a `filter` also records what the filter leaves out.** From `4611a6cac8`: `record` in `src/runners/observe/fs.cjs` calls `api.copies` whatever the options say.

```js
fs.cpSync(".", tmp + "/c", { recursive: true, filter: (s) => !/^(node_modules|out|\.git)/.test(s) });
```

The walk names `.git`, and no key can hold that. So a test that copies its project never gets a result. `status --wait` ends with exit 3, and each question runs the test four times.

| The same scene, 8 steps | recorder 11 | recorder 10 (`bbc8a66670`) |
| --- | --- | --- |
| Vitest 5 | 8 steps without an answer, 32 runs | 8 right, 3 runs |
| Vitest 4 | 8 without an answer, 31 runs | 8 right, 3 runs |
| Jest | 8 without an answer, 28 runs | 8 right, 3 runs |

Two smaller forms. A tracked log that the filter leaves out runs the test again at each change. And 20,000 files left out cost 143 ms in place of 15 ms for the copy, and a record of 1.76 MB in place of 4 KB.

Repair: no walk when `options.filter` is a function. With a filter Node asks for each name by `fs` itself, and the row has the right ones. Tried on the recorder alone with Node 26.15.1 and 22.19.0: seven copies with a filter (sync, promise, async filter, whole project, an unreadable folder left out, three in a left folder) give the names of recorder 10, and the two that list no folder around their own are no longer marked as unsafe. Not tried: a filter together with `dereference`.

## Runs

| Run | Result |
| --- | --- |
| 29 scenes beside `bbc8a66670`, which has the same engine and recorder 10, and stable ([53284948218](https://github.com/hearsay-tools/squeal/actions/runs/53284948218)): Vitest 5.0.3, 4.1.10, Jest 30.2.0, node:test | 0 wrong passes on Vitest 5, Vitest 4 and Jest. On node:test reads key nothing, as before |
| of these, the 14 copy scenes of [beta-269-b.md](beta-269-b.md) | all still apply, all right |
| `rename` of a tracked folder or file and back | no saved result; recorder 10 has a wrong pass when the test cleans up |
| `openAsBlob` | right; recorder 10 has a wrong pass |
| The name of a left folder in `node_modules/.cache` | told as failed, as by hand; recorder 10 keeps the pass |
| A tool writes a folder and the test moves it; a file written beside its place and moved there | the same as recorder 10 |
| A store filled by recorder 10 or by 0.1.812, with two worktrees, then the new version | each test file runs once more, a failing one with its confirmation. Then 0 runs over two restarts and in the second worktree. The wrong pass that it held is gone. The same on all four runners |

## From the code

- The four numbers in `squeal-ci` agree with the TypeScript. Jest needs no raise of its own: its key holds the recorder, and `squeal ci record` does not record it.
- A walk that fails halfway ends `unshown`, so nothing is saved beside a left folder. `cp` fails at the same place.
- Nit: `moves` throws for a source that is not there, and the `w` of that name is then not recorded. The name is in the row as absent, so the key holds it.

## Not tested

A filter with `dereference`, native addons, a copy of the worktree by a program, containers, a remote machine, macOS.

## Cost

One test copies a folder of 50, 1,000 or 10,000 files of 200 bytes, in a project with 20 test files and all three folders. `4f9102c822` beside `19c4fa4c77` and stable, 3 pairs by turns, Xeon 6975P-C, 4 CPUs, steal at most 0.4 % ([53286008490](https://github.com/hearsay-tools/squeal/actions/runs/53286008490)). The head also holds the merged line (1394), so a small difference need not come from the recorder. Medians of the pairs.

| | base | head | head / base | stable |
| --- | --- | --- | --- | --- |
| Edit of a module until the answer, 50 files copied | 0.38 s | 0.39 s | 1.02 | 0.51 s |
| the same, 1,000 files | 0.38 s | 0.39 s | 1.02 | 0.51 s |
| the same, 10,000 files | 0.57 s | 0.81 s | **1.41** | 1.50 s |
| processor seconds of that edit, 50 files | 0.47 | 0.48 | 1.03 | 0.87 |
| the same, 1,000 files | 0.48 | 0.54 | **1.14** | 0.95 |
| the same, 10,000 files | 0.68 | 1.02 | **1.49** | 1.16 |
| Edit of a copied file until the answer, 50 / 1,000 / 10,000 files | 0.1 s, wrong: nothing ran | 0.39 / 0.39 / 0.80 s, the test ran 9 of 9 times | | 0.49 s, wrong |
| Edit of a module of a plain test | 0.38 s | 0.39 s | 1.02 | 0.50 s |
| Start, nothing changed, until the answer | 0.36 s | 0.47 s | **1.30** | 1.27 s |
| Memory, highest of all processes | 181 MiB | 204 MiB | **1.13** | 411 MiB |

More than 10 % worse: the numbers in bold. That is the price of 11,050 files which are inputs now, and each number stays below stable. A test that copies 1,000 files or fewer answers as fast as before.

The table of that run is red by my own scene: it gave the second worktree a name that the kit had taken, so each version ended before the last part. That part ran again on a Xeon 8573C, where the kit also saw its planted fault and the right versions ([53288834671](https://github.com/hearsay-tools/squeal/actions/runs/53288834671)): another worktree until all is current 1.61 s before and 1.70 s now (1.05), its processor time 1.06, 30 s at rest 1.01, the first run of all 1.11, the store 1.65 and 2.52 MiB (1.53).

A harder case: 100 of 120 test files each copy the same folder of 1,000 files, as the tests of a command line tool do. The same versions, 3 pairs, EPYC 9V45, 4 CPUs, steal 0 % ([53288874319](https://github.com/hearsay-tools/squeal/actions/runs/53288874319)).

| | base | head | head / base | stable |
| --- | --- | --- | --- | --- |
| The first run of all | 9.6 s | 11.4 s | **1.19** | 10.6 s |
| processor seconds of it | 28.5 | 33.9 | **1.19** | 28.3 |
| Edit of a module of a plain test until the answer | 0.41 s | 0.42 s | 1.02 | 0.62 s |
| Edit of a file that 100 tests copy | 0.7 s, wrong: nothing ran | 9.5 s, all 100 ran | | 1.0 s, wrong |
| processor seconds of a start, nothing changed | 0.55 | 0.64 | **1.15** | 1.38 |
| Another worktree until all is current | 0.74 s | 0.76 s | 1.03 | 1.25 s |
| Memory at rest with two worktrees, after a start | 193 MiB | 207 MiB | 1.07 | 390 MiB |
| Memory, highest | 203 MiB | 278 MiB | **1.37** | 420 MiB |
| The store at the end | 1.2 MiB | 5.4 MiB | **4.47** | 0.8 MiB |

The head ran the 100 tests twice and the base once, and that counts in its highest memory and in the store. No number here speaks against the raise.
