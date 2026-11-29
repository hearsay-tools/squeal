# Wave 5: the board split (#317, row 010-40)

Approved by the human 2026-11-29 (task e12910f0): layout option A, a board per spec; enforcement as proposed; states as directories under `docs/board/`. Census and evidence: `research/issue-317.md`.

## 010-40: split `docs/board.md` into an index and per-state files

**Outcome.** `docs/board.md` is a small index (under 100 KB, target under 30 KB); open rows live in per-spec files, triage rows in per-issue files, finished history in archive files, and a check fails any edit that breaks this.

**Shape.** Finish (migration plus a repository check). Use /worker, effort high.

**Layout.**

| Path | Holds |
|---|---|
| `docs/board.md` | Header (purpose, status values), **Standing models** verbatim, the layout table below, one link per file under `docs/board/active/`, grep recipes (what is running: `grep -l '| running' docs/board/active/*.md`). No task rows, no release notes. |
| `docs/board/active/<NNN-slug>.md` | One per spec (slug = the spec directory name) plus `repository.md` for "Repository coordination": the spec's open rows verbatim with their wave headings. Spec sections with no open row get no file. |
| `docs/board/proposed/gh-<N>.md` | One open Triage row per issue awaiting the human: a heading, then the one-row table with the usual `Task / Status / Scope / Done when` header. |
| `docs/board/approved/gh-<N>.md` | Same, for a triage row the human approved that its coordinator has not yet numbered and moved. |
| `docs/board/archived/<NNN-slug>.md`, `repository.md`, `triage.md`, `releases.md` | Finished rows verbatim under their original wave headings; the release paragraphs from the board's top; finished Triage rows. `docs/specifications/001-core-loop/board-archive.md` moves to `archived/001-core-loop.md` (`git mv`, fix links). |

Finished = the status cell starts `done`, `dropped`, `released`, `superseded`, `closed`, or says the row moved to another row number (`moved to row`, `taken as row`). `repair released … open until CI evidence` and anything unclear stay active. A triage row that was approved and already moved into a spec is finished (archive it in `triage.md`).

**Approach.** Write the split as a deterministic script, committed as `research/probes/issue-317/board-split.py` (Python 3 standard library only), with an explicit override list for hand-classified rows. The coordinator re-runs it on the newest `origin/main` at landing time, because main's board moves hourly. Commit the script first, its output second, the check and docs after, so the output commit can be regenerated alone. Verify no row is lost: every task-table row of the old board appears byte-identical in exactly one new file (put that check in the script and report its counts).

**Enforcement.** `scripts/check-board.ts` (no dependencies, like `scripts/check-private.ts`), `pnpm run check:board`: fail when `docs/board.md` exceeds 100,000 bytes or holds a task-table row or a `**Released` paragraph; an `active/` file holds a finished row; a `proposed/`/`approved/` file's status does not start `proposed`/`approved`, or holds more than one row, or its name disagrees with its `gh-<N>`; an `active/` file is not linked from `docs/board.md` or a link is dead. Messages name the file, line and the move to make. Tests: `test/policy/board-layout.test.ts` runs the check over fixtures (each rule fails once, a good tree passes) and over the real tree; add a `squeal.config.json` `inputs` entry so Squeal reruns it on `docs/board.md` and `docs/board/**` edits, and show with `squeal status --wait 60000 docs/board.md` that it does. Add a "Board layout" step to `.github/workflows/private-guard.yml` (it runs on docs-only pushes).

**Docs.** Update `CLAUDE.md`, `AGENTS.md`, `docs/process.md` (files table; Issue triage: write `docs/board/proposed/gh-<N>.md`, `git mv` to `approved/` on approval, then into the spec's active file when numbered, to `archived/` when dropped; wave step: a finished row moves to `archived/<spec>.md`), and the coordinator, worker and quality skills in `.claude/skills/` and the `.agents/skills/` mirrors.

**Owns.** `docs/board.md`, `docs/board/**`, the 001 archive move, `scripts/check-board.ts`, `package.json` scripts only, `squeal.config.json` inputs only, `test/policy/board-layout.test.ts` and its fixtures, `.github/workflows/private-guard.yml`, the docs above. Leave `src/`, `plugins/`, bundles and the version alone. No full suite; no `pnpm run build`.

**Done when.** The check passes on the migrated tree and each fixture rule fails; the row-preservation counts match; lint and typecheck pass; `squeal status` reports the new test passing.
