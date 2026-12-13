# Wave 19: configuration discovery

## 006-104

Use /worker. Shape: slice. Add D11's three opt-in advice tasks. Start with a failing synthetic case through `gradeOut` in `evals/lib/regrade-cells.mjs`. Use one owner for declarations, expected states and grading. Read D3, D4, D7, D10, D11 and `../005-agent-adoption/research/agent-entry-routes.md` Q2d. Keep new task dispatch separate from atomic and baseline selection. Reuse run-cell's pinned CLI, scratch, cleanup and evidence. Verify fixture semantics with the real local pin in isolation. Keep grading mechanical and strict, independent of help routes. No new free-text retention.

Own `evals/bin/run-cell.mjs`, discovery declarations and helper(s), `evals/lib/regrade-cells.mjs`, `evals/README.md` and relevant `test/evals/` files. Leave product, skills, results, existing scenario definitions, board and specs alone. Document invocation and limits. Done when known mistakes fail independently, both harness formats and the fake cell path work, invalid setup stops before the session and baseline stays unchanged. No paid calls, real evals, judge, full suite, build or push.

## Review

Use /reviewer. Check the exact candidate against D11, including adverse reference sessions, a rejected group, clean setup versus subject edits, isolation from a12 and both default matrices. No live evals. Commit only `reviews/wave-19.md`.

## Early challenge

Independent read before integration, 2026-12-13. Accepted and sent to the owner:

- A different invalid runner can produce the same `checks` text and exit 0. Check the actual configured value and exact rejection, including extra problems.
- The setup commit is not an agent edit. Compare to the configured commit captured before the session, not a moving HEAD. Pair a no-op with a committed edit and a recorded edit undone before the diff. Missing evidence is not a clean diff.
- A valid intermediate answer can precede a failure. Require successful process and terminal harness evidence. Test both harnesses with failure, timeout or missing completion.
