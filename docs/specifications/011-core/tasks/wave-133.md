# Wave 133: a named path in an unlisted revision reads pending discovery (row 011-443)

The human, 2026-11-30 (task f0f2590d): "Fix GitHub issue #142". Coordinator f0f2590d. Shape: **slice** (product wording and JSON, one worker).

**Outcome.** When `squeal status [--wait] <path>` names a path that no stored closure holds yet and the current revision is not listed (`runnerPartPending`, `verdict.unlisted`), text and JSON say the daemon has not listed the revision that adds it yet, with the progress it already has (queued/listed counts), and never "no test file's closure holds X", "Not a listed test file", "excluded" or "never run at this key: the baseline is lookup-only, so nothing queued it". Exit stays 3, no verdict, until the existing C15 rules allow one. Once the revision is listed, a path still unmatched keeps today's wording.

**Read.** `docs/specifications/011-core/research/issue-142.md` (source map is at 0.1.390; re-find the sites on HEAD), spec C6, C9, C15 and the 011-286 amendment in `status.md`. The issue's comments (`gh issue view 142 --comments`): the 0.1.675 one shows the current wording.

**Leads.** `src/cli/named-selection.ts` (where an unkeyed path becomes `unmatched`): give it a pending-discovery outcome when the revision is unlisted. `src/core/status/unknown-files.ts:130` ("nothing queued it"): not that wording for a file the unlisted revision adds. `src/cli/no-verdict-lines.ts` and `named-path-lines.ts` (the no-closure clause appended without regard to `unlisted`). `src/cli/wait/named.ts` (the "Not a listed test file" path that selects unrelated readers: while unlisted, do not substitute readers for a named test file). Reuse the research probe `research/probes/issue-142/probe.mts` as a test fixture idea.

**Owns.** `src/cli/named-*.ts`, `src/cli/no-verdict-lines.ts`, `src/cli/wait/named.ts`, `src/core/status/unknown-files.ts`, their tests, and the squeal skill references in `plugins/*/skills/squeal/references` if they quote the old wording. Leave alone: anything under `src/remote/` or the refused-remote status (row 026-59, coordinator 2d15e60a); `package.json`, `plugins/*/dist`, `docs/board*`, `spec.md`.

**Shared contract with 026-59 (coordinator 2d15e60a, agreed 2026-11-30).** Baseline is 026-59's worker head `02da202785` (branch `cez/0e102380`), which adds a top-level `unknown` to the named wait payload (`src/cli/named-print.ts`; `SelectionUnlisted.outage` in `named-listing.ts`; `unknownLine` in `named-path-lines.ts`). Add reason `"pending-discovery"` to that same union with your revision and progress fields; `remote`, `detail`, `since`, `nextCheck` are null for it. When a remote outage also holds the listing, the outage reason wins. Extend those files; do not rename or reshape 026-59's fields. That branch lands first as 0.1.676; this row is 0.1.677.

**Widened (the human, 2026-11-30, task d9b276fa, board fd79f8ecb9): dormant daemon.** `squeal status [--json] <path>` while the daemon or remote is dormant (`testFilesListed: false`) exits 0 with no selection. With or without `--wait`, text and JSON say the selection is unknown until the daemon lists, name the command that wakes it, exit 3, never empty with exit 0; one test for `status <path>` and `status --json <path>` on a dormant daemon. Also owns `src/core/status/standing.ts` (the never-run standing for a key row written after the listed revision becomes the existing `unlisted` standing; coordinator, 2026-11-30).

**Not in scope.** An early "discovery stalled" return; heartbeat/liveness rules.

**Done when.** Tests: a new test file named before listing (text and JSON name pending discovery, exit 3, no unrelated readers selected), a new source path before listing, and a path still unmatched after listing (unchanged). `pnpm run lint`, `pnpm run typecheck`, `squeal status --wait 60000 <changed-path>...` read and reported. Direct `vitest run` names its files, under `timeout 600`. No build, no full suite. Final message: old and new wording per case, and the JSON fields added.

Use /worker.
