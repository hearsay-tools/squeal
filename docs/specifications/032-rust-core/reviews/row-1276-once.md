# 032-1276: telling a session about one broken runner once

**FAIL `bec2ac08e9d5b719f73a62c6effa06c9fcbcbe55`** (Claude Opus). Two proven blockers against parent `b2bae79d0e591a4659c84443376dacce6701f6a2`. The duplicate is gone, but the same session now misses distinct errors that the parent reports. One of the changes also removes the distinguishing text from status.

## Verification

GitHub Linux run `52989527480` checked out the product separately from the probe. With replacement objects off, `git rev-parse HEAD` matched both requested commits. Clean `cargo build --locked -p squeal-cli` on each side, same committed runner bundle. On head, `pnpm install --frozen-lockfile`, `pnpm run lint`, `pnpm run typecheck`, `pnpm run build` and `cargo fmt --check -p squeal-engine -p squeal-daemon -p squeal-cli` passed, tree clean. With Node 22.19.0 first on PATH and as `SQUEAL_NODE`:

- `cargo test --locked -p squeal-engine --lib a_reason_names_neither`: 1 passed.
- `cargo test --locked -p squeal-daemon --features dev-harness --test hooks_and_settlement context::news::runners::`: 10 passed.
- `cargo test --locked -p squeal-cli --test cli daemon::remote::broken_config:: -- --nocapture`: 1 passed.

Exact-head Private material `52989028121` passed. No full-suite or benchmark result verified. The review worktree's affected tests were unknown because its remote refused differing installed dependencies.

The first probe mixed the named wait's stderr summary into its JSON and stopped before the edits. **All observations below** are from the corrected GitHub Linux run `52990793823`, `ee62dfa548f95b4b37babb7b966cb48cecb63499:review1276/probe.py`. Both binaries matched the build's SHA-256 digests. Read the command output, exit codes, test markers and hook streams, not just the job conclusions.

## Two proven losses of messages

The rule in `tasks/032-1276.md` is “once for each session and cause”. Reproduce both cases with `causes`: start with a passing Vitest file and a passing node:test file, register one Claude Code session, then edit `vitest.config.mjs` to throw `Error(message)` before its export. Change just the message without a good listing in between. Read 11 `post-tool-batch` hooks at 400 ms intervals per edit, plus `status` and `status --json`. The same losses occurred on Node 26.13.0 locally and Node 22.19.0 with local Vitest beside loopback remote node:test, planning local, `whenLost: not-run`.

| Successive messages in the config | Base notifications | Head notifications | Head status reason |
| --- | --- | --- | --- |
| `database query timed out: alpha` → `database query timed out: beta` → `service lookup timed out: cache` | 1, 1, 1 | 1, 0, 0 | All three in turn |
| `setup: missing credential` → `install: missing credential` → `missing credential` | 1, 1, 1 | 1, 0, 0 | `missing credential` throughout |
| `: beta` → `runner host: : beta` | 1, 1 | 1, 0 | `: beta` throughout |

1. **An application timeout is not necessarily a lost runner call.** `rust/crates/squeal-daemon/src/context/runners.rs:53-55` maps any two space-separated words before ` timed out` to one cause, ignoring the rest. The runner answered with three different errors here. Keep timeout identity tied to a genuine unanswered call, preferably using the existing `timed_out` flag. If matching text, constrain it to the emitted method and numeric call ID or routed method and duration forms (`squeal-wire/src/client/pump.rs:257`, `squeal-engine/src/assembly/remote/discover.rs:70-79`). Add the first sequence beside the existing genuine timeout test.
2. **The engine strips part of the user's error.** `rust/crates/squeal-engine/src/assembly/gap.rs:85-92` treats a method name after each `runner host: ` as transport text and loops. Even a direct rejection has that wrapper, so `setup:` and `install:` from the config disappear before the cause comparison. Literal `runner host: ` disappears too. Drop the routing label where it is introduced (`assembly/remote/discover.rs:400`) and distinguish the wire wrapper from the rejected message (`squeal-wire/src/client/mod.rs:52-55`). Preserve the message itself. Test both direct and routed paths for distinct status reasons and deliveries, including the last two sequences.

## What held

- Without recovery, `config: invalid value: alpha` then `config: invalid value: beta` reached the session separately. So did changes after an embedded `here: testFiles:` and after a leading colon. No false pass observed. During a break both builds showed one unknown Vitest file locally and two unknown files while the remote configuration awaited listing. Status identified the failed runner throughout the settled failures.
- `cycles`: markers confirmed Vitest here and node:test on the other machine. Three breaks with repairs, 12 hooks per break. Node 26.13.0 base told the session twice each time (`invalidate` then `testFiles`); head told it once each time on both Node versions. Stopping and starting the daemon during the second break added no message in 12 more hooks. The first two repairs returned 0 for both files. On the third repair a deliberately failing test returned 1 and was told once; its subsequent repair produced one `FAIL -> PASS`.
- `multi`: on Node 22.19.0, removed the separate Node links of projects `one` and `two` in their package directories and broke Vitest before polling. Both builds named both node-test projects once and Vitest once. Three unknown files became three current files after repair, named wait exit 0.
- `hang`: blocked the real Vitest config with `Atomics.wait` until released. On Node 22.19.0 locally, the base told both `invalidate #7 timed out` and `start #1 timed out`; head told only the first in 182 hooks. Beside remote node:test, head told one timeout in 555 hooks (222 s, six config entries). Status showed the later timeout, and all three named recovery waits returned 0. Keep this behavior while separating user errors.
