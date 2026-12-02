# Wave 13: the runner host starts at low priority, the 100 ms walks go, the niceness is a setting (row 025-46)

Approved 2026-12-02 (the human, task 8e9f68fe: "Q36 Priority: Actually, build B (measure first if needed). It's simpler. Consider adding a configuration to define how nice it should be", "Q37 macOS: Yes, macOS too"). Coordinator `05f096d2`. Its own candidate. Read `research/daemon-alloc.md` section 4 whole, spec 001 D11 and spec 019 D3. The setting is visible: its name and its policy-reference sentence are confirmed by the orchestrator; build it as `runner.nice` (integer 0 to 19, default 10) and expect a rename.

## 025-46 (slice)

Owns `src/core/runner-host/channel.ts` (`spawnRunnerHost`), `src/core/runner-host/workers.ts`, `src/core/daemon/low-priority.ts`, `src/core/daemon/escaped.ts` (the lowering part only; its run-end cleanup stays), `src/core/daemon/full-check.ts` (`TEST_NICE`), the policy type, defaults and validation files for the new key, the policy reference and its mirrors (find the source the plugins' `skills/squeal/references/policy.md` copies are made from), `test/daemon/low-priority.test.ts`, new `test/runner-host/host-nice.test.ts`. Do not edit `docs/specifications/**` (the coordinator amends 001 D11 and 019 D3) or `squeal.config.json`.

First, map in your final message: every path that starts Vitest test processes (runner host lanes, the daemon in-process if any, `squeal code --base`, commit-side daemons, full check, remote hosts over `ssh`) and how each gets the niceness without a walk.

First edit: `spawnRunnerHost` starts the host so that every thread of it is at the niceness from its first instruction. `setpriority` on a pid lowers one thread on Linux and Node has V8 and libuv threads before user code runs, so either spawn through `nice -n <N>` (Linux and macOS; say what happens where `nice` is missing) or prove another way; prove it with a test that reads `/proc/<pid>/task/*/stat` of the host, a Vitest fork, the fork's child and a thread the fork starts later, also for a fork started late in a run. Then remove both `lowerWhile` walks and the orphan scan's lowering; node:test, pytest and Jest keep `lowerProcess` at spawn, with the setting's value. `0`: no lowering at all.

Done when, named tests: the `/proc` thread test above (Linux); "no look runs" (a test fails if `lowerWhile` or the orphan lowering is called); `low-priority.test.ts:141` and `:161` replaced by tests of the new rule; a `"low"` run's forks still get `ionice -c 3` on Linux (say how without the walk); the setting validated (integer 0 to 19, else a policy error naming the key), `0` leaves priorities alone, a changed value takes effect at the next daemon start; macOS start path unit-tested by platform; the escaped-process and terminate tests pass unchanged; `test/harness/work-per-call.test.ts` and read-moment pins unchanged; Node 26 and 22.19. Say what a host on a remote machine does.

Rules: no `pnpm run build`; no start, stop or signal to a daemon outside your worktree; direct runs `timeout 300 pnpm exec vitest run <paths> --maxWorkers=2`, then with `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH`; read `squeal status --wait 60000 <changed paths>`. Final message: decisions not settled here, evidence per done-when, every state read added with its pin.

Use /worker.
