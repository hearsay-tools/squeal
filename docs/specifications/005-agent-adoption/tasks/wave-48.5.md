# Wave 48.5: candidate repair

## 005-172 Subcommand flags

Use /worker. Repair 005-167 (005 D6) review B1. Own only `test/docs/cli-*` and `tasks/005-167/notes.md`. In `cli-mutations.test.ts` prove that removing `--out` from both ci export help and catalog while leaving the parser fails, as does a parser-only `--json` addition there. Pin pools sibling leakage, stale flag and missing scope mutations too. `cli-compare-flags.ts` currently unions siblings. Associate the literal parser checks with each path, including handler helpers in ci and inline branches in pools, without duplicating flag lists; fail closed on missing scopes. Preserve existing top-level checks and classifications; update limits in notes. Lint, typecheck, focused tests and Squeal evidence, no full suite, builds, push, src or catalog changes. Coordinator owns all prose, catalogs and integration. Commit the fix.
