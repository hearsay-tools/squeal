FAIL 9411fc268d00743ee5a91450e675f1307cb2c720 — two proven blockers

Five commits from `3d9668d942574b80653300e12fd05aa82b81e770` (round one). Both round-two reproductions are fixed. Two other changes to ordinary root files can still turn a failing test into a current pass.

## Verification

- Linux, Git fixtures, Node 26.13.0, Vitest 5.0.3 and Jest 30.2.0. Separate `cargo build --locked -p squeal-cli` targets and each build's own runner and CI bundles. Live `/proc/<daemon pid>/exe` SHA-256 matched head `00eb417bb7a32bc95f4b963a1a3438926b8ac29ed7efffff509928616939c3aa`, base `22463fbf8d847c8ae09d04a8e95e808baa947c170d138a770bc5f47e6c5f2d4c` and stable 0.1.812 Node `0adde40d1b7dfa57c8bc83cbc319758c3ec6ebba21363bb2fa752ea6b267ad1b` (stable CLI `a5922d525ecf968eb4dae2c34046779412aaec7badf22dfe9eab51bc83dadbb5` verified from its command line).
- `pnpm install --frozen-lockfile`, `pnpm run lint`, `pnpm run typecheck`, `pnpm run build`, `cargo fmt --check` and `cargo clippy --locked -p squeal-cli -- -D warnings` exited 0; build changed 21 generated files on head versus 11 on base. Saved rebuilt bundles, restored generated files and checked clean sources.
- `pnpm exec vitest run test/code/gate/keep-rewritten.test.ts test/runners/observe/recorder.test.ts test/runners/vitest/ci-evidence.test.ts`: 13 passed each on Node 26.13.0 and 22.19.0. `cargo test --locked` passed: `-p squeal-ci versions` (3), `-p squeal-ci ci::record::tops::` (2), `-p squeal-scheduler --test names` (4), `-p squeal-engine --test assembly root_names:: -- --ignored --test-threads=1` (4).
- Unverified: `gh run list --commit` returned `[]`; `squeal checks` listed zero files; `squeal status --wait 60000` on the review file and a 3 s retry both exited 3 (remote dormant, selection unknown). No full repository suite, standard benchmark, macOS, remote execution, release packaging or exhaustive interleavings.

## Reproduction common to both blockers

Use one test in a Git worktree with `observe.runtimeInputs: true`, `baseline.onStart: "lookup-only"` and `node_modules` ignored. A separate process acknowledges two markers outside the worktree. It completes the first change before `enter()` returns and undoes it before `leave()` returns. This isolates what the test saw from what exists when the result is saved.

```js
enter();
const seen = fs.readdirSync('.').includes('tmp-v-probe');
leave();
if (seen) throw Error('wrong listing'); // B2: use !seen
```

Start the daemon and run `squeal run --all --wait 12000`. Have the process keep acknowledging without making changes. Repeat the checkpoint with `--wait 10000`, then stop, start and repeat. No test edit. Plain `vitest run` and `jest --runInBand` passed with the changes and failed without them. On head **both runners returned 0/0/0, one execution total**, with the pass still current after restart. On Vitest the base returned 3/3/1: three refused runs, then a fourth execution that failed on restart. Stable returned 0/0/0.

### B1 — proven: a file that disappears and returns can be missing from the test's view

Start with `tmp-v-probe` in the root. Rename it outside the checkout at entry and back at exit. The test passes because it sees no file. Squeal reuses that pass with the file present. This worked with a tracked file on both runners and an untracked file on Vitest.

`rust/crates/squeal-engine/src/listing/top.rs:108–110` discards hints for names present at either scan and for repository members. At line 124 the matching end views leave no evidence of the removal. Preserve structural removal and re-entry events for existing names, including tracked ones. Distinguish those events from changes to contents or descendants; refuse the result when membership during the run cannot be established.

### B2 — proven: a directory-only rule hides a temporary regular file in the daemon and CI

Add `tmp-*/` to `.gitignore`. Start without `tmp-v-probe`, create a **regular file** at entry and unlink it at exit. Require `seen` to pass. While present, `git check-ignore -v tmp-v-probe` exited 1 and the slash form exited 0. The pass is saved for an empty slot. Removing just the directory rule made head correctly refuse three runs and report the failure on restart.

Independent Vitest CI reproduction: a maker keeps a regular `tmp-marker` for 230 ms; the reader lists the root 50 times at 10 ms intervals and must see it at least once. After removal, `ci record` and `ci export` retained the reader and `ci select` kept all three files at the same commit. Without `tmp-*/` the reader was withheld and selected as `missing-from-export`.

`rust/crates/squeal-engine/src/listing/top.rs:144` merges Git's answers for the name and its slash form. `rust/crates/squeal-ci/src/git_names/mod.rs:77–85` asks both for a vanished entry; `rust/crates/squeal-ci/src/withheld/evidence.rs:95,102,114` then drops it from both listings and writes. Keep the two answers distinct. Use the kind observed at the event or recording; if it is unknown and the answers differ, withhold rather than infer a directory.

## Other probes

- Round-two B1: a failed `wx` create (`EEXIST`) against an outside writer in `data/` no longer saved the pass on head or base; stable kept it. All ten root variants across Vitest and Jest (failed create, no-op recursive mkdir, same-name write before or after, no write) returned unknown on head and base.
- Round-two B2: two overlapping Vitest writers listing the root around their ignored scratch writes each ran once and stayed current on head and stable; both were unknown on base. With two writers, two readers and a nonreader, head ran each once for ignored writes; ordinary writes gave 2/2/3/3/1 completed bodies and four explicit unknowns on both runners.
- Add `watch`, rename to `rename`, remove: live, stopped between changes and in a linked worktree at the same commit, head and base checkpoints returned 1/1/0 with all four sync/promise readers current and the right failures, matching plain runners. Stable gave 0/0/0. Editing `.gitignore` to expose and hide the name gave 0/1/0 on head.
- Five minutes of Vitest, completed bodies in order: ignored writer, ordinary writer, two readers, nonreader. Head stayed at 2/2/2/2/1 from 3 s through 300 s, base went from 2/1/2/2/1 to 3/2/5/5/1, stable stayed at 1/1/1/1/1. Head reported four unknowns with the root movement and retry reason. `run --all`, `status --wait` and Stop finished (3, 3, 0); a repeat checkpoint added no executions.
- After three refusals, a targeted `run tests`, `run --all --force`, a test edit and a previously untried root name each produced one successful additional execution in separate fixtures.
- Vitest `ci record` → `ci export` → `ci select`: head exported `./` for the reader alone. Head and stable kept both files unchanged and selected only the reader (`listing`) after committing `visible.txt`, matching the plain failure. Base and stable's own exports missed the addition; head kept both from the base export and reselected the stable export for environment mismatch.
