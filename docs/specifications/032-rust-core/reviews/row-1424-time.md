# 032-1424, second half: a temporary folder whose name holds the time

## Round 2

**PASS** `706f5a901f1c4fa386932ab86bea690490d8bfb5`, against `1b24ba4f09`. Only the repair was reviewed: `b22b772572..706f5a901f` without the merged line.

In Jest the bound is the start of the test file now, told by `observe-runtime.cjs`. Elsewhere it is the last call before the first one for the file, and no name from the time counts once the process or thread has worked for another file. A whole second counts never.

### What ran

| Check | Result |
| --- | --- |
| Blockers 1 to 3 ([53280116541](https://github.com/hearsay-tools/squeal/actions/runs/53280116541)): Vitest 5, Vitest 4, Jest | each a wrong pass on `b22b772572`; none on the head or the base |
| The gain, same run | one run, exit 0, in each of its scenes: the time taken in the test, at the top of the file, before a `require`, in a hook, with callbacks, promises, coverage, threads, fake timers, two files. The base, asked for a few of them, needs three runs and says unknown. Not with a fresh stamp from Jest's `globalSetup` or a `mkdir` with a mode, as on the base |
| The folder around it, same run: gone, a new worktree, several deep, a file in its place | the test runs again and the failure is told |
| 32 new scenes on head, base and stable, same run; 8 late ones for Vitest ([53281115266](https://github.com/hearsay-tools/squeal/actions/runs/53281115266)) | the third limit below |
| `test/runners/observe` and `test/keys` ([53280120798](https://github.com/hearsay-tools/squeal/actions/runs/53280120798)) | Node 22.19.0: 1,127 passed, 2 expected failures. Node 26.13.0: 1,126 passed, 1 failed, see "One red test" |
| That test again, three times, and mutants ([53281654545](https://github.com/hearsay-tools/squeal/actions/runs/53281654545)) | the test green three times; each of eight mutants red, without one 694 passed |
| Random test, `beside=true`, 28 steps, seeds 95 to 98 ([53280961157](https://github.com/hearsay-tools/squeal/actions/runs/53280961157)) | clean |

The mutants, with the tests that they make red: no lower bound (15), whole seconds allowed (1), no start of the file from Jest in the recorder (4) or in its runtime (2), a second file of a worker allowed (2), no last call before the file (1), no reset (1), the search for the topmost new folder broken (16). The proof that the `mkdir` made the folder was tried in round 1.

Refused on the head, with a stamp that the next run has again: one from a child process (`sh` and Node), a worker thread, a timer, a clock set to a stored time, a file read by `process.loadEnvFile`, an event of Jest's environment, and a property on a core module that Jest's files share.

### The third limit, accepted by the coordinator

**A tool outside the test keeps the stamp and hands it over while the file runs.** The base refuses these; stable 0.1.812 has the same wrong pass.

- **Jest's transform cache**, on by default. A transform writes `Date.now()` into the code, in the test or in a module that it loads. The transform runs after the file started, so the time counts as the file's own, and the next run gets the same text from the cache. A transform whose cache key changes with the stamp should not be hit (read, not run).
- **A Vitest plugin** that keeps a stamp of its own and serves it as a module, if the test imports that after its first `fs` call. With a static import it is refused, and so is a transform with Vitest's `fsModuleCache`.

Accepted on 2 January 2027: such a test fails for its owner from the second run on. Also still wrong, as accepted in round 1: `node:sqlite` (now also through a Jest environment) and a server of `globalSetup`. `vmThreads`, two files of which one counts the folders, and a listing in Jest's `globalSetup` are as in round 1.

For after stable: I tried to refuse every time that lies within a transform, from its first to its last millisecond (`probe/review3-1424-span`). It closes the three Jest scenes and costs the gain in 22 of 24 scenes with the time at the top of the file or before a `require`, probably as a transform ends or begins in the same millisecond. So not that. Better: refuse a time whose 13 digits stand in the transformed text of a module that the file loaded, looked up only when a folder has such a name. Not tried. It does not help with a Vitest plugin, which runs in another process.

### One red test, not of this change

`test/keys/validity/compare.test.ts`, "passes a summary-only change and lists the wording", was red once on Node 26.13.0. It compares two runs of one recorder, and the case "directories that mkdir made new, found, or could not make" has two `mkdir` of `g/h` at once. Now and then neither is told as made. Run alone here on Node 26.13.0: 30 of 1,029 runs on the base, 23 of 1,023 on the head. So the test can be red in about one of twenty runs, with or without this change. The case is of 032-1329; it needs the two calls in a row, or a comparison without them.

### Not tested in round 2

macOS, containers, CI results with such names, another machine, node:test, Vitest browser mode, the scenes on Node 22.19.0, a benchmark. The engine tests: they are in the author's run 53278792018, whose engine job had not ended at 11:11 Warsaw; this verdict does not cover it.

## Round 1

**FAIL** `b22b772572c99a0346518d30d4695fb507a4b1ec`, against `0ea2f8a781`. Blocking findings: 3. In each the head saves a pass, the same test then fails by hand, and the base does not save it. Stable 0.1.812 has all three. The product code is that of `51d0110f65`, where the scenes ran; the commit between them changes one test case.

### Blockers

All are in `src/runners/observe/recorder.cjs`, `isTimed`: a time between `began` and now is taken for one that no later run has.

1. **A rounded time.** `"out/t-" + Math.floor(Date.now() / 60000) * 60000`, or `new Date().setSeconds(0, 0)`, made with `mkdir`. If the minute begins between the start of the worker and the `mkdir`, the rounded time is in that window. A second run in the same minute meets the folder (`EEXIST`). Vitest 5, Vitest 4, Jest. The scene steers the clock: an edit at second 57 and a test that waits 4 s. Without that the window was 109 to 158 ms in a tiny test, so about 1 run in 400 for a minute, far fewer for an hour or a day, and the pass is wrong only until the minute (hour, day) is over. Fix: a time that is a whole second does not count (`4b778ee4a1`).
2. **Jest, `globalSetup`.** It writes `out/stamp` with `Date.now()` if it is missing, and puts its text in `process.env`. The test makes `out/t-<stamp>`. Jest runs `globalSetup` in the process of the tests, so the stamp is later than `began`, and the row of the test has no read of `out/stamp`. Wrong each time. Vitest refuses it, as its setup runs in another process.
3. **Two test files in one process and one batch.** Both use one stamp, which the first reads or makes: in a shared module, in `globalThis` or in `process.env` with `isolate: false` (Vitest 5 and 4, forks and threads), or in a module that is Jest's `testEnvironment`. The second file gets a saved pass. Wrong each time that both ran in one process.

### What ran

A scene is a fresh repository: start, `status --json --wait`, a change, status again, then the same test by hand with its runner, twice. Node 26.13.0, Linux, Jest 30.

| Check | Result |
| --- | --- |
| About 80 scenes on head, base and stable: Vitest 5, Vitest 4, Jest ([53274055317](https://github.com/hearsay-tools/squeal/actions/runs/53274055317)) | blockers 1 and 2 |
| Two files in one batch, on head and base, the author's second bound and mine ([53277171736](https://github.com/hearsay-tools/squeal/actions/runs/53277171736)) | blocker 3 on the head; none with either bound |
| Trials of bounds ([53275012064](https://github.com/hearsay-tools/squeal/actions/runs/53275012064), [53275893961](https://github.com/hearsay-tools/squeal/actions/runs/53275893961), [53276267081](https://github.com/hearsay-tools/squeal/actions/runs/53276267081), [53276727044](https://github.com/hearsay-tools/squeal/actions/runs/53276727044)) | see "The repair". The last three are red by one test, see there |
| `test/runners/observe` and `test/keys` on `b22b772572` ([53274565136](https://github.com/hearsay-tools/squeal/actions/runs/53274565136)) | 72 files, 1,114 passed, 2 expected failures on each of Node 26.13.0 and 22.19.0; the build leaves the tree clean |
| Random test, `beside=true`, 28 steps, seeds 91 to 94, code of `51d0110f65` ([53274061578](https://github.com/hearsay-tools/squeal/actions/runs/53274061578)) | clean |
| Lint, typecheck, build of `51d0110f65`, here | no error; 55 warnings, 2 infos; tree clean |
| The author's checks on `eafb0c8058` (53272257059) | red: an old expectation in `scratch::stays` and `key-format`, both mended since. The quick part on `51d0110f65` (53273442988) is green. All engine tests were not repeated on this head |

[53275493103](https://github.com/hearsay-tools/squeal/actions/runs/53275493103) was meant for two files as well, and proves nothing on that: the engine runs the file that `status` asks for alone first. Only 53277171736 puts both in one batch.

Mutants, here, on the recorder: without the lower bound two tests are red, without the proof that the `mkdir` made the folder one. Also red: no upper bound, no `timedPart`, the name of any call instead of `mkdir`. Three lived on `51d0110f65` (the reset of a warm Jest worker, the name test in `timedPart`, a folder that the test changed before). With the author's newer tests, tried on `4b778ee4a1`, each is red.

### What holds

- **The gain.** One run, exit 0, saved, on all three runners: `mkdir` plain, recursive, by callback and by promise, several folders at once, fake timers that start now, an edit that breaks the test and one that mends it. Coverage and threads on Vitest. The base needs three runs and says unknown.
- **The folder around it.** Missing in a new worktree, removed, replaced by a file, three folders deep with the last, the middle or all gone, two left folders, a tracked folder: the test runs again and the failure is told. Back again: the pass is there without a run. If the test makes the folder itself, the pass holds after one more run.
- **Refused or told as failed:** the process number, a worker's number, a fixed number of 13 digits, a mocked or set back clock, seconds, base 36, `hrtime`, `performance.timeOrigin`, `mkdir` with a mode and without `recursive`, a stamp that the test or a setup file keeps in a file, one from Vitest's `globalSetup` or config, one that another file of the run wrote, a warm Jest worker over two runs, Vitest workers over two runs with `isolate: false`.
- Two files that make the same name in one millisecond, and a retry in the same worker: the pass agrees with the hand run.

### The repair

The author proposes as second bound: later than the last `fs` call of the process that was not made for this test file. It closed blockers 2 and 3 in every scene, also with a child process, `node:sqlite` or a `globalTeardown` in Jest's setup, a custom Vitest environment, and a value from the environment of the run. Two things speak for a small change:

- In Jest it takes the gain from `const T = Date.now()` at the top of the file (2 of 3 scenes) and before a `require()`, as Jest's own `fs` calls in between count for no file.
- A value that the first file makes after its last `fs` call passes it. Shown with the recorder alone, not as a full wrong pass.

Tried as `probe/review3-1424-start` (`8cf02fadd9`): in Jest the bound is the start of the test file, told by `observe-runtime.cjs` where it sets its mark. In Vitest it is the author's, and no such name counts once the process or thread worked for another file. Blockers 1 to 3 are closed, and the gain is there after one run in every scene of Jest and of default Vitest 5. Lost: a fresh stamp from Jest's `globalSetup` (as on the base), and with `isolate: false` a later file of a batch can need a second run. On Vitest 4 only the scenes with two files ran with it.

For the next round: these three repairs, a test for each at the recorder, one real run each for 2 and 3, and the bundles. The test "not with the time of an earlier run of the same process" has to wait one millisecond after its reset, or a strict bound makes it red, as in my three trials. Then run the scenes of the blockers, the gain, observe and keys on both Nodes, and four seeds.

### Limits, accepted by the coordinator

Accepted on 2 January 2027 as rare and equal to stable. They go into NOTES.md and the release notes. No bound closes these. For a name with the time each is a wrong pass that the base refuses.

- **`node:sqlite`:** the test itself keeps its stamp there. NOTES.md names `node:sqlite` as unseen.
- **A server that `globalSetup` starts** keeps the stamp, and the test asks for it over HTTP. NOTES.md does not name it. With a `mkdtemp` folder and a server that counts the folders, the base has the wrong pass too (53276727044).

### Notes, none blocks

- `vmThreads`: a shared stamp, and a stamp from an earlier run, give a wrong pass on head, base and stable.
- Two files, one leaves folders and the other counts them: note 5 of the first half, now also for names with the time. The base refuses these.
- A listing in Jest's `globalSetup`: a wrong pass on head, base and stable. NOTES.md names it.

### Not tested

macOS. Containers. CI results with such names. Jest on another machine; Vitest 5 there in three scenes only. node:test without a process for each file (it reports loads only, so the rule does not apply; read, not run). The system clock itself set back. Vitest browser mode. The scenes on Node 22.19.0. The random test on the repairs. No benchmark.
