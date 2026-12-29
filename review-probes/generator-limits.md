Author generator limits identified before developing the independent generator:
- Fixed seed layout: two worktrees, seven file rows, one check per file initially, only pass/fail/unknown outcomes, fixed derived columns.
- Operations pick only four app file names; no arbitrary check kinds, skip outcomes, empty pending strings, check-only orphans with no key membership, very large check IDs, or arbitrary provenance/duration/location columns.
- Compares only known_states, state_born and meta (not every table). Marker is normalized and total_changes is counted, but there is no per-row change feed.
- Only one app/node environment (plus a project rename), not distinct node/Vitest/Jest/pytest project descriptors together.
- It does exercise two actual connections, restarts, invalidation, damaged summaries, imports and inheritance. Those are strengths, not claimed absent.
Independent A will vary all of the above and compare every sqlite_schema table after a database backup, plus an added per-row trigger audit. It will compare repeated short/full saves through restore, withdrawal, demand, damage, missing membership and sibling changes.
