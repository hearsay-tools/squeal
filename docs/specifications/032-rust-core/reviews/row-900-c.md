FAIL 617b1d7ed75be80c415d44a2b5c75bfad2a06099

One proven blocker in the requested mixed-hook check: the new Claude Code hook silently loses an older daemon's decision to stop a redundant background test command. The parked writer from `row-900-b.md` is fixed.

Not tested: interactive agent sessions, other harnesses, every timing interleaving, release packaging, a full suite or a benchmark.

## Blocker: the old daemon cannot read the new background command

1. Start the `b76ac3eacb` daemon. Set `testCommand.denyWhenCurrent: true`, configure node:test with the absolute Node executable, and get a current passing result for `edit.test.mjs`. Keep the daemon and runner host fixed. Both base and candidate report `0.2.0-beta.81`.
2. Register a fresh Claude Code child per case. Send Bash PreToolUse twice with `command` set to the configured Node executable followed by `--test edit.test.mjs`. The first call should deny the redundant run with its current results, and the second should allow a deliberate repeat.
3. With the new hook and `run_in_background: true`, both calls exit 0 with empty stdout. The first call gives no denial or explanation, so the redundant run goes ahead. The same daemon with `false` or with the base hook denies once. The candidate daemon denies once with either hook and either flag.

`rust/crates/squeal-hooks/src/codec/event.rs:127` sends `["before", tool, command, cwd, true]`. The old decoder at line 30 of that file on base matches only `["before", tool, command, cwd]`. The extra field is optional to the new decoder but invalid to the old one. Send the four-element form unless the receiver supports the extension, or use an extension the older receiver ignores. Do not retry a possibly consumed hook. Test the first denial and the allowed repeat with the old receiver: ordinary post-tool messages alone masked the lost pre-tool decision.

## Mixed builds

The published beta.134 and the unmodified candidate refuse each other at SessionStart, explicitly naming the version mismatch. Base does too (`rust/crates/squeal-daemon/src/socket/client.rs:76`). This refusal happens before the new event can be tested. The exact candidate and base above reproduced the blocker without changing either build.

For a separate protocol check, kept the candidate Rust tree unchanged, set only the build version in `package.json` to beta.134 and used the published beta.134 runner host. Against the published daemon the new hook again lost only the flagged command's denial. Published hooks against the version-aligned candidate daemon denied once with either flag. With matching versions, ordinary failure, Stop and recovery reached the shell writer and editing peer, and main got both transitions once, in both directions on both harnesses. Checked the daemon PID and executable before and after the mixed calls.

SHA-256 of live daemon executables checked against the selected binaries:

| Build | SHA-256 |
| --- | --- |
| Candidate | `42a7613c9478e4584c14c269ef21b657895d9d7389a75c87f0470e377d018457` |
| Base | `681fc4e1e03dd7d0c3f95256887c074aa5e19565691fe0182a51041e49d4550e` |
| Published beta.134 | `e43933fdb1f29346e363d064926ea0ef72dfd3bb7ffe8dfc348c70f58dd9f258` |
| Separate candidate build with beta.134 version | `7b4af8bd8f22cbfe6e5b5e17a114c8ef5f2cb60d33aa651dd1e421e1f5ca4a20` |

## Verification

Clean review HEAD, one commit over `b76ac3eacb448867eb43dc4f733304b51ee52724`. Compared the sandbox Rust, source, plugin and test trees to Git for both builds. `pnpm install --frozen-lockfile`, `pnpm run lint`, `pnpm run typecheck` and `pnpm run build` exited 0. Build regenerated five plugin CLIs and Codex runtime.json; restored the committed files before compiling. No clean plugin build proof. `cargo build --release --locked -p squeal-cli` succeeded for both. No CI or benchmark result for this SHA. `squeal checks` and path `status` reported a dormant remote and unknown affected tests (status exit 3).

With Node 26.13.0 and 22.19.0, `cargo test --locked -p squeal-daemon --features dev-harness` with `--lib` and then `--test hook_process`, each followed by `-- --ignored --test-threads=1 readers::`, passed 9 and 4 tests. `cargo test --locked -p squeal-hooks --test hooks -- shell:: exchange::` passed 29 tests.

## Parked writer

Used real Claude Code and Codex hook processes with supplied events, a passing node:test `edit.test.mjs > probe-edit`, `stop.blockOnKnownFailures: true`, one main agent, an editing peer and the shell child. Checked hook output, consumer registration, reader state and current stored result.

- On both harnesses, sent a Bash pre-hook, started `sleep 1.1 && sed -i 's/if(false)/if(true)/' edit.test.mjs`, then posted and parked the child while the command was still running. On the candidate the watch revision arrived 1,175–1,190 ms after the post hook returned. Waited for the current failure and brought the child back with SubagentStart or directly with a read. All four candidate cases named the failure on return, stayed quiet on the repeat read, held the child at Stop and delivered the fix once. Base removed the child without a hold in all four.
- Claude Code with explicit `run_in_background: true` removed reader status at PreToolUse. Repeated the two resume paths at 1.1 and 3.2 seconds; also kept the child active at 3.2 seconds. Candidate held and reported recovery once in all five; base missed all five holds.
- Main and the editing peer each heard failure and recovery once in all nine candidate cases. In a separate loop, main broke the test and the peer fixed it three times. Both got each of six transitions once on both builds. With a known failure, idle children and readers between edits left quietly; the editing peer was held. Claude Code `Read` stayed quiet even when the edit landed during the call. Codex has no tools classified as read-only: a Bash `cat` spanning another agent's revision was treated as a possible writer and held on both builds.
