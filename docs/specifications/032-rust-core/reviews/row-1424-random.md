# 032-1424: leaving a randomly named folder

**FAIL `039cbaaa7bf2f8f2af24de644b6200fbac2750b8` against `55c0a145b1`. Three proven blockers (032 D15).** In each, the candidate and stable 0.1.812 saved a pass. The next plain Vitest run failed. The Rust base reported failure instead of a pass.

## Checks

- `GIT_NO_REPLACE_OBJECTS=1 git rev-parse HEAD` matched. Squawk installed with `pnpm install --frozen-lockfile`. `pnpm run lint`: 24 warnings, 2 infos. `pnpm run typecheck`, `pnpm run build`, `cargo build --locked -p squeal-cli`: succeeded. `git status --short`: empty. `squeal status --wait 60000` on the changed paths: no verdict, daemon stopped as requested. Ran targeted tests directly.
- GitHub [random hunt](https://github.com/hearsay-tools/squeal/actions/runs/53250578932) on the head, `beside=true`: `HUNT CLEAN` for seeds 1 to 4, 28 steps each, 113/102/91/104 git status calls beside a writer. Private material passed. No full CI result or benchmark for this head.
- Local merge into `4b2e1f1c8e` (tree `9bf8152a9c`): `cargo test --locked -p squeal-engine --lib listing::scratch::tests`: 22 passed, including missing `unshown` and empty `temporary`. `--test assembly -- --ignored` filtered to `scratch::stays` and the four changed cases: 7 passed on Node 26.13.0. `pnpm exec vitest run test/runners/observe test/keys test/code/gate/keep-rewritten.test.ts` (3 workers, setup temp root redirected): 72 files, 1,009 passed, 2 expected failures on **each** of Node 26.13.0 and 22.19.0.
- Mutation on the head, via a Vitest transform: set `unshown` on any nonempty `temporary`. `unshown.test.ts`: 23 failed, 9 passed, “expected true to be undefined”.

## Blockers and fixes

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

## Other evidence and limits

- Proven, nonblocking: `fs.statSync('out').nlink > 3` detects the second directory here (`fs.cjs:121,510-514`). A name written to `../latest.txt` also fooled the head (`recorder.cjs:248-257`, outside the project). Base failed both, stable passed both. Refuse unproved directory metadata and name transfers. A read and write of `out/latest.txt` did not fool the head.
- Vitest caught or declined to save counts through a helper package, setup and `beforeAll`, prior listings, a shared parent with another test file, recursive reads below root, open `Dir`, promise reads, copy, rename, a worker and glob on Node 24.22.1 and 26.13.0. Watch and statfs gave no verdict. Realpath and genuine UUID passed again by hand. Fixed names and mocked UUID and Math.random failed on reuse. Source and test edits gave status exits 0, 1, 0, 1 at revisions 0 through 3.
- Jest 30 did not save false passes for prior listings, `beforeAll` or mocked UUID. node:test did in all three, **also on base and stable**. It reports loads, not these reads. Not tested: macOS, remote execution, native addons or all possible interleavings. Recheck the three blockers against a fresh hand run before accepting the repair.
