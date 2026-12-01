# Probes for `research/gate-run-place.md` (throwaway)

Throwaway: kept so the counts in the findings can be repeated, not maintained. Every script opens what it reads read-only and writes nothing. None runs a test, `squeal code --base`, or any `squeal` command; none contacts a daemon.

| File | What it reads | What it prints |
|---|---|---|
| `q.mjs` | one SQL statement on `store.sqlite` or `code.sqlite`, `node:sqlite` with `readOnly: true` | the rows as JSON, and the query time on stderr |
| `sample-keys.sql` | `store.sqlite` (run with `q.mjs`): 300 current keys of worktrees whose daemon beat in the last 10 minutes | how many have results at that exact key |
| `keys-covered.mjs` | `store.sqlite` and `code.sqlite` under `<git-common-dir>/squeal` | of the same 300 keys: with results, with a coverage record, with both |
| `invocations.mjs` | agent session records given as arguments | per command, how many invocations since a date, and on which days; counts only |
| `gate-runs.mjs` | agent session records given as arguments | per `squeal code --base` invocation whose output holds a report: counts from the report (`runs[].selected`, `from`, `completed`, ...); worktrees numbered W1, W2, ...; no line of a record |

Session records are private material (styleguide): never commit them, their paths or their lines. Run the two record readers with the record paths on the command line, and keep their output outside the repository.
