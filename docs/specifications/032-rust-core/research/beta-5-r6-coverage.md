# R6 coverage barriers (032-380)

**Verdict: setup, not an R6 regression.** The four `registration::coverage` timeouts at `coverage.rs:105` come from `SQUEAL_NODE` naming a symlink. On a default Boat, `/usr/local/bin/node` links to nvm Node 24.22.1. The gated test mapper compares `process.execPath`, which Node reports as the resolved binary, with the literal `SQUEAL_NODE`. The gate throws, the mapper never writes `../started`, and the test waits out its 15 s poll. With the canonical executable, all six tests pass on Node 26.13.0 and 22.19.0 at R6 `ee03c09f67`.

Examined: `ee03c09f677484c1196a6559614bdac4a7523f45` (contains 365 through `77faf55613`), committed `plugins/claude-code/dist`, `pnpm install --frozen-lockfile` (pnpm 12.15.0), Cargo 1.100.1. One default Boat sandbox (`bx_x7t5mqda`, 4 vCPU, BogoMIPS 8583.8), created 10:56Z and deleted 11:07Z on 2026-12-21.

## Questions answered

| Question | Answer | Tag |
|---|---|---|
| Where is the first failure? | `started()` (`coverage.rs:103-107`) polls for `repo.root/../started` for 15 s. Only the gated `cli/coverage-map.mjs` writes that file. All four failing tests call `gated()` then `started()`. The two passing tests do not use `gated()`. | read in source code, verified by experiment |
| Setup, baseline or R6? | Setup. The same Node 26.13.0 binary passes 6/6 when named canonically and fails the four tests through a symlink. Node 24.22.1 named canonically also passes 6/6, so the version did not cause it. | verified by experiment |
| Role of `EXPECTED_NODE` | `gated()` sets `EXPECTED_NODE` to `s.node`, the literal `SQUEAL_NODE` (`tests/common/engine/mod.rs` `settings`). The daemon launches the mapper with that literal path (`Settings::session_node`, `registration/coverage/worker.rs:81-84`). `process.execPath` in the mapper Worker is the resolved path, so a symlink never matches. | read in source code, verified by experiment |
| Why "with and without 365"? | The cause is in the test fixture and the environment. No scheduler code is on that path. | verified by experiment (HEAD passes), inferred for the pre-365 variant (not rerun) |
| Why was the failure silent? | `map.cjs` runs with `stderr(Stdio::null())` (`worker.rs:117`). The Worker's `wrong Node` error is discarded and the test sees only a missing file. | read in source code |

## Evidence

Each run: `PATH=<node dir>:$PATH SQUEAL_NODE=<path> cargo test --locked -p squeal-daemon --test store_and_engine -- --ignored --test-threads=1 registration::coverage`, from `rust/`.

| Run | `SQUEAL_NODE` | `node -v` | `process.execPath` | Result |
|---|---|---|---|---|
| A | `~/.nvm/versions/node/v26.13.0/bin/node` | v26.13.0 | same | 6 passed, 7.72 s |
| B | `~/.nvm/versions/node/v22.19.0/bin/node` | v22.19.0 | same | 6 passed, 9.88 s |
| C | `/usr/local/bin/node` (Boat image symlink) | v24.22.1 | `~/.nvm/versions/node/v24.22.1/bin/node` | 2 passed, 4 failed at `coverage.rs:105:5`, 67.27 s |
| D | `/tmp/node26-link` -> the A binary | v26.13.0 | `~/.nvm/versions/node/v26.13.0/bin/node` | 2 passed, 4 failed at `coverage.rs:105:5`, 65.80 s |
| E | `~/.nvm/versions/node/v24.22.1/bin/node` | v24.22.1 | same | 6 passed, 22.12 s |

