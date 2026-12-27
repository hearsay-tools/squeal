# 032-456: released-daemon cleanup in `handover.test.ts`

Row 456, beta.7 candidate 2 (`112085c2a870a22ad3c0cdd3cd7d6e85aae6c92b`). CI `50888608467`,
Node 22 shard 1 (job `157078702468`), failed one test:
`test/daemon/handover.test.ts:66` "a 0.1.32 daemon, a current hook, then a released 0.1.31
hook: a current daemon serves", `Error: Hook timed out in 10000ms` at
`stepDownKit test/daemon/step-down-helpers.ts:43:3`.

**Not reproduced.** All 18 documented runs of this case passed (5 + 3 + 1
on each Node). CI reported a cleanup timeout, not a failed handover assertion.
The log does not show whether the successor received the stop or exited.
The passing repeats do not waive the failed CI check.

## Questions answered

| Question | Answer | Tag |
|---|---|---|
| Did the handover fail? | No assertion failure reported. The whole case took 14,159 ms, including the 10 s cleanup timeout. | read in CI log; read in source code (`112085c2a8`) |
| Was the stop request delivered? | Not known for CI. `stopDetached` drops a failed or timed-out stop (`.catch(() => null)`), so an undelivered stop and a slow exit look the same. In every Boat run it was delivered (`ok:true`, 0 to 3 ms). | read in source code; verified by experiment |
| Delayed exit? | The likeliest reading, but not seen in this test. If the two socket deadlines fired on time, about 8.5 s remained for the exit check. The daemon's own shutdown limits allow more than 8.5 s (below). Seen once in a sibling test: 9.2 s (below). | inferred; verified by experiment (sibling only) |
| Reaping? | Not seen. The successor is a detached child of the Vitest worker. On Boat it was a zombie for about 25 ms before it went. | verified by experiment |
| An unclear timeout? | Yes. The hook has Vitest's 10 s default. The wait inside it allows 60 s. | read in source code |
| Change since stable? | The TypeScript daemon, harness, store and test paths are the same in `v0.1.812` and `112085c2a8`. Packaging, version and build do differ (`package.json` 0.2.0-beta.7, a new `src/cli/runner-host-index.ts`, plugin build files), and these runs did not test those differences. The staged changes from `3ad5d7ca3a` are Rust only (453). | read in source code |

## Findings

**The CI failure is in cleanup.** In `stepDownKit`, `afterEach` (`step-down-helpers.ts:43`)
runs `stopDetached(repo.socketPath)` in three steps. It pings (up to 500 ms) and sends
`stop` (up to 1,000 ms; a failure is dropped). It then polls `kill(pid, 0)` for up to 60 s and
sends SIGKILL after that. The old 0.1.32 daemon had already exited with code 0 (asserted in
the body), so `stopProcess(old)` returns at once. That would leave about 8.5 s for the exit check if the
socket calls took their full budgets and timers fired promptly. CI did not time these steps. The hook has no timeout argument. Vitest's default is
10 s, and `vitest.config.ts` sets no `hookTimeout`.

**Limits shown in the source (not observed in CI).** A stop calls
`#cancelTiers("stop")`, then `#shutdown`. `#shutdown` first awaits `#starting`, then runs
its steps in order. Bounded waits in that path include a cancel grace of 2,000 ms, the
shutdown mark and record writes (`within(SHUTDOWN_WRITE_MS)`, 5,000 ms each), the coverage
writer drain (`SHUTDOWN_DRAIN_MS`, 10,000 ms), relay, runner and child-process closes, and
removal of the temp folder. The coverage drain alone can exceed 8.5 s. The sibling test
`step-down.test.ts` allows 15 s for a daemon with a tier running. The comment above
`daemonSuite`'s own `afterEach` (`helpers.ts:497`) reads: "Each stop waits for a daemon's
shutdown, SIGKILL only after 60 s: past the 10 s hook default under a loaded full suite (task
001-320)". That hook gets `SLOW.timeout` (180 s), and row 001-385 gave the build hooks the
same limit. `stepDownKit`'s `afterEach` has kept the 10 s default since 2026-10-08
(`0e72a0a1ab`). The CI runner was busy: the next file in the log reports load 10.76 on
4 vCPUs.

**Seen in a sibling test, not in the failing one.** In the CPU-limited Node 26 run,
`step-down.test.ts` "a released 0.1.31 daemon … a spawn meanwhile loses the lock" ran the
same `stopDetached`. The stop was accepted in 1 ms with the daemon idle (`wchan 0`, no
children). About 1 s later the daemon had a new child, a niced `node` process from the test
build. The daemon sat in `ep_poll` for 8 s while that child ran. The child became a zombie at
+9.0 s and the daemon was gone at +9.16 s, 0.84 s inside the 10 s limit. So in this sibling
test a daemon that had accepted a stop started a child process and waited for it. The
child's command line was cut off at the build path, so its role is not known. In CI the
failing test may have had the same or another cause. Nothing proves either.

