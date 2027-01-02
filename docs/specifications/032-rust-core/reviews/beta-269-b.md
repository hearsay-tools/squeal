# beta.269, part b: the shared TypeScript, the random test and the cost

Head `1b24ba4f09f25216b9cbd382683503026ec7760a`, base `1d12f53e0c415cae38bbedbb648e54ade37375d2`. **FAIL so far: one blocker.** The rest of the list goes on.

## Runs

| Run | Result |
| --- | --- |
| Random test, seeds 129 to 136, 28 steps, `groups=true` ([53277315874](https://github.com/hearsay-tools/squeal/actions/runs/53277315874)) | raw logs: 8 of 8 `HUNT CLEAN`, each with 28 steps done |
| The same seeds, `lists=true`, `shadow=true` ([53277318411](https://github.com/hearsay-tools/squeal/actions/runs/53277318411)) | raw logs: 8 of 8 `HUNT CLEAN` |
| `pnpm run build` into empty `dist` folders, each file compared with the committed one ([53277640698](https://github.com/hearsay-tools/squeal/actions/runs/53277640698), job `bundles`) | every file that the build writes is the same, byte for byte. The job is red by my own check: it also emptied `plugins/codex/dist`, which the build does not write and this range does not change |
| 32 scenes beside the base and stable, each answer compared with the same test run by hand on a copy of the same content ([53277640698](https://github.com/hearsay-tools/squeal/actions/runs/53277640698)): Vitest 5.0.3, Vitest 4.1.10, Jest 30.2.0, node:test, Node 26.13.0 | the blocker below, on Vitest 5, Vitest 4 and Jest; note 1. node:test gives the same answers on all three versions, as its reads key nothing. In this round the scenes shared hard links of `node_modules`, so some runs on both sides got no result; no pass can come from that |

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
