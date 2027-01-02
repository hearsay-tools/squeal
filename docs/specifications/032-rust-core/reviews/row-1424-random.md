# 032-1424: leaving a randomly named folder

## Round 2

**PASS** `9451f1926610efa72691672fc3540c619eae6c0b`, against `de8260917c`. Blocking findings: 0. The first head of this round, `17b0fed164`, failed with one blocker. The author repaired it in `9451f19266` (two commits in the engine, none in the recorder). Round 1's three wrong passes are closed.

### The blocker of `17b0fed164`, repaired

A test makes a folder with `mkdtemp("out/t-")` in an ignored `out/` and leaves it. The pass was saved after one run. In a new worktree, which has no `out/`, or after `rm -rf out`, status still said pass, exit 0. By hand the test failed with ENOENT. The base ran it again and told the failure. Stable had the same wrong pass. Cause: `listing/scratch.rs` gave no input for a folder that may stay. Now the folder around it is one, only as there or not there.

### What ran

All results below are from GitHub. About 50 small scripts against the recorder alone, and the search for why a CI scene did not work, ran here. A scene is a fresh repository: start, `status --json --wait`, a change, status again, then the same test by hand with its runner. Runs of the test are counted.

| Check | Result |
| --- | --- |
| About 65 scenes on `17b0fed164`, base and stable, Vitest 5.0.3, 4.1.12 and Jest 30 ([53266214942](https://github.com/hearsay-tools/squeal/actions/runs/53266214942), [53267313446](https://github.com/hearsay-tools/squeal/actions/runs/53267313446)) | the blocker, and the notes below |
| The scenes of the repair, beside base and stable, same runners ([53268650029](https://github.com/hearsay-tools/squeal/actions/runs/53268650029)) | no blocker |
| CI results, `ci record`, `ci export` and `import` into a clone with its own home, Vitest 5 and 4 ([53270203672](https://github.com/hearsay-tools/squeal/actions/runs/53270203672)) | the repair, the base and stable say the same in all six scenes, see note 6 |
| `17b0fed164` merged into the line `f55fffc6a4` ([53266210900](https://github.com/hearsay-tools/squeal/actions/runs/53266210900)) | lint, typecheck, build clean. `test/runners/observe`, `test/keys` and `keep-rewritten`: 72 files, 1,075 tests on each of Node 26.13.0 and 22.19.0 |
| `9451f19266` merged into the same line ([53268654686](https://github.com/hearsay-tools/squeal/actions/runs/53268654686)) | 68 listing tests, 40 tests with real runs |
| Random test on the code of `17b0fed164`, `beside=true`, 28 steps, seeds 1 to 4 ([53265626581](https://github.com/hearsay-tools/squeal/actions/runs/53265626581)) and 5 to 8 ([53267291215](https://github.com/hearsay-tools/squeal/actions/runs/53267291215)) | clean |
| The author's checks of the repair (53268408475) | quick and keys on both Nodes green; all engine tests still running when this was written. Not mine, so no part of this verdict |

Mutants: seven in the recorder (`loose`, `met`, the real name of a look, links, the flag itself, Node's own `stat`, a `mkdir` of a folder that stands) and three in the engine (no flag needed, no proof that the folder stood, no input for the folder around) each made a test red. One more in the engine lived and changes nothing: `launch.there.is_none()` in the repair repeats what the flag already needs.

### What holds

- **The gain.** One run, exit 0, saved: `mkdtemp` and `randomUUID`, coverage on, threads, a setup file, an import from the folder, a retry. An edit that breaks the test is told, and the mended test is saved again. A new name in `out/` at each run costs no run.
- **Refused or told as failed, as on the base** (on `17b0fed164`; the recorder has not changed since)**:** a listing or a `stat` of the folder in the test, a hook, the top of the file, a setup file, a worker thread, a child process, by `chdir`, by a URL, by a link, by a second file in the same process (`isolate: false`), `glob`, `import.meta.glob`, `watch`, a rename of the parent, a name kept in a file by `writeFile`, a handle, a stream or a link, a snapshot, and a mocked `randomUUID`, `mkdtemp` or `Math.random`.
- **The folder around it.** Away, replaced by a file or by a broken link, several folders deep, two left folders, a tracked folder: the test runs again and the failure is told. Back again: the pass is there without a run. If the test makes the folder itself, the pass holds after one more run. Through a link: refused, as on the base.
- **A test that cleans up but that Squeal cannot verify** (`appendFile`) kept its pass without `out/` on the base and on stable. The repair closes that too.
- **Tests on another machine** (an `ssh` of the scene's own, as in the random test; Vitest 5 and 4). In seven scenes the repair and the base give the same answer. If a result was saved here and a second worktree uses the machine, the repair takes it over only where `out/` stands. By hand in that worktree the test passes.

### Notes, none blocks

Each is a wrong pass on `9451f19266` and on stable, and refused on the base, unless it says more.

1. **`node_modules`.** A test that keeps the name in `node_modules/.cache`, or lists its folder through a link in `node_modules`. Without a left folder, the first is a wrong pass on the base too. NOTES.md names both. Branch `probe/review2-1424-fixed` (`e35645883c`) closes them with a few lines in `fs.cjs` and `recorder.cjs`, and the gain stays. For after the release.
2. **`node:sqlite`, a listing in `globalSetup` or in the Vitest config.** NOTES.md names `sqlite` and the runner's own process. A count in `sqlite` without a left folder is a wrong pass on the base too.
3. **`vmThreads`:** a `stat` of `out` is not seen, on the base as well.
4. **`out/` made read-only after the pass.** No key holds a mode. A test that cleans up has the same on the base.
5. **Two test files, one leaves folders and the other counts them.** Each answer is right for the disk that it names, and the second has the listing as an input, so it should run again when a name comes (not tried). By hand, both together, the second can fail. The base never saves the first one.
6. **CI results, the same on all three, so not of this change.** An imported pass of such a test is believed in a clone without `out/`, and still after `rm -rf out`. By hand: ENOENT. A test that cleans up has it too. The key of an export does not have the folder. Where `out/` stands, or the test makes it, the answer is right. For a row of its own. (An import before the first start is not used, and the test runs. My first CI scenes did that and showed nothing.)

### Not tested

macOS. Jest on another machine: no run started in my scene, on any version, so it says nothing. CI results with Jest. Containers. An addon that gets at the disk past `fs`. Interleavings beyond the random test. The random test ran before the repair, not after it. No benchmark.

## Round 1

**FAIL `039cbaaa7bf2f8f2af24de644b6200fbac2750b8` against `55c0a145b1`. Three proven blockers (032 D15).** In each, the candidate and stable 0.1.812 saved a pass. The next plain Vitest run failed. The Rust base reported failure instead of a pass.

### Checks

- `GIT_NO_REPLACE_OBJECTS=1 git rev-parse HEAD` matched. Squawk installed with `pnpm install --frozen-lockfile`. `pnpm run lint`: 24 warnings, 2 infos. `pnpm run typecheck`, `pnpm run build`, `cargo build --locked -p squeal-cli`: succeeded. `git status --short`: empty. `squeal status --wait 60000` on the changed paths: no verdict, daemon stopped as requested. Ran targeted tests directly.
- GitHub [random hunt](https://github.com/hearsay-tools/squeal/actions/runs/53250578932) on the head, `beside=true`: `HUNT CLEAN` for seeds 1 to 4, 28 steps each, 113/102/91/104 git status calls beside a writer. Private material passed. No full CI result or benchmark for this head.
- Local merge into `4b2e1f1c8e` (tree `9bf8152a9c`): `cargo test --locked -p squeal-engine --lib listing::scratch::tests`: 22 passed, including missing `unshown` and empty `temporary`. `--test assembly -- --ignored` filtered to `scratch::stays` and the four changed cases: 7 passed on Node 26.13.0. `pnpm exec vitest run test/runners/observe test/keys test/code/gate/keep-rewritten.test.ts` (3 workers, setup temp root redirected): 72 files, 1,009 passed, 2 expected failures on **each** of Node 26.13.0 and 22.19.0.
- Mutation on the head, via a Vitest transform: set `unshown` on any nonempty `temporary`. `unshown.test.ts`: 23 failed, 9 passed, “expected true to be undefined”.

### Blockers and fixes

Linux, Node 26.13.0, Vitest 5.0.3. Fresh repository with ignored `out/` containing one file. `baseline.onStart` was `lookup-then-run-missing`, coverage off. Run `start`, `status --json --wait 4500 a.test.mjs`, `stop`, then `vitest run` on the same files. In all three: exit 0, `current/pass`, then exit 1 by hand. Base status exited 1. Common test body:

```js
const d = fs.mkdtempSync('out/t-');
fs.writeFileSync(d + '/f', 'x');
fs.readFileSync(d + '/f');
if (fs.existsSync(d + '/missing')) throw Error('bad');
```

1. **Root listing.** Append a check that `fs.readdirSync('.', {recursive:true}).filter(x => /^out\/t-[^/]+$/.test(x)).length` is at most one. The second run counts two. Also reproduced with `mkdtempSync('t-')`, ignored `t-*/` and a plain root listing. `src/runners/observe/inputs.ts:101-105,242-244` drops recursion at the root and trusts the root listing, whose key omits ignored entries. Withhold the flag for either unkeyed view.
2. **Saved name.** Before the body, read `const prev = fs.existsSync('out/latest') ? fs.readlinkSync('out/latest') : null`. After it, if absent, `fs.symlinkSync(d.slice(4), 'out/latest')`; otherwise fail if `fs.existsSync('out/' + prev)`. `fs.cjs:561-566` and `recorder.cjs:824` check existing directories, not a new link. Refuse the exception when a link can carry the name into the next run.
3. **Fixed parent.** Start with `out/deep/old`. Prepend `fs.mkdirSync('out/deep/new', {mode:0o700})` and use `out/deep/new/t-`. The next run fails with `EEXIST`, also with `await fs.promises.mkdir` and the same options. `recorder.cjs:791` cannot infer creation from `undefined` with an options object. `rust/crates/squeal-engine/src/listing/scratch.rs:301-308` treats missing `made` as evidence that the parent was not made. Require positive evidence that a written fixed parent stood before the run.

### Other evidence and limits

- Proven, nonblocking: `fs.statSync('out').nlink > 3` detects the second directory here (`fs.cjs:121,510-514`). A name written to `../latest.txt` also fooled the head (`recorder.cjs:248-257`, outside the project). Base failed both, stable passed both. Refuse unproved directory metadata and name transfers. A read and write of `out/latest.txt` did not fool the head.
- Vitest caught or declined to save counts through a helper package, setup and `beforeAll`, prior listings, a shared parent with another test file, recursive reads below root, open `Dir`, promise reads, copy, rename, a worker and glob on Node 24.22.1 and 26.13.0. Watch and statfs gave no verdict. Realpath and genuine UUID passed again by hand. Fixed names and mocked UUID and Math.random failed on reuse. Source and test edits gave status exits 0, 1, 0, 1 at revisions 0 through 3.
- Jest 30 did not save false passes for prior listings, `beforeAll` or mocked UUID. node:test did in all three, **also on base and stable**. It reports loads, not these reads. Not tested: macOS, remote execution, native addons or all possible interleavings. Recheck the three blockers against a fresh hand run before accepting the repair.
