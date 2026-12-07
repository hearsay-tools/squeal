# Wave 30 (Spec 018): status agent-vs-`--full` split and sliced import pruning

Approved by the human 2026-12-07 (task `d3f0cb7a`: "Split agent vs `--full` in JSON too (Recommended)" + "Approve 4b + Fix 3 (last remote grant) (Recommended)"). Follow-up cleanup for separate coding-agent vs operator status commands filed as [#365](https://github.com/hearsay-tools/squeal/issues/365).

## Rows

- **`018-84`** (worker `80df22eb`, `claude/opus/high`):
  - Split `squeal status` default (agent) vs `--full` (operator diagnostics) in both text and JSON:
    - Default pathless `status` and `status --json`: omit `imports` from serialized JSON (no `imports` and no `newestImport` helper field in JSON). Default text still renders the D5 newest-import blocking-environment line and D19 Node mismatch line; `shared` / `shared.node` stay populated on default reads via a cheap newest-import read (reading all imports only when `shared.ref` is set and the newest import has a Node gap).
    - `status --full` and `status --full --json` (pathless or named): read all imports, render `Imported:` lines in text, and include full `imports` in JSON.
    - Named reads without `--full` (`status <paths>`, `status --wait <paths>`, text or `--json`): skip import reads completely (zero import SQL).
    - `src/cli/start.ts`: read `status.shared` / import presence directly instead of running `readImportsOf()`.
  - Owned files: `src/core/status/{snapshot,imports,text,text-summary}.ts`, `src/core/types/status.ts`, `src/cli/{start,status,status-wait,status-json,status-paths}.ts`, `src/cli/wait/{snapshot,named-types}.ts`, and corresponding tests under `test/status/` and `test/cli/`.
- **`018-85`** (worker `70cb9780`, `claude/opus/high`):
  - Sliced import-table pruning in `store.sqlite`:
    - New `src/core/store/prune-imports.ts`, wired into `src/core/store/prune.ts` (and `src/core/daemon/lifecycle.ts` if needed), reusing `DELETE_BATCH` and `VACUUM_PAGES`.
    - Group primary imports (`imports.id` not in `import_identities.identity`) with their `import_identities` siblings so an entire identity group is kept or deleted atomically.
    - Keep the newest 5 primary imports (plus their sibling identities), any import within retention (`store.retentionDays`), and any identity still referenced by a live worktree's `known_states` or `results` provenance.
    - Delete expired unreferenced import groups across `import_rekeys`, `import_exported_files`, `import_files`, `import_identities`, and `imports`, plus dead-worktree `import_rekeys` rows, in bounded slices (`<= 250 ms` lock holds), followed by `PRAGMA incremental_vacuum`.
    - Clean up unreferenced `exports/` cache files beyond retention/newest 8 if applicable without touching active/recent exports.
  - Owned files: `src/core/store/{prune-imports,prune}.ts`, `src/core/daemon/lifecycle.ts` (minimal hook if needed), and `test/store/prune-imports.test.ts`.
