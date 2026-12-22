# Wave 161 review: scratch inputs and newer checkpoint revisions (#382)

Reviewed 2026-12-22 at `493342cdd2c45cf07c66bca81af17638da2c73ab`, with `GIT_NO_REPLACE_OBJECTS=1`. `git rev-parse HEAD` matched that SHA and the initial worktree was clean. Base: `8d26db0af545acf3b9fd2a0e437605d5a7eb5077`.

| Change, shipped separately | Verdict | Proven blockers | Should-fix | Nits |
| --- | --- | --- | --- | --- |
| 032-526, `8d26db0af5..f6edc7934b` | **FAIL** | 1, B1 | 0 | 0 |
| 011-500, commit `493342cdd2` | **FAIL** | 1, B2 | 0 | 0 |

The review covers the pinned code, not repairs begun after the two blocker messages. No product code was changed.

## Verification

Contract: `git show fe5d84d79e:docs/specifications/011-core/tasks/wave-161.md` and the same commit's `005-agent-adoption/spec.md`, D1, amendment of 2026-12-22. The later scratch decision in the review brief takes precedence: complete launch absence evidence, plus either ignored below a reported written directory, or reported read and written and not git-tracked. Also checked 011 C2/C4 and Rust parity rule 032 D15.

`pnpm install --frozen-lockfile` exited 0, reusing 325 packages without downloads. The following commands ran from `rust/`, on this shared host as the brief allows. Every test used at most two test threads. Cargo used the coordinator's reusable target directory, `--locked -j 8`, `SQUEAL_NODE` set to Node 26.13.0 and `SQUEAL_PEER_NODE` to Node 24.22.1. Daemon fixtures create their own temporary HOME, repository and runtime directory and stop their daemons.

| Command | Actual result |
| --- | --- |
| `timeout 240 cargo test --locked -j 8 -p squeal-engine --lib listing::scratch -- --test-threads=2` | 5 passed, 23 filtered out; exit 0 |
| `timeout 240 cargo test --locked -j 8 -p squeal-engine --test assembly scratch:: -- --ignored --test-threads=2` | 9 passed, 266 filtered out; exit 0 |
| `timeout 180 cargo test --locked -j 8 -p squeal-daemon --features daemon-allocator --lib checkpoint::tests -- --ignored --test-threads=2` | 3 passed, 587 filtered out; exit 0 |
| `timeout 240 cargo test --locked -j 8 -p squeal-cli --test cli run::newer_revision -- --test-threads=2` | 16 passed, 376 filtered out; exit 0 |
| `timeout 120 cargo test --locked -j 8 -p squeal-cli --test cli run::owed -- --test-threads=2` | 2 passed, 390 filtered out; exit 0 |
| `timeout 120 cargo test --locked -j 8 -p squeal-watch -- --test-threads=2` | 8 feed and 8 native tests passed; exit 0 |
| `timeout 120 cargo test --locked -j 8 -p squeal-engine --test outcomes reports:: -- --test-threads=2` | 7 passed, 14 filtered out; exit 0 |
| `timeout 60 cargo fmt --check -p squeal-engine -p squeal-watch -p squeal-cli -p squeal-daemon` | No output; exit 0 |
| `timeout 240 cargo clippy --locked -j 8 -p squeal-engine -p squeal-watch -p squeal-cli -p squeal-daemon --all-targets -- -D warnings` | Finished successfully; exit 0 |

Total: **58 targeted tests passed**. An initial daemon-only test command without `--features daemon-allocator` exited 101: `socket/message/js_routes.rs:92` references `crate::test_settings`, which is feature-gated. The corrected command above passed. This is a pre-existing feature-combination issue, not a finding against these changes. The job wrapper exited 0 even though that first command failed; the table reports each actual command result.

`<session squeal> checks` reported zero test files and no Rust test coverage. `<session squeal> status --wait 60000 rust/crates/squeal-engine/src/listing/scratch.rs rust/crates/squeal-daemon/src/registration/drive/checkpoint/owed.rs` exited 3: `Selection: unknown, not empty: tests not listed: remote dormant`. No affected-test pass is claimed from it. Cargo is the evidence for the touched Rust crates. No full suite, `update::` tests, repository-wide TypeScript checks, CI or benchmark ran in this review. CI and the paired benchmark are pending, as accepted in the brief; no benchmark job or measurements were supplied. The later rebase onto beta.7 also remains outside this pinned review.

