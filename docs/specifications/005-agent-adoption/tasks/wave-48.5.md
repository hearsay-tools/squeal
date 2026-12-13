# Wave 48.5: candidate repair

## 005-172 Subcommand flags

Use /worker. Repair 005-167 (005 D6) review B1. Own only `test/docs/cli-*` and `tasks/005-167/notes.md`. In `cli-mutations.test.ts` prove that removing `--out` from both ci export help and catalog while leaving the parser fails, as does a parser-only `--json` addition there. Pin pools sibling leakage, stale flag and missing scope mutations too. `cli-compare-flags.ts` currently unions siblings. Associate the literal parser checks with each path, including handler helpers in ci and inline branches in pools, without duplicating flag lists; fail closed on missing scopes. Preserve existing top-level checks and classifications; update limits in notes. Lint, typecheck, focused tests and Squeal evidence, no full suite, builds, push, src or catalog changes. Coordinator owns all prose, catalogs and integration. Commit the fix.

## 005-173 Effects and examples

Coordinator integration. 005 D6. Distinguish a snapshot from a named wait that may request one run (`src/cli/status-wait-ask.ts` and `test/cli/status-wait-ask.test.ts`). State the effect of pool retention on prune. Use an executable on PATH in the command-provider example, not a tilde (no shell expansion). Regenerate all four copies, rebuild the runtime manifest, sync the website and pin the snapshot distinction in its handoff. Compare built site bytes and contract against the candidate on Node 22.19.

## Re-review

Use /reviewer. Check the repair range against Wave 48 B1, B2 and S1, including the paired website, with the original findings as the bound. Report in `reviews/wave-48-r2.md`.

First correction on each mechanism (2026-12-13). B1: 005-172 checks dispatch branches, handlers and argument parsers per subcommand; a sibling cannot stand in for the selected parser. See 005-167 notes for the discovery boundary. B2: 005-173 distinguishes snapshot, plain wait, named wait, focused and historical runs. The site also tests the snapshot distinction before a smoke check. S1: command hooks use direct executable arguments; the example now names a PATH command. The tooling rebase kept both Rust parity and reference checks in the reviewer instructions.
