# Issue 317 board census

Throwaway, read-only documentation probe. Python 3 and Git only; no product tests,
installation, daemon, benchmark or network call. Run from the repository root:

```sh
python3 docs/specifications/010-ci-cost/research/probes/issue-317/count-board.py 3a0af24505ecdd2e6c1f68cf5dbe7c5672561eee
```

`result.json` preserves the output from 2026-11-28. The script records its load
and CPU count and skips counting if the one-minute load exceeds `nproc`.
It reads committed blobs with `git show`, never the working board. Its CLI
version query resolves `~/.codex/plugins/data/squeal-hearsay/bin/squeal`.

The census counts UTF-8 bytes and newline/logical lines. All 183 board table
headers put `Status` in the second column. The script retains that column across
blank lines and prose, since some tables resume without a repeated header;
it excludes header and separator lines. It splits at unescaped pipes and
classifies each row by the first word of its status cell after leading Markdown
formatting. Only initial `done`, `dropped`, or `released` counts as terminal.
Later words, such as `was: done`, never decide the classification. All other
rows remain a separate bucket, including 76 nonstandard status phrases.
`(empty)` means no initial alphabetic word, not necessarily an empty cell.
Row bytes include the whole line and its newline. No row is edited or removed.

## The split (row 010-40)

`board-split.py` performs the migration the human approved on 2026-11-29
(`tasks/wave-5.md`). Python 3 standard library only, deterministic; it writes the
working tree, unlike the census. Run from the repository root on a tree whose
`docs/board.md` is still the single board:

```sh
python3 docs/specifications/010-ci-cost/research/probes/issue-317/board-split.py
```

It rewrites `docs/board.md` as the index, replaces `docs/board/`, moves
`docs/specifications/001-core-loop/board-archive.md` to
`docs/board/archived/001-core-loop.md`, and writes `board-split-result.json`.
It fails when a task row is lost, in two files or changed (beyond the one
rewrite of `](specifications/` links to `](../../specifications/`), when a prose
line other than the three the index rewrites is in no new file, or when a
hand-classified row (`FINISHED_BY_HAND`) matches no row or several.

Re-running at landing, since main's board moves hourly: on the newest
`origin/main`, cherry-pick the script commit, run the script, stage
`docs/board.md`, `docs/board/`, the old archive path and the result file as the
output commit, then cherry-pick the check and docs commits. Rows added since
are classified by the rule; a hand override only ever moves a row to its
archive, so `pnpm run check:board` still agrees with the result.
