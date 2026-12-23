# R6 dormant remote contact (032-391)

**Verdict: a fixture defect, not a product violation.** `fast_stop_does_not_wait_for_a_dormant_remote` is not dormant. Its `start()` rewrites `squeal.config.json` after `seed()` committed it, so the daemon starts with a test-relevant path dirty against `HEAD`. Spec 026 D14.3 makes that owed work: the remote wakes at once. Rust does that at the engine's first drive step and connects on a background thread. `remote.rs:73` then races that connect against the Stop hook's return. With the config committed, no run made an SSH call.

Examined: `e02f4f0e076426e177f28b72483f1a90a18d89bb` against `squeal--v0.1.812` (`adaecd7552`). Used: committed `plugins/claude-code/dist`, `pnpm install --frozen-lockfile` (pnpm 12.15.0) and Rust 1.100.1. Ran on one default Boat (`bx_3xc64qu3`, 4 vCPU, BogoMIPS 8583.8) from 11:46Z to 12:03Z on 2026-12-21, then deleted it. Each run set `PATH=<nvm Node dir>:...` and `SQUEAL_NODE=<that dir>/node` for Node 26.13.0 and 22.19.0. Tests made their own temp HOME, TMPDIR and XDG_RUNTIME_DIR. The only SSH was the fixture's fake `ssh` script. Probes and tracing existed only in the sandbox copy and are not committed.

## Answers

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | Does it reproduce? | Yes. The unmodified test failed at `remote.rs:73:5` in 1/6 runs on each Node. | verified by experiment |
| 2 | First fake SSH call and its trigger | `WorktreeEngine::remote_gate`, `initial` branch (`squeal-engine/src/assembly/remote/mod.rs:186-212`): `ledger.head().dirty && listing.dirty_matches(wake::relevant)` is true for ` M squeal.config.json`, so it calls `start_background`. That leads to Legacy `Pool::wake` → `connect_wakes` → `Lane::connect_now`, which connects on a background thread. The call comes from `Driver::step_at`, the first drive step after `squeal start`. It is not explicit start handling, a hook, discovery or a delayed task. | verified by experiment (temporary tracing with backtraces) |
| 3 | Fixture or product? | Fixture. The dirty start must wake under D14.3; a committed config never contacts SSH. | verified by experiment; contract read in docs |
| 4 | Is a legitimate dirty wake ever lost when `ssh.log` is absent? | No. All 40 dirty runs (16 traced, 24 untraced) reached the fake SSH with 8 calls. `ssh.log` was absent at line 73 only because the call came later. All 32 traced `initial` gate checks had a head (`head_dirty=Some(..)`), so `initial` was never spent without the head. | verified by experiment |
| 5 | Same as the earlier 1,500 ms failure? | No. In every measured Stop call (78 across dirty and clean) Stop returned in 13–132 ms. The connect runs off the engine thread. That failure's cause is still not established. | verified by experiment (durations); read in source code (threading) |
| 6 | Compared with `squeal--v0.1.812` and 021 | TS behaves the same by contract. `wake-hint.ts` `RUNNER_CONFIG` includes `squeal\.config\.json` ("Squeal's own config is one too"), and `runner-wake-open.ts` `owedAtStart` wakes during the start. Spec 021 has no dormancy rule at this commit; 026 D14 governs. TS was not run. | read in source code; read in docs |

## Findings

**Paired control** (traced, 8 reps per case per Node, polled 12 s after Stop):

| Case | `git status` at start | Initial gate | Woke | SSH calls | First SSH after Stop returned |
|---|---|---|---|---|---|
| dirty (as the test) | ` M squeal.config.json` | 16/16 `dirty=true` | 16/16 | 8 each | +19 to +180 ms |
| clean (config committed) | empty | 16/16 `dirty=false` | 0/16 | 0 in 12 s | none |
| clean, then edit `x.test.mjs` after Stop | empty | 16/16 `dirty=false`; edit gate `dirty=true` | 16/16 | 8 each | +312 to +532 ms |