The live counterexamples used the coordinator's packaged binary. Its manifest names the pinned SHA; its binary SHA-256 matched the manifest, `c76f9b280736604ee20e51c671fead4b5ff89ad39b0cc4a4b0ed538911324ba0`. The comparison binary's SHA-256 was `da29e21cb9e290066f0b72455a5f305d29a36692a923e3c36b1b5156a5909f32`. The coordinator attested that binary was built from an unmodified detached checkout of the base. Its copied package manifest still names the candidate; the base comparisons below therefore have coordinator-supplied build provenance, not an independently witnessed base build. JavaScript and other files outside `rust/crates/` are unchanged in the reviewed range.

[Published reproduction scripts and candidate output](/p/squeal/tasks/9592a2c7-ae95-449f-84aa-2ad5fe096a71/files?artifact=a7237507-93f8-4d5c-b53e-aff7e44fc7b8). These are isolated probes, not committed test or product changes.

## B1: a pre-existing empty directory becomes scratch and saves an unsupported PASS

**Proven; blocks 032-526.** Location: `rust/crates/squeal-engine/src/listing/scratch.rs:116`, `Stood::absent`; consumed by `assembly/learn.rs:97` and `outcomes/report.rs:323`.

The comment says an unignored empty directory is not named by git and “holds no input.” Its existence is an input a test can read. No git member, ancestor of a member, opaque name or pending hint has to name an empty directory that stood before the initial pass. `absent` therefore answers true without a complete listing proving absence. The run reports the directory as both read and removed, so rule B drops the path from learning and result validation.

Smallest live reproduction:

1. In a temporary git repository, install/link Vitest, configure `include: ['*.test.mjs']`, `baseline.onStart: 'lookup-only'`, and disable coverage and lint. Stage the fixture files. Create the unignored empty directory `empty/` before starting Squeal.
2. Use this test:

   ```js
   import { it, expect } from 'vitest';
   import fs from 'node:fs';
   it('old directory exists', () => {
     expect(fs.existsSync('empty')).toBe(true);
     fs.rmdirSync('empty');
   });
   ```

3. Run `squeal run tests --wait 20000`. It saves PASS and exits 0. `empty/` is now absent.
4. Run the same command again. It exits 0 without running the test. `status --json` reports the test and file-level check current. Direct `vitest run` on those files exits 1: the existence assertion fails.

Observed candidate output:

```text
Group tests completed at revision 0: no known failures; 1 test file, 1 queued by this request
EMPTY EXISTS False
Group tests completed at revision 0: no known failures; 1 test file, 0 queued by this request
No test files of group tests to run at revision 0: the group has none or all are current.
```

The supplied base binary instead exits 1 and reports a known failure after rerunning; it does not preserve the first unsupported PASS. The engine code of 032-526 is unchanged by 011-500, and this reproduction stays at revision 0, so its failure does not depend on the second change's newer-revision handling.

This breaks the explicit launch-absence contract and 011 C4 result validity. It is not the accepted ambiguity of another process writing into a new ignored directory: the directory already existed before the run, is unignored, and no competing process is needed.

**One-worker repair:** establish bounded, complete launch-name evidence for names git omits, including empty directories. An incomplete view must prove no scratch below its unknown portion. Do not infer prior absence from the outcome-time filesystem. Add the above regression and cover other filesystem kinds git does not enumerate, as well as a genuinely new scratch directory that still saves. Keep existing input/listing rewrite refusals.

Sent immediately to the coordinator in message `d94420b9-b51b-4298-a51a-2cb56ec99850`; accepted for repair.

## B2: restarting an owed checkpoint replaces its covered selection, then certifies the newer revision

**Proven; blocks 011-500.** Location: `rust/crates/squeal-daemon/src/registration/drive/checkpoint/owed.rs:90`, especially rebuilding `selected` at line 104; the new completion write is `checkpoint/store.rs:80`.

`resume` rebuilds `selected` from the successor's current inventory and records the successor's policy and keys. The owed record preserves only remaining/strict identities, not the original complete selection, keys and settings. A removed file simply disappears from the rebuilt selection. `Active::check` compares this new selection to itself. `finish` now overwrites the original checkpoint's revision with that newer revision and publishes it as completed. Its newest-revision SQL guard cannot detect a selection already replaced in memory.

Smallest live reproduction, with a temporary HOME and a node:test fixture:

