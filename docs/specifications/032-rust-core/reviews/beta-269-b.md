# beta.269, part b: the shared TypeScript, the random test and the cost

Head `1b24ba4f09f25216b9cbd382683503026ec7760a`, base `1d12f53e0c415cae38bbedbb648e54ade37375d2`. In work, no verdict yet.

## Runs

| Run | Result |
| --- | --- |
| Random test, seeds 129 to 136, 28 steps, `groups=true` ([53277315874](https://github.com/hearsay-tools/squeal/actions/runs/53277315874)) | raw logs: 8 of 8 `HUNT CLEAN`, each with 28 steps done |
| The same seeds, `lists=true`, `shadow=true` ([53277318411](https://github.com/hearsay-tools/squeal/actions/runs/53277318411)) | raw logs: 8 of 8 `HUNT CLEAN` |
| `pnpm run build` into empty `dist` folders, each file compared with the committed one ([53277640698](https://github.com/hearsay-tools/squeal/actions/runs/53277640698), job `bundles`) | every file that the build writes is the same, byte for byte. The job is red by my own check: it also emptied `plugins/codex/dist`, which the build does not write and this range does not change |
