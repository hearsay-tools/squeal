PASS a80d14ae7d4ede2067451e4491a13d15029cf39b

No blockers. The Codex tool hook now includes `Flaky: FAIL -> PASS under the same tracked inputs` in the one correction the agent receives (spec 001 D6). Reviewed from `b20861689c684aad5b3b0de2a1951ab5364a587b` through `15a5af2efeb5de73dfefaabde5e5e7daf0f7c6ff`, then the four additional commits through the SHA above.

## Build and checks

One isolated Linux guest. Checked the archive commit, `rust`, `src`, `plugins` and `test` tree IDs and the final Rust tree (`6d420d985c8d37a5aaadea45f519160e1eafc192`). On `15a5af2efe`, `pnpm install --frozen-lockfile` and `pnpm run lint`, `typecheck`, `build` succeeded. Kept the freshly built runner before restoring 26 generated plugin files. Only Rust changed across this range. `cargo build --release --locked -p squeal-cli` succeeded for all three builds. SHA-256 from the running daemons matched the executable for each build:

- Base: `cb9d1f9d008782d08b1301f6599fd1ddc9565f5d23eec1b904086e60af2925a6`
- `15a5af2efe`: `c804f978d13db2ee37352f95bd5376d0e5588bebe07ac08e8bf3d4add7cccaba`
- `a80d14ae7d`: `e596c9e2ba3dd626197a58e5f95167f0a20f10e618103ee32ebc3bad583cb76c`
- Same fresh runner on all three: `8f51b69c777f9f7fcd943c2f5c04ed36f6647142b14ea6d90a3ba04268b1d439`

Targeted `cargo test --locked`: on `15a5af2efe`, `-p squeal-scheduler --test second` 4 passed and `-p squeal-hooks --test hooks news::` 10 passed. On the final head `-p squeal-cli --bin squeal a_second_look_beside_the_status` 1 passed. With Node 26.13.0 and 22.19.0, `-p squeal-daemon --features daemon-allocator,dev-harness` with `--test store_and_engine second:: -- --ignored --test-threads=1` 9 passed on both candidates, and `--lib -- busy::again:: settling:: --ignored --test-threads=1` 10 passed on the final head. The last set covers the merged settling helper and delivery path.

## Delivery

Real release hook processes, synthetic Bash events (`PostToolUse` for Codex and `PostToolBatch` for Claude Code), two registered sessions per repository. Counted starts by input outside the repository. Held the second execution until A had polled twice, then let it pass without a tracked edit. B polled only after recovery. Checked the recorded state and pending retry as well as both sessions’ replies.

On `15a5af2efe`, two new keys each on node:test, Vitest and pytest: **6/6 Codex and 6/6 Claude Code**. A heard the failure before release, then one correction with the Flaky line. Repeats and B were silent. On persistent failure, both sessions heard it once, the result stayed current and red, and both heard the actual fix once without a flaky label. Repeated node:test with the final binary: 4/4 corrections and both persistent cases passed again.

## Interrupted second runs and the two later repairs

On `15a5af2efe`, compared the actual starts, `test_file_keys`, saved result keys, `known_states`, hook output and named waits. The final delta changes CLI reporting and restoration for commit checkouts, not ordinary worktree restoration or result acceptance.

- Changed the imported value while the old second execution was gated to pass. node:test, Vitest and pytest each ran the new input and stayed red, with no intervening PASS message. On node:test the same held when releasing immediately, changing the test itself, calling Stop (blocked with the first failure), and stopping the daemon and editing while down.
- Sent SIGKILL after the pending record appeared and before the second body started. Without an edit, restart ran exactly the owed attempt and recorded its pass. With an edit, only the new input ran on restart and failed.
- A linked worktree failing at a different key stayed red when the source retry passed. With matching failing keys verified in both trees, changing the source before release left the peer red at its old key and the source red at its new one. Nine Vitest files with `runner.tierSize: 9` shared one failing run ID: one start each, all red, one mass-break note.

On `a80d14ae7d`, ten `run --all --wait 12000` calls on a disposable one-test project, launched at the edit or shortly after the test started, all named one known failure and exited 1. Six still had a pending retry on return and four had finished it. The CLI unit test forced the changed sample between verdict and status; the live probes did not pin that exact instruction boundary.

For `status --at HEAD~1 --run`, the old commit failed and the current checkout passed. Called `stop --at HEAD~1` with the old commit’s second execution gated and pending, released it and repeated the comparison. Both calls exited 0 with one `fail -> pass`, zero unknown, identical keys and the right origins. No extra execution of the old test; `PRAGMA integrity_check` returned `ok`.

## Codex tool hook timing

Elapsed milliseconds, **median / slowest**, including process startup and reply. One small node:test repository per build, sequential Bash `PostToolUse` calls, same guest. For the active samples another test signalled its PID and waited outside the repository. Verified that process was alive and inside the gate during the calls. The fix samples exercised the path that can ask the engine for up to 600 ms.

| Call | Per build | Base | Final head |
| --- | ---: | ---: | ---: |
| Quiet, idle | 32 | 18.62 / 25.44 | 20.05 / 24.94 |
| Quiet, running | 32 | 19.6 / 28.36 | 22.61 / 30.28 |
| Failure, idle | 24 | 196.36 / 261.34 | 170.77 / 199.26 |
| Fix, idle | 12 | 177.91 / 231.05 | 191.46 / 206.42 |
| Fix, running | 12 | 170.89 / 196.45 | 194.59 / 251.15 |
| Follow-up after release | 24 | 21.84 / 31.65 | 24.31 / 33.9 |

No call reached 1,800 ms (136 per build). Each of 24 sessions per build heard the failure and its fix. No missing or unexpected messages, stderr or nonzero hook exits in the timed calls. These samples do not establish a bound for a saturated host or a large store.

`gh run list --commit` returned no runs for either candidate. `squeal checks` listed zero test files; `squeal status --wait 60000` on the touched paths timed out with the remote dormant, so affected results are unknown. No interactive clients, other platforms, remote runners, installed rollback, full suite or formal benchmark in this re-review.
