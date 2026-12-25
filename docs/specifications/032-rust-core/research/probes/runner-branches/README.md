# Probe: which lines ask what runner they have

Throwaway, for `../../runner-branches.md`. `branches.tsv` holds one classified line per row, read at `afa251cac3` (0.2.0-beta.100). `crates.tsv` holds the second tranche, set C: the other crates' `src`, without inline unit tests, `use` lines and the module name `failed_runners`; the output counts what it left out. `check.mjs` runs the patterns again on any commit and compares by file and text, so a line that only moved still matches.

```sh
node docs/specifications/032-rust-core/research/probes/runner-branches/check.mjs afa251cac3          # exit 0
node docs/specifications/032-rust-core/research/probes/runner-branches/check.mjs <commit> --table    # the tables; exit 1 names new and gone lines
```

To bring it to a newer commit, change only the rows it prints as `NOT CLASSIFIED` or `GONE`.