**Cleanup safety concerns** (read in source code):

1. When this hook times out, the hooks after it do not run for that test. Vitest 5 runs
   `afterEach` hooks one by one in `stack` order and stops at the first throw
   (`callSuiteHook`). `stepDownKit` registers its hook after `daemonSuite`, so in `stack` order it runs first (inferred). That would skip `daemonSuite`'s
   `afterEach` (stop, `stopStrays`, fixture removal) and carry its `roots`
   over to the next test's hook. The next test passed in 7.6 s.
2. The timed-out `stopDetached` keeps running in the background. It can send SIGKILL up
   to 60 s later while later tests run, by pid only, with no identity check after the wait.
   This is safe only if the pid has not been reused.
3. A dropped stop error means a later report cannot tell "stop never delivered" from
   "slow exit".

## Experiments (`verified by experiment`)

Setup: a disposable Boat sandbox, default size (4 vCPU, BogoMIPS 7100.0). It held a
trimmed copy of the tracked tree at `112085c2a8` (without `bench`, `docs`, `evals`, `rust`,
`.claude`, `.agents`) and the real commit objects `a23fb89` and `2a31f7c`, with only the
trees needed and `.git/shallow` grafts. `git archive <commit> plugins/claude-code/dist` gave
the same bytes as the full repository (SHA-256 `f2257972…` and `1c888fbe…`). No repository
configuration or credentials were copied. `pnpm install --frozen-lockfile`, `CI=true`.
A `/proc` poll ran every 20 ms. The `stopDetached` timing probe was applied in the sandbox
only and is not committed. It logs ping, stop result, pid state, `wchan`, children and load
every second.

| Leg | Node 22.19.0 | Node 26.13.0 | Peak load | Successor gone after stop |
|---|---|---|---|---|
| The exact test alone (`-t`), 5 each | 5/5 pass, 2.6–2.8 s | 5/5 pass, 2.7–2.8 s | below 1.4 | about 0.1 s |
| With its 9 CI neighbour files, 3 each | 3/3 (46/46 tests) | 3/3 (46/46 tests) | 9.17 | 40–61 ms |
| The same, `taskset -c 0,1`, `--maxWorkers=3`, 1 each | 1/1 (46/46) | 1/1 (46/46) | 10.76 | 62–71 ms |

Each run executed the test. Skips are not counted. The neighbour files are those that
finished around it in the CI log: `died-startup`, `observed-inputs`, `antigravity/latency`,
`serving`, `step-down`, `start-handoff`, `first-observation`, `dormant-listing-import` and
`cli/code-gate`. Across all 32 probed stops the slowest four were in `step-down.test.ts`:
1.1, 1.2, 1.7 and 9.2 s.

## Recommendation

No repair is shown by these runs. If a test-only change is wanted later, the narrow one is
to give `stepDownKit`'s `afterEach` the bound its own wait uses, as `daemonSuite`'s
already does. A smaller limit than `SLOW.timeout` would also work. Have it report what
`stopDetached` saw (stop result, pid state) instead of dropping it. That changes no product
behaviour and no assertion. It would also turn the next CI occurrence into evidence instead
of a bare timeout. This report does not decide it. The 9.2 s sibling stop is a separate
question: why a daemon that accepted a stop starts a child and waits on it. It needs the
child's full command line before anyone calls it a defect. Do not waive the CI failure: the
exact job still needs a green rerun or a decided repair.

## Open questions

- What delayed CI cleanup: an undelivered stop, a shutdown step, or a
  child started after the stop. No CI evidence exists.
- The role of the child process started after the stop in the sibling test.
- Whether GitHub's runner class is slow enough to show this often. Two 4-vCPU legs and one
  2-CPU leg on Boat did not reach it.

## Sources

- CI job `157078702468` log, the failure summary and the file results around it (a local
  copy, not committed).
- `112085c2a8`: `test/daemon/handover.test.ts`, `test/daemon/step-down-helpers.ts`,
  `test/daemon/helpers.ts` (`SLOW`, `daemonSuite`, `stopProcess`, `waitFor`),
  `src/core/daemon/daemon.ts` (`#cancelTiers`, `#shutdown`), `src/core/daemon/ensure.ts`
  (detached spawn), `vitest.config.ts`.
- `git diff v0.1.812 112085c2a8` over `src`, `test/daemon`, `vitest.config.ts`.
- Vitest 5.0.3 `dist/chunks/run.*.js`: `callSuiteHook`, `getSuiteHooks`.
- Rows 001-320 and 001-385 (`docs/specifications/001-core-loop/tasks/001-385/notes.md`).
