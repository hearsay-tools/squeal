# Wave 32: `squeal ci publish` refuses pull requests and prunes orphan refs

Use `/worker`. Shape: **slice**.

## Row `018-87`

**Outcome:** `squeal ci publish` never publishes from a pull request run, and deletes the refs that merge groups which never landed leave behind, without touching the refs of `main` commits it keeps today.

**Read:** `spec.md` D13 as amended 2026-12-10 (the three bullets), D20 (the action's warning); `research/ci-incremental-pr-runs.md` sections 1 ("Orphan exports") and 3.

**Starting seams:** `src/cli/ci-publish.ts` (the event check, before reading the export; the output lines in `publishedText`) and `src/core/ci/publish.ts` (`publishExport`: today `unplaced` refs are only counted). Lead: give `PublishInput` the event name and a clock (`now`) instead of reading `process.env` and `Date.now()` inside the core, and add `orphans` / an age constant (24 h) beside `WALK_LIMIT`.

**The hard part, settle it first with a test against a local bare remote:** the age of an orphan ref comes from its results commit's date (`resultCommit` sets it to the export's `createdAt`). The orphan's own commit is usually not in the checkout (its queue branch is gone), and the results commit is not either. Read those dates **without fetching export blobs** (about 4 MB each, 120 refs in squawk) and **without changing the checkout's git config** (`git fetch --filter` refuses a repository that is not a partial clone; a scratch repository under the temp directory is one way, but it must reach the remote with the same credentials an Actions checkout or a `GIT_CONFIG_*` environment gives). Never treat a missing date as old: keep the ref. A shallow checkout deletes no orphan. If no blob-free way works, stop and report what you tried instead of downloading blobs.

**Owns:** `src/cli/ci-publish.ts`, `src/core/ci/publish.ts`, `test/ci/publish.test.ts`, `test/cli/ci-publish.test.ts`, new tests under `test/ci/`, README section "Results from CI" (the workflow example and its notes: one export+publish job, `merge_group` variant, kept out of the merge queue's required checks; token only on the publish step; split read/write jobs as the stricter variant; replace the "making the export job a required check" sentence), `ci/` only if a message needs it.

**Leave alone:** `docs/board/*`, `docs/specifications/*`, `package.json`, `plugins/*`, `src/core/shared/reader.ts`; no `pnpm run build`.

**Done when** tests show: (1) `GITHUB_EVENT_NAME=pull_request` and `pull_request_target` refuse with "published nothing", exit 1, no push; `merge_group`, `push`, unset publish; (2) an orphan ref older than 24 h is deleted in the same push as the `--keep` deletions, a younger one and one with an unreadable date are kept, refs of main commits within `--keep` stay; (3) a shallow checkout deletes no orphan; (4) no export blob is fetched (assert on the objects or the transfer); (5) the output names orphan deletions. `pnpm run lint`, `pnpm run typecheck`, and the touched tests on Node 26 and 22.19 (`PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH pnpm exec vitest run <paths>`), each direct vitest run under `timeout 600`; `squeal status --wait 60000 <changed paths>`.
