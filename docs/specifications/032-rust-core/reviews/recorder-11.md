# The raise to recorder 11: copied and moved folders, names in `node_modules` (032-1424, 032-1437)

Commits `4611a6cac8`, `4cb06870f2`, `10c35341e4`, `ee8900609c`, `4f9102c822`, `8a035ee246`. Everything ran on `4f9102c822`; `8a035ee246` changes only tests and was read. **FAIL so far: one blocker.** The cost is still measured.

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
