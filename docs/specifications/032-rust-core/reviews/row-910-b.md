# FAIL 032-910 at 48c537b2cf9ae41baf832dd846bea61fd5c15cf7

B1: a failed exclusive create hides an outside entry and saves a wrong pass. B2: two writers ran 33 times each without a verdict. Both block. Reviewed `3d9668d942..48c537b2cf`, with `fd5c449e0c` as the original base.

Not tested: `ci record`/`ci select`, a second attempt at the interrupted stable upgrade below, full CI, packaging, the standard benchmark, remote runners, macOS, pytest or deep recursive changes. The coordinator ended the pass after B2. No claim about every interleaving or the exact cause of the retry loop.

## B1. An attempted write is not evidence that the test made the entry

`src/runners/observe/fs.cjs:103,295,298` records the write before calling the original. `src/runners/observe/inputs.ts:108,120,122` removes that name from **every** answer, then inserts only what stands there at the end. `rust/crates/squeal-engine/src/assembly/run/flight.rs` (`saw_them`) consequently accepts a listing the test did not see. The collision exception in `listing/NOTES.md:252` concerns a name the run wrote. Here the run wrote nothing in the project.

Reproduce in a Git repository with Node 26.13.0, Vitest 5.0.3, `v/*.test.mjs` as include, `observe.runtimeInputs: true`, `baseline.onStart: "lookup-only"`, coverage and complexity disabled, `tmp-*` ignored and tracked `data/one`. One Vitest body, using `node:fs`:

```js
enter(); // wait for the other process to acknowledge
const seen = fs.readdirSync('data').includes('tmp-x');
if (seen) {
  try {
    fs.writeFileSync('data/tmp-x', 'own', {flag: 'wx'});
    throw Error('unexpected creation');
  } catch (e) {
    if (e.code !== 'EEXIST') throw e;
  }
}
leave(); // wait for removal
if (!seen) throw Error('absent');
```

I used request and acknowledgement files outside the worktree. On every `enter` a separate Python process creates `data/tmp-x` before acknowledging, on `leave` it unlinks it before acknowledging. Run `squeal start`, `squeal run --all --wait 35000`. Then have Python acknowledge both signals without touching the project. Repeat the checkpoint, stop and start, inspect `status --json`, stop, run plain `vitest run`. The listing starts and ends without the entry. No test edit or gate change.

| Build | First / second checkpoint exit | Test bodies before / after restart | After restart | Plain |
| --- | --- | --- | --- | --- |
| Base | 3 / 3 | 3 / 4 | fail | fail |
| Round one | 3 / 3 | 3 / 4 | fail | fail |
| Round two | 0 / 0 | 2 / 2 | **pass** | fail |
| Stable 0.1.812 | 0 / 0 | 1 / 1 | pass | fail |

Both round-two bodies logged `seen=true, EEXIST`. Plain logged `seen=false`. The same false pass occurred in Vitest and Jest at the root and in `data` with a failed create, a successful but no-op `mkdirSync(existingDirectory,{recursive:true})`, or a real write and unlink immediately before or after the outside appearance. With no attempted write, both observed runners refused the outside entry three times and failed after restart. A successful call alone would not fix the no-op case. Require evidence that the run produced the particular change it discounts; keep the refusal when ownership is uncertain. Retest against the no-write and genuine scratch controls.

## B2. A two-file checkpoint does not settle

Same setup, default Vitest workers, no external process or edits. In `v/w0.test.mjs` and `v/w1.test.mjs` use distinct `n` (`tmp-v-w0`, `tmp-v-w1`):

```js
const a = fs.readdirSync('.');
fs.writeFileSync(n, '1');
await new Promise(r => setTimeout(r, 180));
const listed = fs.readdirSync('.');
fs.unlinkSync(n);
// Log start and end times and listed names outside the worktree.
if (!a.includes('package.json')) throw Error('missing');
```

Plain Vitest passed. `squeal start`, then `squeal run --all --wait 30000` twice. Round two returned 3 twice on the **same checkpoint**, still running. At the two deadlines each file had completed 17 then 33 bodies. Both snapshots had 0 current, 2 unknown. The first pair overlapped and one saw both names. Subsequent completed bodies alternated, yet `w0` kept seeing both names. Base and stable each ran each file once, saved both and returned 0 twice.

`Flight::crowded` (`assembly/run/flight.rs:196`) only classifies a multi-file tier. `squeal-scheduler/src/runs.rs:236` and `queue.rs:230` set and carry the separation on individual entries. Test the invariant across successive keys and concurrent runs: a refused writer must get an uncontested retry, and repeated scratch movement must not restart the refusal budget indefinitely. Do not waive proof of what another file saw. Add this wall-clock fixture alongside the shorter `own_entries` case and assert both the verdict and a quiet repeat.

**Larger group.** Separate repositories per runner. Three writers and ten other readers each listed `.` three times with a 20 ms pause per turn. Writers made distinct ignored entries 25 ms before listing and removed them after the pause. A fourteenth file listed nothing. Another process changed files inside `.git`, `coverage` and `.cache` throughout. All three plain runners passed. Counts below are completed bodies in order, not scheduler decisions. Base and stable: every file once, all current, no additional executions on a repeat checkpoint or restart.

