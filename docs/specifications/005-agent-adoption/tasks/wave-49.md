# Wave 49: Jest recovery (005-174)

Use /worker. Repair, 019 D1 and D6, 032 D7/D13, 006 D11. Start at `src/core/daemon/policy-checks.ts` and `rust/crates/squeal-policy/src/checks.rs`. For the exact rejected runner `"jest"`, say Jest is supported through the top-level `jest` project list, not `checks[].runner`. Keep the hint before `, got ` so `checks` retains it without exposing values. Keep group, reason, rejection, other diagnostics and precedence intact. No new feature.

Own those validators, focused tests for CLI checks and setup, `test/contracts/policy/` golden data, `test/contracts/cli/checks-cases.ts` case `checks-rejected-jest` with `test/contracts/binary-gaps.ts` (032-256), and the exact `evals/discovery/discovery.json` setup expectation only. Leave prompts, answers, grading, versions, bundles and board alone. Test first. Prove valid siblings and non-Jest errors unchanged. Run affected checks, lint, typecheck, Node 22.19 focused tests and targeted Rust policy verification if available. No build of plugin, full suite, live eval or push. Record notes under `tasks/005-174/notes.md`.

## Integration and review

Early challenge: `at: "invalid"` beside `runner: "jest"` must keep the earlier moment error. Check that the Jest hint survives redaction, unlike an arbitrary runner value. Update the old Jest/Mocha equality assertion, not the setup gate. The coordinator checks discovery against the rebuilt CLI and documents how to reproduce the older baseline. No settings, defaults, key inputs, protocol or store changes intended. This is diagnostic text only, not a change to hook delivery or scheduling.