Capturing the backtrace adds about 70 ms before the wake, so traced dirty runs never failed at line 73. **Untraced timing** (probe timestamps only, product unchanged):

| Node | Dirty runs failing at line 73 | Woke | First SSH after `squeal start` returned | First SSH minus Stop end | Clean: SSH calls |
|---|---|---|---|---|---|
| 26.13.0 | 9/12 | 12/12 | 97–355 ms | −129 to +88 ms | 0 in 3 runs |
| 22.19.0 | 5/12 | 12/12 | 56–129 ms | −13 to +42 ms | 0 in 3 runs |

Every failing run had its first SSH call before Stop returned, and every passing run had it after. In this sandbox, SessionStart plus Stop take 50–300 ms of hook work, about as long as the connect thread takes to reach `ssh`. That is why the rate swings between machines and load (3/6, then 0/6 in 369). The first call runs a `node -e` script that uses `fs`, `path` and `crypto` (first 80 characters recorded). All 48 traced SessionStart calls printed `registered`.

**Sibling check.** `prestarted_remote_delivers_an_automatic_failure_to_agents` shares `start()`. A sandbox copy on a committed config passed 6/6 (3 per Node, 2.6–3.9 s). Each run asserted no SSH contact before the edit and contact after it, and delivered the failure to Claude Code, Antigravity and Codex. So committing the config does not break it.

**Origin.** The dirty `start()` came in with the test in `e038d01cfb` (2026-12-20). No product change since then explains the failure.

## Recommendation for Squeal

1. **Repair owner: test fixture only**, `start()` in `rust/crates/squeal-cli/tests/daemon/remote.rs`. Commit the lookup-only config before `squeal start` (or give `seed()` the config text), and assert `git status --porcelain` is empty as a precondition. Do not weaken line 73.
2. **Deterministic dormancy assertion.** On a clean fixture, a later regression that woke the remote at start would race again instead of failing red. Pair line 73 with a fact that does not depend on timing. One option is a `squeal status` snapshot, which is not a wake (D14.5) and names the remote dormant. The other is a bounded settle after Stop, which the 12 s clean control supports. This option is inferred; only the 12 s absence window was run.
3. **Keep the 1,500 ms Stop guard as it is**, independent of this. It held on both fixtures here.
4. **Add the contract as a positive check.** Keep a dirty-start case that waits (bounded) for the fake SSH call and never asserts its absence. It pins D14.3's owed-at-start wake in Rust. I found no such Rust test in the engine and daemon remote test files I searched.

## Open questions

- The earlier 1,500 ms Stop failure under parallel load is not explained. The dirty wake's 8 background fake-SSH processes add load during Stop. Whether that contributes is not determined, because it was not run under load.
- TS 0.1.812 was not run on this fixture. Its D14.3 behaviour is read in source only.
- The status-snapshot form of the dormancy assertion in recommendation 2 was not run.

## Sources

- `rust/crates/squeal-cli/tests/daemon/remote.rs:51-75`, `tests/daemon/mod.rs` `seed()` (`e02f4f0e07`).
- `rust/crates/squeal-engine/src/assembly/remote/mod.rs` `remote_gate`, `wake_remote`; `assembly/remote/wake.rs` `relevant`; `squeal-remote/src/daemon_lane/pool.rs` `wake`, `connect_wakes`; `squeal-remote/src/lane/lifecycle.rs` `connect_now`; `squeal-remote/src/ssh/mod.rs` `command`.
- `squeal--v0.1.812:docs/specifications/026-tiered-and-cloud-execution/spec.md` D14.3 to D14.5; `squeal--v0.1.812:src/core/scheduler/wake-hint.ts`, `runner-wake-open.ts`.
- `docs/specifications/032-rust-core/research/beta-5-validation.md`, 032-369 and the Claude Code PostToolBatch watchdog paragraph (the 1,500 ms runs).
- Boat runs above, sandbox `bx_3xc64qu3`, deleted.
