# beta.269, part b: the shared TypeScript, the random test and the cost

Head `1b24ba4f09f25216b9cbd382683503026ec7760a`, base `1d12f53e0c415cae38bbedbb648e54ade37375d2`. **FAIL so far: one blocker.** The rest of the list goes on.

## Runs

| Run | Result |
| --- | --- |
| Random test, seeds 129 to 136, 28 steps, `groups=true` ([53277315874](https://github.com/hearsay-tools/squeal/actions/runs/53277315874)) | raw logs: 8 of 8 `HUNT CLEAN`, each with 28 steps done |
| The same seeds, `lists=true`, `shadow=true` ([53277318411](https://github.com/hearsay-tools/squeal/actions/runs/53277318411)) | raw logs: 8 of 8 `HUNT CLEAN` |
| `pnpm run build` into empty `dist` folders, each file compared with the committed one ([53277640698](https://github.com/hearsay-tools/squeal/actions/runs/53277640698), job `bundles`) | every file that the build writes is the same, byte for byte. The job is red by my own check: it also emptied `plugins/codex/dist`, which the build does not write and this range does not change |
| 32 scenes beside the base and stable, each answer compared with the same test run by hand on a copy of the same content ([53277640698](https://github.com/hearsay-tools/squeal/actions/runs/53277640698)): Vitest 5.0.3, Vitest 4.1.10, Jest 30.2.0, node:test, Node 26.13.0 | the blocker below, on Vitest 5, Vitest 4 and Jest; note 1. node:test gives the same answers on all three versions, as its reads key nothing. In this round the scenes shared hard links of `node_modules`, so some runs on both sides got no result; no pass can come from that |
| All scenes again with real copies of `node_modules`, and more ways to take a folder ([53279936011](https://github.com/hearsay-tools/squeal/actions/runs/53279936011)), Vitest 5, Vitest 4 and Jest: `cp -r`, tar, a child process, a thread, links, a hard link, a rename, glob, streams, a descriptor, sizes, ignored files, modules | on each runner 11 steps wrong on the head and not on the base: all are folder copies or note 1. 1423 (wide folders) and 1420 (setup file edited while tests run) are right |
| 1401 in the same run: 70 moves and swaps of folders under a watch, three versions, both Vitests and Jest | 0 wrong passes, 0 other faults |
| A second test counts the folders that the first one leaves, by `readdir` and by `glob`, asked again after each new run of the first, after a restart, and with one more folder made while Squeal was stopped; also on `b1af41a6a6`; Vitest 5 and Jest | 240 answers, 0 wrong on both versions |
| Lint, typecheck and build of the head ([53283220530](https://github.com/hearsay-tools/squeal/actions/runs/53283220530), job `checks`) | 0 errors, 28 warnings, tree clean |
| 1401 on macOS 26 in the same run, 70 moves and swaps, Vitest 5 | 0 wrong passes, 0 other faults on the head and the base. The other scenes of that run failed by my own workflow and ran again |
| 12 scenes of left folders and restarts on macOS 26, Vitest 5 and Jest ([53286052927](https://github.com/hearsay-tools/squeal/actions/runs/53286052927)) | as on Linux: the only steps wrong on the head and not on the base are those of the copied folder. Left folders keep their pass over restarts and a new worktree; a changed, added or aliased import while stopped is told. Stable gave no answer in this setup, so it is not compared here |
| 20 edits with 8 worktrees, 3 rounds by turns on one machine ([53278601652](https://github.com/hearsay-tools/squeal/actions/runs/53278601652)) | see Cost; 20 of 20 answers right on every version |

## Blocker

**A test that copies a folder of the project into its left temporary folder keeps a wrong pass.** From `0ea2f8a781` (1424).

```js
const d = fs.mkdtempSync("out/t-"); // out/ is ignored
fs.cpSync("data", d + "/c", { recursive: true });
if (fs.readFileSync(d + "/c/value", "utf8") !== "1") throw Error("value");
if (fs.readdirSync(d + "/c").length !== 1) throw Error("names");
```

`data/value` is tracked. The pass is saved. Then `data/value` becomes `2`, or `data/` gets a second file. `status --json --wait` exits 0, `current`, `pass`, `complete: true`, and no run starts. By hand on the same content the test fails. The base never saves this pass, runs the test again and exits 1. Stable has the wrong pass too. Shown on Vitest 5, Vitest 4 and Jest.

Cause: of a folder copy the recorder names the folder and not what is in it (`src/runners/observe/fs.cjs:593`). That gap is older, see [032-1308](../tasks/032-1308.md). Until now the left folder kept such a run from being saved, and `unshown` takes that away. Smallest repair: a `cp` of a folder that is not the run's own ends `unshown`. Better: the source folder as an input with all in it.

How far the older gap goes ([53279753989](https://github.com/hearsay-tools/squeal/actions/runs/53279753989), Vitest 5 and Jest, `cpSync` and `promises.cp`, a copied file changed or a file added):

| The copy | head | base | stable |
| --- | --- | --- | --- |
| stays in `out/` | wrong pass | told as failed | wrong pass |
| in `out/`, the test cleans up | wrong pass | wrong pass | wrong pass, Jest: no result |
| in the system's temp folder, cleaned up or not | wrong pass where the first pass was saved | the same | the same |
| made file by file, or with a `filter` | right | right | right |

So a repair that only ends `unshown` brings back the base. The source folder as an input closes the rest.

## Notes

1. A test that lists the folder around its own by a path that does not begin with the worktree, `/proc/self/cwd/out`, keeps a wrong pass on Vitest 4 and Jest; the base refuses it. No look outside the worktree is recorded. Nobody writes that in a normal test.
2. The older gap of folder copies holds for more than `fs.cp`. A test that takes a tracked folder by `cp -r`, tar, a child process, a thread, a hard link, or a rename there and back, and then cleans up, keeps a wrong pass on the head and on the base alike. The same goes for a new file that is only seen through a link to a tracked folder.
3. After such a test was told as failed, the failure stays when the source is put back, with no new run. By hand it passes. Same on the base.

## Cost

20 edits with 8 worktrees, EPYC 9V45, 4 CPUs, steal 0 %. Medians of each round.

| | base | head | head / base | stable |
| --- | --- | --- | --- | --- |
| processor seconds of 20 edits | 14.07, 13.57, 13.85 | 13.55, 14.50, 14.88 | 1.05 | about 19.2 |
| an edit until its answer | 0.39 s | 0.39 s | 1.00 | 0.51 s |
| memory of all processes | 944, 956, 945 MiB | 950, 947, 936 MiB | 1.00 | about 1,790 MiB |
| seven more worktrees | 10.6, 10.0, 10.4 s | 10.0, 10.1, 12.95 s | 0.97 | |

Nothing is more than 10 % worse. One of the three head rounds took 13 s for the worktrees; the other two did not. The memory is the sum of all processes, not the daemon alone: my match for the daemon found nothing.

Ten daemon starts with 1,000 test files, 3 pairs by turns, EPYC 7763, 4 CPUs, steal 0 % ([53278597754](https://github.com/hearsay-tools/squeal/actions/runs/53278597754)). Medians of each pair.

| | base | head | head / base | stable |
| --- | --- | --- | --- | --- |
| processor seconds of one start, nothing changed | 5.13, 5.12, 4.91 | 1.37, 1.39, 1.39 | 0.27 | 4.80, 4.55, 4.49 |
| the same, one module changed while stopped | 5.80, 5.86, 5.55 | 2.01, 2.04, 2.04 | 0.35 | 4.74, 4.53, 4.46 |
| peak of RssAnon, all processes, nothing changed | 193, 192, 191 MiB | 128, 132, 128 MiB | 0.67 | 370, 368, 370 MiB |
| the same, one module changed | 191, 192, 191 MiB | 136, 135, 136 MiB | 0.71 | 357, 348, 350 MiB |
| first answer for one test, nothing changed | 0.89, 0.94, 0.85 s | 0.84, 0.87, 0.90 s | 0.99 | 2.3 s |
| all 1,000 current again, one module changed | 1.55, 1.61, 1.51 s | 1.51, 1.56, 1.57 s | 1.00 | 3.5 s |
| the start command | 0.19, 0.23, 0.17 s | 0.17, 0.23, 0.23 s | 1.19 | 0.50 s |

Only the start command has a ratio over 1.10. Both versions move between 0.17 and 0.23 s, and one pair makes the ratio, so this is no shown loss. Every first answer was right, 15 of 15 per version.

## Second look: step 1 of the repair, `b1af41a6a6`

Only the difference `6dbc3565c2..b1af41a6a6b9c3b661f24444f7022065617771d1`. **PASS for what it does. One expected list in a test must be extended, or the full CI is red.**

| Check | Result |
| --- | --- |
| The difference read; the bundles in all five plugins compared with the source | the same, byte for byte |
| The recorder alone, 20 forms of copies | each copy of a project folder ends `unshown`: sync, promise, callback, URL, through links, after `chdir`, `dereference`, an ignored source. A file copy and a copy of the run's own folder keep it |
| 14 scenes beside `1b24ba4f09` and stable on Vitest 5, Vitest 4 and Jest ([53280499983](https://github.com/hearsay-tools/squeal/actions/runs/53280499983)) | a copy that stays in the repository: no saved pass, and a changed or a new file is told as failed, on all three. A folder that only stays, and copies made file by file, keep the gain of 1424, also after a restart and in a new worktree. Copies that are cleaned up or lie in the temporary folder stay wrong as on beta.268, which is the plan |
| Lint, typecheck, build, and 66 test files on Node 26.13.0 and on Node 22.19.0 ([53281556429](https://github.com/hearsay-tools/squeal/actions/runs/53281556429)) | 0 errors, tree clean, 1,026 tests passed on each Node. Six files in `test/keys` had no tags in that checkout and ran again in the next row |
| `test/keys` with all tags on both Nodes ([53281965097](https://github.com/hearsay-tools/squeal/actions/runs/53281965097)) | 41 of 42 files pass on each Node, the key format and the new validity case with them. **One test fails on both:** `test/keys/validity/compare.test.ts:189` |

The failing test takes the recording of `stat` away and lists the cases that must notice. The new case `a folder from mkdtemp that stays, beside copies of a folder and of nothing` notices too, and is missing from the list. Repair: its name as the sixth line of that list, and one more `/^observe case "...": .* raise RECORDER_VERSION/` in the list of failures below it. The full repair `10c35341e4` has the same case and leaves the test as it is, so it needs the same lines.

The price: a `cpSync` with a `filter` that stays is not saved now. Its files are recorded one by one, so it was right on the head. On beta.268 it was not saved either.

## First look: the full repair, `10c35341e4`

For the next beta. No full review; only the same 14 scenes ([53282904189](https://github.com/hearsay-tools/squeal/actions/runs/53282904189)) on Vitest 5, Vitest 4 and Jest. **0 wrong passes on all three**, also for copies that are cleaned up or lie in the temporary folder, where beta.268 and stable are wrong. The pass of a test with a folder copy is saved again with one run, and comes back without a new run when the source is put back. A copy through a link that the test makes itself is still not saved, as before. The code of this commit is not read here, and its cost for large folders is not measured here.

## Not tested

- `git clone` or `git worktree add` from the worktree into the left folder: my scene has no `.git` in the run by hand, so it proves nothing.
- Packages that copy folders themselves, such as `fs-extra`; native addons and SQLite files in a left folder.
- Containers, pytest, tests on a remote machine.
- The memory of the daemon alone: only the sum of all processes was measured.
- Stable on macOS. Vitest 3; Vitest 4 was used in its place.