| Round two | Writers 0–2 | Readers 3–12 | Control | Current |
| --- | --- | --- | ---: | ---: |
| Vitest | 3 3 3 | 2 2 2 2 2 2 2 2 2 2 | 1 | 14/14 |
| Jest | 5 3 4 | 7 8 9 9 7 8 8 7 8 8 | 1 | 12/14 |
| node:test | 1 1 1 | 1 1 1 1 1 1 1 1 1 1 | 1 | 14/14 |

An unchanged checkpoint added no bodies. Restart added none for Vitest or node:test. Jest had 92 bodies before restart, 136 cumulative after it: writers `11 9 8`, readers `11 10 11 13 12 9 11 8 10 12`, control `1`. One writer still unknown. No extra executions for the nonreader; not a CPU-cost measurement.

## Other comparisons

- Eleven separate files per runner used sync, callback, promise, `withFileTypes`, `globSync` with and without `cwd`, `./data/..`, a link to `.`, Node child, `ls` child and `opendir`. An ignored root name disappeared, stayed absent through restart, then returned. Nine Vitest and nine Jest readers correctly failed on removal and passed on return, also in a linked worktree. Original base kept passes. The two link readers had no result on both Rust builds. The shell child and node:test did not observe the removal on either Rust build.
- A separate 45-file run added removal and restoration, rename and restoration, two different answers, and a temporary file-to-directory swap. Plain runners passed with the outside changes and failed without. Round two refused 28 files; after restart without the changes, 26 failed and the two links remained unknown. The 15 node:test and two shell cases retained passes. Original base refused only the two links, stable none.
- Nine-file upgrade fixtures: root, subfolder and nonreader for each runner. With or without removing the ignored root name while stopped, beta.134 → head ran each Vitest and Jest root twice, their other files once, node:test zero. Back to beta ran each Vitest and Jest file once. Returning to head ran none. After removal both observed root tests failed throughout the three transitions; node:test retained its old pass as above.
- Stable → head → stable → head unchanged ran 11, 2 and 9 bodies respectively: all nine plus two root confirmations, only Vitest and Jest roots, then all nine. With removal the first head checkpoint returned `Invalid` while seven were pending; I stopped it before settlement. Stable then reported both observed root failures, and the final head ran all nine and reported all three root failures, matching plain runners.

## Verification

`squeal status --wait 60000` for this Markdown file exited 3: remote dormant, tests not listed. Git replacement objects disabled. Verified each source commit and tree, `pnpm install --frozen-lockfile`, `pnpm run build`, `cargo build --locked -p squeal-cli`. Saved independent rebuilt bundles, restored generated files and verified clean trees. Generated drift: 16 paths on head, 11 on each Rust control. Used each build's own `SQUEAL_RUNNER_HOST`. Live SHA-256 from `/proc/<daemon pid>/exe`; stable runs Node, also identified by its daemon command and CLI hash.

| Build | Live executable SHA-256 | Runner CLI SHA-256 |
| --- | --- | --- |
| Round two | `5abd09fe52c36892b09885eae4e95c13b95e36adb39d2e4ea7fe235234190370` | `176f9ccfd3322a4146d56737d6a445fd30e77bef420fe05b19027095c6eb8845` |
| Round one | `23495b5feee317141adb6fd02bbb8c62e4e66be4e8fa8c31288f39357ec9db9c` | `fb135114c119966de62177d083e5a845e7bbc5768a31c625134b69bd4444074e` |
| Base | `0d6a201c1e28465c2942a663b32ef93e406df8390d120d5021f96ef6af348f75` | `473409d8e3de7b37f4fef4b7c981b82840c3097f194765c42d46adef11d0faeb` |
| beta.134 | `e43933fdb1f29346e363d064926ea0ef72dfd3bb7ffe8dfc348c70f58dd9f258` | `0c7be51bbdc4d6f4f777c3f2ccb629271d8a7bf10a55a6493c6b61db9f560cb5` |
| Stable | `0adde40d1b7dfa57c8bc83cbc319758c3ec6ebba21363bb2fa752ea6b267ad1b` | `a5922d525ecf968eb4dae2c34046779412aaec7badf22dfe9eab51bc83dadbb5` |

`pnpm run lint` and `typecheck`, `cargo fmt --check` and CLI clippy with warnings denied exited 0. `pnpm exec vitest run` on `keep-rewritten`, `recorder`, `shown`, `ci-evidence`: 18 passed each on Node 26.13.0 and 22.19.0. `cargo test --locked -p squeal-ci versions` passed. A shared target picked up a scheduler without `Crowded`; on a fresh target `apart` passed 3, assembly `own_entries` 6 and `listings` 12 using the rebuilt bundle. Plain comparisons: `vitest run`, Jest 30.2.0 `--runInBand` with `transform: {}`, and `node --test` on Node 26.13.0. All checkpoints were confined to disposable fixtures.

Older issue, row 931: replacing a file permanently with a same-named directory across restart retained the `withFileTypes` pass on base, head and stable; direct runs failed.