The four failures in C and D: `dropping_registration_stops_and_reaps_the_stuck_mapper`, `later_edit_cannot_rebind_the_held_record_and_mapper_error_never_replays_main`, `legacy_sources_rejudge_after_main_and_complexity_settle_without_a_revision`, `warm_sibling_rejudges_shared_coverage_even_while_quiet`. `failed_code_transaction_drops_only_the_sidecar` and `payload_link_is_not_followed_or_sent_to_node` passed in every run. This is the 52/56 shape 365 reported.

Run F isolated the gate. A Worker evaluating the gate's first line, with `EXPECTED_NODE` set to the launching path, printed `worker error: wrong Node` under `/tmp/node26-link` and `gate passed` under the canonical 26.13.0 path.

A and D differ only in how the path to one binary is spelled. That makes D the discriminating control. The 365 run used `/usr/local/bin/node`, so its 52/56 covered Node 24.22.1 only. It is not evidence for either required Node.

## Recommendation

1. **Runbook, no code (immediate).** Run these ignored tests with `SQUEAL_NODE="$(readlink -f "$(command -v node)")"` and that Node's directory first on `PATH`. Never use `/usr/local/bin/node` on Boat; it is a symlink and the wrong version. Earlier passing reviews (`reviews/wave-10c-1-r2.md` through `-r5.md`) used `$(command -v node)` with nvm first on `PATH`, which is already canonical.
2. **Safe owner for a fix: the test fixture only.** The owner is `gated()` in `rust/crates/squeal-daemon/tests/registration/coverage.rs`. Either set `EXPECTED_NODE` to `s.node.canonicalize()`, or have the gate compare `fs.realpathSync(process.env.EXPECTED_NODE)`. Product behaviour is correct: it launches the pinned path literally, and a symlinked pinned Node (Homebrew, `/usr/local/bin`, nvm shims) is a legitimate user setup. The gate's purpose, proving the mapper runs on the session Node and not some other `node`, survives either change. Optionally, the gate could write its error beside `../started` so `started()` fails at once with the reason instead of after 15 s. This is a repo-local test choice for the coordinator.
3. **Discriminating check for that fix.** Run D must pass after it. A negative check must still fail: `EXPECTED_NODE` pointing at Node 26.13.0 while `SQUEAL_NODE` resolves to 22.19.0.

## Open questions

- **Same pattern elsewhere (inferred, not run).** These fixtures compare `process.execPath` with a literal `LIVE_NODE` taken from the configured Node: `squeal-daemon/tests/hook_process/native/analysis.rs:52,189`, `squeal-daemon/tests/live/fixture.rs:30` and `squeal-engine/tests/live/fixture.rs:30`. They would fail the same way under a symlinked `SQUEAL_NODE`. `squeal-engine/tests/terminal/fixture.rs:25` and `squeal-daemon/src/commands/matcher.rs:24` already use `realpathSync`.
- **Discarded mapper stderr.** In product, a mapper crash shows only as `coverage helper: <status>` and a counted drop. Whether a bounded stderr tail should reach the daemon log is a diagnosability question, not a correctness one. Not examined further.
- The pre-365 scheduler variant was not rerun. HEAD, which contains 365, passes, and the failure reproduces with a symlink alone.

## Sources

- `rust/crates/squeal-daemon/tests/registration/coverage.rs` (`gated`, `started`, the four tests), `tests/common/engine/mod.rs` (`settings`, `wait`, a 15 s `end`), `tests/common/poll.rs`.
- `rust/crates/squeal-daemon/src/registration/coverage/worker.rs:79-117`, `map.cjs`, `src/socket/message/settings.rs:18-20`, `rust/crates/squeal-worktree/src/lib.rs` (`command`: `env_clear`, cwd = root).
- `research/beta-5-validation.md` 032-365 (the original report); `reviews/wave-10c-1-r2.md` (the earlier passing recipe).
- The Boat runs above (`verified by experiment`). The sandbox was deleted. No CI, benchmark, live settings or provider access were used, and no tracked file except this one was changed.
