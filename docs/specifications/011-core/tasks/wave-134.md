# Wave 134: named waits never show an unseen edit's old pass, and say why a named file did not run (rows 011-444 to 011-447)

The human, 2026-11-30 (task d9b276fa), from agent friction #336, #337, #338. Coordinator d9b276fa. Two workers in parallel; both land after wave 133 (0.1.677). Read `research/friction-2026-11-30.md` first: it has the timelines and code sites.

## Worker A: rows 011-444 and 011-447 (slice; claude opus medium)

**Outcome.** A named `status --wait` never lists a stored result as current for a named file whose bytes on disk differ from what Squeal last recorded; and a slow status call leaves a timing record.

**Read.** Research sections #336 and #337; spec C9, C15; proposed rows gh-286 and gh-291 (context only, not in scope: the 79 s start).

**Leads.** 011-444: `src/cli/status-stale.ts` already compares `file_hashes` with the disk (`seen`, `staleness`) for plain status without a daemon; reuse it for the named paths of a wait before the answer (`src/cli/wait/synced.ts`, `status-table.ts`), and put the wording in `src/cli/status-wait-lines.ts` (the no-verdict and `Current` sections): `<file>: edited since revision N, not tested yet (<why: starting / not synced>); run the same command again`. JSON: the file's state is `unseen-edit`, not `pass`. Exit 3. 011-447: time each phase of a status call (process start to store open, busy retries, sync settle, render) and, past 5 s, append one line to the daemon log directory's CLI log (or stderr under `--json` as JSON) naming the phases.

**Owns.** `src/cli/status-stale.ts`, `src/cli/wait/synced.ts`, `src/cli/wait/status-table.ts`, `src/core/status/open.ts`, the no-verdict and current sections of `src/cli/status-wait-lines.ts`, their tests. Leave alone: wave 133's files (`src/cli/named-*.ts`, `no-verdict-lines.ts`, `wait/named.ts`, `core/status/unknown-files.ts`, `standing.ts`), anything under `src/remote/` and `src/core/scheduler/`, the Pending section of `status-wait-lines.ts` (worker B), `package.json`, `plugins/*/dist`, `docs/board*`, `spec.md`.

**Done when.** Tests: a named file edited after its last recorded run, waited on while the daemon is starting and while it is serving but not synced, never shows the old pass as current (text and JSON, exit 3); an unedited file still shows its stored pass; a status call held past 5 s writes one timing record, a fast one writes none. `pnpm run lint`, `pnpm run typecheck`, `squeal status --wait 60000 <changed-path>...` read and reported; direct `vitest run` names its files under `timeout 600`. No build, no full suite.

## Worker B: rows 011-445 and 011-446 (slice; claude opus high)

**Outcome.** When a named wait's deadline passes, each named file that did not run says why; and above the promotion cap, the direct importers of a changed source path are still promoted.

**Read.** Research section #338; spec 025 (the `SOURCE_PROMOTE_CAP` rule and its goal); open issue #250.

**Leads.** 011-445: `promotedWaitFiles` (`src/cli/wait/named.ts:352`) returns whether the cap cut the list; send that with the promotion and have the daemon log each promotion (file count, capped yes/no, wake catch-up); in the deadline's Pending lines (`src/cli/status-wait-lines.ts`, Pending section), a named or selected file that was not promoted says `not moved up: the change selects N files, over the limit of 50`, beside today's queue position and what runs ahead. 011-446: past the cap, promote the own files plus the direct importers of each changed source path (depth 1, the same importers the edit cut uses; find them in the scheduler's closure data), still bounded (a direct-importer cap of its own, chosen from the code's existing limits and stated in spec 025), and wake catch-up for the rest.

**Owns.** `promotedWaitFiles` and `SOURCE_PROMOTE_CAP` in `src/cli/wait/named.ts` (only that function and constant: the rest of the file is wave 133's; keep the diff there small for a clean cherry-pick), the daemon's promotion intake log, the Pending section of `src/cli/status-wait-lines.ts`, their tests, and a dated amendment line for spec 025 written in the final message (the coordinator edits the spec). Leave alone: worker A's files, wave 133's other files, `src/remote/`, `package.json`, `plugins/*/dist`, `docs/board*`.

**Done when.** Tests: a change selecting more than 50 files promotes its direct importers (bounded) and not the rest; under the cap nothing changes; the deadline text and JSON name "not moved up" with the count for a file the cap left out; the daemon log line names count and capped. Same check and run rules as worker A.

Use /worker.
