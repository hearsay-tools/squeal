# Probe: which engine lines ask what runner they have

Throwaway, for `../../runner-branches.md`. `branches.tsv` holds one classified line per row, read at `afa251cac3` (0.2.0-beta.100). `check.mjs` runs the two patterns again on any commit and compares by file and text, so a line that only moved still matches.

```sh
node docs/specifications/032-rust-core/research/probes/runner-branches/check.mjs afa251cac3          # exit 0
node docs/specifications/032-rust-core/research/probes/runner-branches/check.mjs <commit> --table    # the tables; exit 1 names new and gone lines
```

To bring it to a newer commit, change only the rows it prints as `NOT CLASSIFIED` or `GONE`.
