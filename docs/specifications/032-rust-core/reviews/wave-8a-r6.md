# Spec 032 Wave 8a R6: PASS

**0 blockers, 0 should-fix, 0 nits.** [R5 B3](wave-8a-r5.md) is resolved. Rejecting B's plugin-prefixed item now withholds B's whole report. A known A → B retarget alone still withholds only A.

## Verification

2026-12-14, `cand/032w8a-r6`. Narrow review of the one repair after `256ceadc38`. Only `src/pytest/run/events.rs` and `tests/pytest/provenance.rs` changed under `rust/crates/squeal-hosts/`.

```text
export GIT_NO_REPLACE_OBJECTS=1
git rev-parse HEAD
2929ac3b65481b0908f0c645ee1ba1412acffce7
git merge-base 626eebd26455d9aca01a5ebe653577daa0e46361 HEAD
626eebd26455d9aca01a5ebe653577daa0e46361
git diff --stat 256ceadc38..2929ac3b65   2 files changed, 122 insertions(+), 123 deletions(-)
git diff --check 256ceadc38..HEAD        (empty)
pnpm install --frozen-lockfile           Done in 171ms using pnpm v12.15.0
cd rust
cargo fmt --check                        (exit 0)
cargo clippy --locked -j 2 -p squeal-hosts --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 8.75s
cargo test --locked -j 2 -p squeal-hosts
tests/hosts.rs: 92 passed; 0 failed; 0 ignored (Linux). Unit and doc tests: 0 each.
cargo test --locked -j 2 -p squeal-hosts --test hosts -- pytest::provenance pytest::real --nocapture
live pytest 9.2.0 on fixture copy
17 passed; 0 failed; 0 ignored; 0 measured; 75 filtered out
cd ..
pnpm run check:board                     board: 161 files, 333 open and Triage rows, ok
pnpm run check:private                   private: 9307 added lines in 69 files over 626eebd26455d9aca01a5ebe653577daa0e46361, ok
                                         SQUEAL_PRIVATE_DENYLIST is empty; the private denylist rule is skipped
pnpm run lint                            Checked 5483 files in 1714ms. No fixes applied. 3 warnings, 2 infos.
pnpm run typecheck                       tsrs --fast --noEmit (exit 0)
pnpm run build                           tsrs --fast -p tsconfig.build.json && pnpm run build:plugin (exit 0)
git status --porcelain                   (empty)
```

`squeal checks` lists no Cargo suite. Both `squeal status --wait 60000 $(git diff --name-only 256ceadc38..HEAD)` calls exited 3: no test file's closure holds either Rust path. `squeal status` showed 0 known failures and 1 of 2,892 test files unknown (`test/checkout/left-under.test.ts`, not selected). Both Cargo test commands ran locally under `squeal hold`. No local full suite. No step 6c subsystem changed.

### Exact-commit CI: landing blocked

`gh run list --commit 2929ac3b65481b0908f0c645ee1ba1412acffce7` and `gh run view <id> --json headSha,status,conclusion,jobs,attempt,name` matched the candidate on all three runs, attempt 1. Snapshot at 18:31 Europe/Warsaw.

| Workflow | Run | Jobs |
|---|---:|---|
| Rust | 49347692557 | **Ubuntu x64 151859998871 failed.** Ubuntu ARM 151859998511 and macOS 26 151859998974 in progress. |
| Rust parity | 49347692834 | CLI parity 151859999906 in progress. |
| Private material | 49347692731 | No private material added 151859998413 succeeded. |

**CI note (proven failure, cause unverified).** `gh api repos/{owner}/{repo}/actions/jobs/151859998871/logs` shows `hook::engine::tests::unsafe_socket_silent_listener_and_invalid_root_are_not_absence` failed before `tests/hosts.rs` ran. In `rust/crates/squeal-daemon/src/bin/squeal_dev/hook/engine/tests.rs:266`, after `drop(listener)`, `select(&root).lookup().ok().unwrap()` panicked: `called Option::unwrap() on a None value` (12 passed, 1 failed). The original lookup error is not in the log. `git diff --stat 626eebd264..HEAD -- rust/crates/squeal-daemon` was empty. This blocks landing, not the narrow B3 verdict. No flake or causal link to the repair established.

## What fits: B3 (032-276)

`events.rs:58-78` checks the logical name against the pinned paths first. On mismatch it records only `expected` and returns. For an unknown prefix at lines 82-94, `owner?` proves a unique physical file and a present absolute path. The directory-collector exception still returns that owner. Every rejection here now inserts `real` into `incomplete` before returning `None`.

`report.rs:199-224` processes all items before checking `incomplete` for each file. A passing sibling cannot escape that check, regardless of item order. `finish.rs:98-127` reports the conflict and can still publish independent completed files. The phase location remains source information, not ownership evidence.

All five cases in `tests/pytest/provenance.rs:200-266` reported `ok`. The uncaptured run printed no offline skips. Each case asserted one batch and pytest exit 1. Runner failure is separate from that exit.

| Case | Completed reports | Runner failure |
|---|---|---|
| `suite/` prefix on B's `test_bad` | A: `test_a` fail. No B. | Yes |
| A → B plus `suite/` | None | Yes |
| Same plugin without `suite/` | A: `test_a` fail. B: `test_bad` fail, `test_b` pass. | No |
| B imports `test_shared` from A | A: `test_shared` pass. B: `test_shared` fail (source A), `test_b` pass. | No |
| A → B plus import | B: `test_shared` fail, `test_b` pass. No A. | Yes |

## Next inputs

Keep R5's distinction under D15. TypeScript's `readBatch` groups by physical path and returned both B items in the plain prefix reproduction. Rust reports uncertainty and withholds B rather than claiming its passing subset. This verifies the authorized conservative behavior, not identical plugin support. No new interface, budget or frozen format. The coordinator must verify all three workflows are green on this exact commit before landing.
