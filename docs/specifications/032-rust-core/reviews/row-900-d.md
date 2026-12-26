PASS f0554f53f9a719726f806b2680533d7ec414e3f5

No blockers. The Claude Code hook again sends four fields. The old daemon reads a background command and denies the redundant test run once. One note about a literal `/.` below.

## Verification

Reviewed the one commit over `617b1d7ed7`. On boat.dev, `pnpm install --frozen-lockfile`, `pnpm run lint` (3 warnings, 2 infos), `pnpm run typecheck`, `pnpm run build` and `cargo fmt --check` exited 0. Build regenerated five plugin CLIs and Codex runtime.json; restored those outputs. No clean bundle proof. `squeal checks` listed the default checks; `squeal status --wait 60000` on the reviewed paths exited 3 (no store). No CI result for this SHA. No full suite or benchmark.

On each of Node 26.13.0 and 22.19.0, all 44 targeted tests passed:

- `cargo test --locked -p squeal-hooks --test hooks -- shell:: exchange::` (30).
- `cargo test --locked -p squeal-daemon --features dev-harness --lib -- --ignored --test-threads=1 readers::` (9).
- The same daemon command with `--test hook_process` instead of `--lib` and filters `readers:: native::tools::paid_command` (5).

## The denial from row-900-c

All three `cargo build --locked -p squeal-cli` builds reported `0.2.0-beta.81`. Kept the runner host fixed and checked the live daemon PID and executable hash before and after each pairing. Used real hook processes with supplied events, not interactive sessions. With `testCommand.denyWhenCurrent: true` and a current node:test pass, sent Bash PreToolUse twice for `<absolute node> --test edit.test.mjs` to a fresh child per case.

| Hook | Daemon | `run_in_background` omitted | `false` | `true` |
| --- | --- | --- | --- | --- |
| `617b1d7ed7` (control) | `b76ac3eacb` | deny, allow | deny, allow | allow, allow |
| Head | `b76ac3eacb` | deny, allow | deny, allow | deny, allow |
| `b76ac3eacb` | Head | deny, allow | deny, allow | deny, allow |
| Head | Head | deny, allow | deny, allow | deny, allow |

Across all three pairings with head, the consumer worktree ID and command decisions matched with and without the flag. The repository path with a space, a symlink, relative `.`, trailing `/` and trailing `/.` gave the same denial and quiet retry. A linked worktree inside the first had its own ID and denied once when called from inside it. From the outer session, the nested path, `/`, `/.` and empty cwd gave no denial and did not spend the denial for the outer path.

## Background delivery

With matching builds and `run_in_background: true`, the child left reader mode at PreToolUse. A Bash command ran `sleep 3.2` then edited the test, breaking it 3.18 seconds after PostToolBatch returned. Child and main each heard `PASS -> FAIL` once and `FAIL -> PASS` once; repeat reads were quiet. With `stop.blockOnKnownFailures: true`, Stop held the child on red and released it on green.

**Note (proven, nonblocking by coordinator ruling).** `rust/crates/squeal-hooks/src/codec/event.rs:45` also recognizes a literal trailing `/.` supplied by the caller. For foreground Bash `true` with the flag omitted or false, a child at `<repo>/.` heard a later unrelated failure and was held at Stop. At `<repo>` or `<repo>/` it stayed quiet, as it did at all three paths on `617b1d7ed7`. Claude Code normally supplies a resolved absolute path. This added a notification and hold in the synthetic case; it did not lose a result or change the denial.
