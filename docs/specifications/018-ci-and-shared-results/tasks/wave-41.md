# Wave 41: `ci export` on a large suite, and the end-hash child's start error (rows 018-108, 018-109)

Use `/worker`. The human approved both rows on 2026-12-12 (coordinator ee5e5c6c): "Approve (Recommended)" for the export fix and "Approve, same release" for the start error. Both are correctness fixes under spec 032's TypeScript maintenance mode, shipped in one candidate.

Read first:
- Spec 018 D30 (export and the end step) and the rows in `docs/board/active/018-ci-and-shared-results.md`, Wave 41.
- `reviews/0.1.803-r4.md`, N6 (row 018-109's evidence).
- `src/core/scheduler/rewritten-reads.ts`, `src/core/fs/git.ts` (`runGit`), and `src/core/ci/endpoints-child.ts`.

Hard rules:
- No repository path hardcoded in Squeal code or defaults.
- No credential read, printed or written.
- Never `npm install` or `npm ci`; this repository uses pnpm.
- Run tests directly under `timeout 600` with `--maxWorkers=2`; check that no vitest process of yours is left running before you finish.
- No local full suite. Never `pnpm run build`.
- Never commit absolute home paths (write `~`).
- Read the host load (`cat /proc/loadavg`) before a heavy run; hold above 12.

Selection, export, carry-forward and proof stay runner-agnostic. Never weaken what an existing test checks.

Spec 032 freezes the key inputs, `KEY_FORMAT_VERSION`, the store schemas and the runner-host protocol; `test/contracts/` must pass unchanged. Neither row should touch them. If you think one must change, stop and report.

## Row `018-108`: `ci export` with more rewritten paths than one command line holds

Reproduction: `squeal ci export` on the six shard parts of squeal#370's CI run 48922438488 (artifacts, read-only: `gh run download 48922438488 --repo hearsay-tools/squeal`), in a checkout of that run's head (`e2e41cc381`, branch `proposal/018-95-ci-proof`), on Node 22.19, fails with `spawn E2BIG` in `trackedRewrites`. It passes 172,820 unique paths (18.8 MB) to one `git ls-files -z --cached --` command; Linux allows about 2 MB.

- Ask git without the paths on the command line, with the same answer: for example one `git ls-files -z --cached` intersected with the asked set, or batches under a safe size. Choose by cost on a large repository (measure both on Squeal's tree; state the numbers) and keep `--literal-pathspecs` semantics: a path with glob characters must still match only itself.
- Find every other place where Squeal passes an unbounded path list to one `git` (or other) command line, in the daemon too (`grep -rn "runGit(" src`). Fix those on the export, select, record and proof paths the same way; name the rest in your notes for a later row.
- A test with parts whose rewritten paths exceed 2 MB in total exports the same result as the same parts with few paths. Keep it fast (generate paths, do not write 170k files).
- Locally, `ci export` on run 48922438488's parts succeeds; report its time and the export's file count.

## Row `018-109`: one error when the end-hash child cannot start

Review N6: in `endpoints-child.ts` the error listener is one-shot and the first `child.send(work)` has no callback, so with a missing relaunch executable the call rejects with ENOENT and then an EPIPE is emitted with no listener; without an `uncaughtException` handler the process exits 1 on that second error.

- The call rejects once with the start error; a later EPIPE (or any later error from the same child) is caught and dropped. D30's kill rules stay as they are: the child ends on its own only after returning its result; on any other end its process group is killed.
- A test with a missing relaunch executable sees one rejection and no uncaught error, on Node 22.19 and 26. Keep 018-107's error-plus-stall and parent-loss tests passing.

## Finish

- Commit on your branch with the trailer `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Notes in `tasks/018-108-notes.md` (both rows): the mechanism chosen and its measured cost, other call sites found, test runs on Node 26 and the 22.19 floor (`PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH`).
- Use `squeal status --wait 60000 <changed paths>` for affected checks and say what it reported.
- Do not edit `docs/board/`, `spec.md` or `status.md`; propose spec wording in your notes if D30 should say the rule.
- Stop and ask your parent if a fix needs a frozen surface or a product decision.
