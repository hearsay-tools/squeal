PASS bf44f794d9d1a1ae9c0783d8b2650b7324b406a9

Independent review of `17f21eef3b1ea613874fac96072a70ee8cc283b8..bf44f794d9d1a1ae9c0783d8b2650b7324b406a9` (compiled Jest modules). Zero blocking findings under the coordinator's explicit stable-comparison rule. **Recommend dropping the change:** the measured gain after a rest is 0.18%, below the coordinator's roughly 5% threshold.

## Verification and retained evidence

All execution ran on GitHub's free Ubuntu 24.04 runners. No local or boat.dev builds or test runs. Node versions were 22.19.0 and 26.13.0; the real-daemon comparisons used 26.13.0. Stable was the actual launcher and plugin at tag `squeal--v0.1.812`, commit `ace84ed8f3eb094a23aca0bf28fb20aa36366dfe`, registered through an isolated Claude plugin manifest. It reported the stable launcher compile-cache environment in the Jest process.

- [Paired builds, run 52078976557](https://github.com/hearsay-tools/squeal/actions/runs/52078976557): both pinned source trees passed `pnpm install --frozen-lockfile`, `pnpm run lint`, `pnpm run typecheck`, `pnpm run build`, `cargo fmt --check`, and `cargo build --release --locked -p squeal-cli`. The real-daemon probes used those binaries and their corresponding freshly generated runner bundles. Generated files differ from committed bundles; see the release-gate note below.
- [API pilot and authored tests, run 52078976566](https://github.com/hearsay-tools/squeal/actions/runs/52078976566): exact base/head on both Node versions. The candidate's `pnpm exec vitest run test/runners/jest/compiled.test.ts` passed all six cases on each Node version, covering Jest 29/30, visibility to tests/children/threads, V8 payload equality, corruption and unusable directories.
- [Independent coverage, run 52079564597](https://github.com/hearsay-tools/squeal/actions/runs/52079564597): 64 complete-record comparisons, all equal to plain Jest.
- [Real daemon, edits, stable API and timings, run 52081073169](https://github.com/hearsay-tools/squeal/actions/runs/52081073169): corrected pilot passed before the full jobs; every edit row and timing row contains its actual plain-run result and accepted database outcome.
- [Exact-candidate CI, run 52078144681](https://github.com/hearsay-tools/squeal/actions/runs/52078144681): red solely at the bundle-drift gate in Node 24 and Node 22 shard 1; the test suites passed. The aggregate red follows those gates. This is not green release CI.

Raw rows, commands, stores, fixture sources, probe scripts, workflow definitions, build logs, and CI failure output are preserved in [the evidence snapshot](/p/squeal/tasks/cfce65fa-0705-4920-b799-11ac29ee1543/files?artifact=182ae61a-5c20-4008-9c9d-d940962bcf44) (SHA-256 `1015afc47040476a44f02ad79a3729a12ce6bc89431be5a37d4592d319cff33e`). Probe branch: `cez/60735288-rev-jest-compiled-probes`, final probe commit `98524a8c504a59e23925daa77a8a472ac9c5beb5`.

The local `squeal status --wait 60000 docs/specifications/032-rust-core/reviews/row-jest-compiled.md` returned exit 3: no daemon is running in this findings-only worktree. No local affected-test verdict is claimed; execution evidence above comes from the pinned GitHub runs.

## Stored results after edits

The real daemon completed 40 edits per version, with two 140-second rests during the sequence, and compared every current stored verdict with a fresh plain Jest run: **80/80 equal**, no missing row. Targets per version: transformer, preset, config and setup six edits each; custom environment, resolver, package metadata/module replacement and branch switch four each. The last 24 edits restored the edited target's original mtime and kept its size unchanged. The package case changes the project's package metadata and tracked module; it is not an external npm installation replacement.

Each version executed 14 changed inputs and correctly reused results on 26 edits that restored inputs already judged. Those restored results are included deliberately: the task asks whether the accepted result is right after each edit. The probe waits for an observed revision change before accepting a current stored outcome, then checks it against plain Jest. It does not label a cached result as a new execution. Both versions ran independent daemons and projects on the same host.

Earlier setup failures are excluded: the first local-preset path did not load in plain Jest either; a later pilot incorrectly demanded a new execution when exact old inputs were restored. Their diagnostics led to the corrections, not to retries of a product failure. The final pilot and full run succeeded.

## Time after 140 seconds of rest

Eight rounds per stable/base/head, all on one runner, with the version order rotated. Every round edits the tracked source to unique content after a real 140-second rest; every test executes again, with no restored-result reuse. The measurement is edit to current saved result observed by the status waiter. Every result agrees with plain Jest.

| Version | Eight measurements, seconds | Median |
| --- | --- | --- |
| Stable 0.1.812 | 1.415535, 1.408245, 1.407823, 1.415524, 1.402693, 1.425277, 1.447026, 1.420078 | 1.415530 |
| Base | 1.461380, 1.481403, 1.451673, 1.457056, 1.462288, 1.479079, 1.479067, 1.515375 | 1.470678 |
| Head | 1.463954, 1.457067, 1.469336, 1.466705, 1.451405, 1.502341, 1.482795, 1.484816 | 1.468020 |

Head improves the median over base by **0.1807%**, wins only **3/8** paired rounds, and is **3.7082% slower than stable**. This run does not establish a useful speed gain. It is below the coordinator's threshold for keeping the change.

## Coverage and directory fallback

Independent coverage compares the complete statement/function/branch maps and hit counters for the fixture's source, including branches and `jest.isolateModules`, with plain Jest. Each provider (Babel and V8) runs with a Babel transform, preset-env and three plugins. The matrix is two commits × two Node versions × two providers × eight states: disabled, new, filled, damaged, unwritable, a file in place of the directory, a full private tmpfs, and project-owned `NODE_COMPILE_CACHE`. All 64 Squeal runs pass and all 64 records equal plain Jest. The private 1 MiB tmpfs had **0 bytes available**; result and coverage correctness held. This does not measure a separate latency cost for ENOSPC.

| Candidate cache after filling | Files | Bytes |
| --- | ---: | ---: |
| Node 22.19, Babel | 566 | 2,205,672 |
| Node 22.19, V8 | 581 | 2,317,420 |
| Node 26.13, Babel | 566 | 2,282,904 |
| Node 26.13, V8 | 581 | 2,395,532 |

The folder follows the daemon registration's existing cache ownership and cleanup; this change adds no separate lifetime or eviction policy. The measurement is one Jest 30 project with the named Babel setup, not an upper bound over many package versions.

## Known note: projects inspecting Node's cache API

**Proven**, `src/runners/jest/runtime/warm-worker.cjs:179`: early `enableCompileCache()` takes ownership of the process's compile cache, and replacing `Module.getCompileCacheDir` hides its directory even after the project calls `enableCompileCache()` itself. Two independent assertions pass with plain Jest and base, but fail on head on Node 22.19 and 26.13. The subsequent real-daemon comparison establishes the coordinator's stable rule:

| Test | Plain Jest | Base daemon | Stable launcher/daemon | Head daemon |
| --- | --- | --- | --- | --- |
| Enable own directory; expect `ENABLED` and own directory | pass | pass | fail (`ALREADY_ENABLED`, stable cache) | fail (`ALREADY_ENABLED`, Squeal cache) |
| Get directory after enabling own directory; expect own prefix | pass | pass | fail (stable cache) | fail (`undefined`) |
| Require a tool that calls `enableCompileCache()` without inspecting its return; use its exported calculation | pass | pass | pass | pass |

Stable exposes its launcher cache in `NODE_COMPILE_CACHE` and `getCompileCacheDir()`. Head leaves the environment unset and hides the getter. Thus the observable values are not identical, but both fail the same own-cache assertions, while the ordinary tool behaves correctly. Per the coordinator's explicit request `54759c11-588e-4474-92d7-981781a36021`, this is a known note rather than a blocker for users coming from stable. The initial blocker report is superseded by this stable evidence and that classification rule. The claim that a test hears exactly what it heard without the optimization is broader than the evidence supports.

## Release gate and limits

The candidate is a source-only change. Building both base and head regenerates `observe-runtime.cjs` from a pre-existing source change and `runtime.json`; head additionally regenerates `warm-worker.cjs` in the shipped harnesses. Exact-candidate CI fails the corresponding bundle comparison. If retained, regenerate and commit the shipped bundles and obtain passing CI on that resulting commit before release. This review's behavioral evidence exercises the generated candidate runtime, not the stale committed runtime.

No independent external package-manager swap, cross-user cache ownership, native-ESM run with the necessary VM flag, remote/container run, or long-term multi-version growth run was performed. The API pilot's native import without that flag fails both plain Jest and both versions with `ERR_VM_DYNAMIC_IMPORT_CALLBACK_MISSING_FLAG`, so it proves no native-ESM cache claim. These are unverified limits, not invented findings. With the measured gain below the requested threshold, dropping the optimization avoids taking on those additional surfaces.