1. Configure one project containing `x.test.mjs`, lookup-only baseline, coverage and lint off. The test writes a `../started` marker and waits for `../done` outside the repository.
2. Run `squeal run --all --force` without a wait. Wait for `../started`. Record the checkpoint row: requested revision 0, one test to run, `end_state=NULL`.
3. Run `squeal stop`. The checkpoint is owed and still open at revision 0.
4. Delete `x.test.mjs` while stopped. Create `../done`, run `squeal start`, and wait for the original checkpoint row to end.
5. Read that row, its attributed runs and `squeal status --json`.

Observed candidate facts:

```text
before: revision=0, test_files=[{"project":"app","path":"x.test.mjs"}], end_state=NULL
owed:   revision=0, test_files=[{"project":"app","path":"x.test.mjs"}], end_state=NULL
after:  revision=1, test_files=[{"project":"app","path":"x.test.mjs"}], end_state=completed
accepted completed runs attributed to this checkpoint: 0
status fullSuite: {"atCurrentRevision":true,"lastCompletedRevision":1}
listed test files at revision 1: 0
```

The requested forced test never supplied an accepted result, and the checkpoint's recorded test identity no longer exists. The brief explicitly requires a removed test to end without a verdict. The supplied base also rebuilds the owed selection, but leaves the completed row at revision 0: `fullSuite.atCurrentRevision` is false at revision 1. This change newly certifies that moved request at the current revision. The finding is that new certification, not a request to repair unrelated legacy restart behavior.

**One-worker repair:** preserve enough of the original complete covered selection, input keys and settings to validate owed requests before continuing them, including already-current files omitted from the run queue. Abandon when the selection moved or equivalence cannot be proved. Do not substitute the successor's policy or selection as evidence of the original one. Keep the existing harmless-newer-revision restart case passing. Cover removed, added and renamed tests, changed input keys and settings while stopped, partial completed work and joined checkpoints. A `--force` debt must still need its own accepted runs. Keep the schema and public protocol constraints of the brief.

Sent immediately to the coordinator in message `d401170e-ad1b-498c-8a3d-67ff9d9b737e`; accepted for repair.

## What fits and what was checked

- The normal, uninterrupted newer-revision path compares the published covered set, selected keys and settings; the final completion transaction rejects a newer recorded revision and retries the selection check. The three daemon race/listing tests pass. They distinguish a harmless completion race from a real edit between the last result and completion.
- The 16 new CLI tests cover harmless create/remove revisions and unread files left behind; later-revision forced runs; joining; group text/JSON revision agreement and exit code; changed input, config and install; added, removed and renamed tests; harmless owed restart; and input change/revert both inside one batch and across two revisions. A discarded first run cannot save a keyed result in those cases.
- Scratch tests cover new ignored directories and child-process writes, the two-revision unignored module case, a file present immediately before launch, old ignored inputs that later change, real input changes and reverts, scratch retained and read by another test, and two files of one report writing the same name. The moved listing case stays refused and is named when given up.
- Cross-flight sharing was traced through `learn` and flight swapping: an already reported scratch claim bars that name in the other launch. The documented later-reporter limitation remains: an earlier accepted result cannot know a future overlap report. No additional live cross-flight ownership proof is claimed here; the A/B rule itself does not prove which process supplied the bytes.
- The result boundary's runtime/environment-growth tests pass. Source review confirms scratch filtering is per test file and does not drop project-wide `environmentObserved` rows. The install/config-change checkpoint tests pass. No additional live mutation of a daemon's process environment was tested.
- The older TypeScript `createCheckpointRepo`, `readHeader` and checkpoint wait decision were exercised read-only against B2's actual database. They decode the moved completed row. `readHeader` repeats `fullSuite: {atCurrentRevision: true, lastCompletedRevision: 1}`, so B2 also affects older status consumers. The older wait, given its original revision 0, returns `kind: 'moved', revision: 1`; it does not turn the row into an unsupported wait PASS. Source review confirms completed-row readers use the new confirmed revision and open/owed rows keep the requested revision.
- No command/flag/default was added. Lint groups' newer-revision behavior remains unchanged. The accepted listed-directory and indistinguishable foreign-write limitations are not findings. No board, spec, version or bundle files were edited.

## Inputs for repair and re-review

Both beta cuts need repair and independent re-review at their new exact SHAs. B1 requires launch evidence, not merely another outcome filter. B2 requires preserving the original request's proof across every restart/reconstruction path, not merely another final revision comparison. Keep the existing guards and rerun the focused checks plus the two counterexamples. Review the repair delta and the boundary conditions above; do not treat these green targeted checks as CI, a benchmark or release approval.
