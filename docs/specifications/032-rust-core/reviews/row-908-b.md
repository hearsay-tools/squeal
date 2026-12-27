PASS c18d3306d81f9d63652a4def613c14e408b565a2

No blocker under `docs/process.md` 6d. The first hook now reports recovery. One command regressed: `stop` can report a cleanup failure during the new three-second wait.

## Verification

Reviewed `17d51834e5..c18d3306d8` only. Git replacements off; checked HEAD and the source trees. On isolated Linux x64, built both with `cargo build --locked --release --target x86_64-unknown-linux-musl -p squeal-cli`, then packed, verified and extracted each with `pnpm exec tsx scripts/package-rust-bundle.ts`. Used the extracted executables and bundled runner hosts with consecutive Claude Code and Codex hook processes, not constructed headers.

On head, `pnpm install --frozen-lockfile`, lint (3 warnings, 2 infos), typecheck and build exited 0. Build changed 26 plugin outputs; restored before packing. `squeal checks` listed the default checks; path `status --wait 60000` exited 3 (no store). No CI result for the SHA, full suite or benchmark.

On each of Node 26.13.0 and 22.19.0, `cargo test --locked` passed 3 tests with `-p squeal-hooks --test hooks -- header::guards::`, 10 with `-p squeal-daemon --test hooks_and_settlement settings` and 3 with `-p squeal-daemon --features dev-harness --test hook_process -- --ignored --test-threads=1 native::settings::`.

## Delivery

- Replayed `row-908.md`: SessionStart broken, tool hook, repair, wait 2 s, tool hook, wait 1 s, tool hook. With and without a child, the first hook after repair told 0/8 main sessions on base and 8/8 on head. On head all four children heard it once too. After a stored node:test failure, repairing to Jest 30.5.2 told both sessions once and marked the old failure resolved.
- Tested truncated JSON, `{"runner":true}` and `checks[0].runner: "alien"`, each at start and mid-session, with 0 or 2 s delays. Ran each harness alone and both in the same worktree in both orders. All 72 session transcripts across 48 worktrees had exactly one reason at start or on the breaking edit, and one recovery on the first post hook after repair. No stale reason or duplicate. With 2 s between calls spanning the three-second wait, 6 mains and 6 children also heard both once.
- For each bad input, broke settings after a running node:test wrote a marker. Status returned unknown (3) before and after releasing it. Repaired settings, then edited the test to fail. All three statuses returned the current failure (1); both sessions heard `PASS -> FAIL` once in each case without a manual run.

## Commands and notes

One call per input immediately after a broken SessionStart, in separate worktrees. `start`, `run --all --wait 5000` and `status` named the cause on both builds. No command waited three seconds.

| Command | Base ms / exit | Head ms / exit |
| --- | --- | --- |
| start | 170–179 / 1 | 213–216 / 1 |
| run | 120–133 / 3 | 133–144 / 3 |
| status | 5–6 / 0 | 18–22 / 0 |
| stop | 71–79 / 0 | 63–67 / 1 |

- `registration/handle.rs:118` keeps `stopped` and `asked` separate, but `registration/mod.rs:276` continues into startup even after a stop interrupts the wait. `lifecycle/native.rs:725` maps the failed start to `daemon cleanup failed`. Stop exited 1 despite daemon exit at 0 and 2 s; at 3.5 s it exited 0. Check for stop before startup and fence as on interrupted lock acquisition.
- `stop --until-start` also exited 1 in that window and left no hold: a repair hook restarted tests. Base exited 0 and stayed stopped.
- All recoveries said `validating again` and `squeal.config.json loads`; 36/72 explicitly said edits run again, 36/72 gave the queue count instead.
- The known `chmod 000` path was outside this pass.
