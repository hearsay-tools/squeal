# issue-353-recurrence probes (throwaway)

Throwaway. Used once for `../../issue-353-recurrence.md`; not maintained.

- `queue-position.mjs` reads a copy of a Squawk worktree's Squeal store (`store.sqlite` and the
  `report.json` files its `runs` rows name), lists the direct readers of one slice's change with
  Squawk's own `scripts/direct-importers.mjs` rule over a `git archive` of the slice's commit, and
  prints when each first ran after the last edit, how many transitive files ran before it, and the
  throughput. It starts no daemon and runs no test. Arguments are in its header.
- `results.json` is its output for the five windows the findings use (S1 twice, S2, S6, S7).

Inputs (not committed): the store copy taken 2026-12-05 22:4x UTC from the Squawk checkout's
`<git-common-dir>/squeal/`, Squawk commits `fd43aa366`, `37b9e52e6b`, `11cc04a73e`, `d87510f3f`
and `scripts/direct-importers.mjs` at Squawk `origin/main` (unchanged since `de0af9262`, 2026-11-26).
Run times are store timestamps in UTC.
