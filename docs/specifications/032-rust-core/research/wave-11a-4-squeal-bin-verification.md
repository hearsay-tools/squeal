# 032-343: shipping binary verification

Linux, 2026-12-19. Row base `700fd8a668`, implementation through `0244cf6e71`.
The release CLI is `0.1.812`, SHA-256
`3c275a2d5828c31b4729717e2bdc92b5367ac57686642bfeae4328f75bfcc32a`.
No full Vitest suite, benchmark cells or boat.dev runs. All test stores and
homes were disposable. The two additional subprocess probes below are red.

## Builds and daemon checks

From `rust/`, with isolated `HOME`, `TMPDIR`, `XDG_RUNTIME_DIR` and
`GIT_NO_REPLACE_OBJECTS=1`. All commands here exited 0.

```sh
cargo build --release --locked -j 2 -p squeal-cli --bin squeal
cargo build --release --locked -j 2 -p squeal-cli
test ! -e target/release/squeal-dev
cargo build --locked -j 2 -p squeal-cli
test ! -e target/debug/squeal-dev
cargo build --locked -j 2 --features squeal-daemon/daemon-allocator
test ! -e target/debug/squeal-dev
cargo tree --locked -e normal -p squeal-cli --prefix none --color never
cargo fmt --check
cargo clippy --locked -j 2 --features squeal-daemon/dev-harness --all-targets -- -D warnings
cargo test --locked -j 2 -p squeal-daemon --features dev-harness --lib scratch::live
cargo test --locked -j 2 -p squeal-daemon --features dev-harness --test store_and_engine -- scratch:: --test-threads=1
```

The absence checks preceded harness builds. The allocator-only build warned
about unused `squeal-status` in the daemon manifest. Normal CLI tree:
`rustls v0.23.49`, `tikv-jemallocator v0.8.0`, zero `openssl-sys`, `native-tls`,
`aws-lc-rs`, `tokio`, `reqwest` or `hyper`. Live sidecar tests: 3 passed,
0 failed, 450 filtered out. Scratch integration: 6 passed, 0 failed, 210
filtered out. Consecutive detached inodes are simulated, not an ARM run.

## Both Node versions

From the repository root with each Node first on `PATH` and the same isolation
as above. `SQUEAL_PEER_NODE` names the other Node executable for `hook_process`.

```sh
export SQUEAL_BIN="$PWD/rust/target/release/squeal"
pnpm exec vitest run --maxWorkers=2 test/contracts/cli/
pnpm exec vitest run --maxWorkers=2 test/cli/start-handoff.test.ts test/harness/hooks.test.ts test/kit/driver.test.ts test/kit/plan.test.ts
pnpm exec vitest run --maxWorkers=2 test/bench/
node --test --test-concurrency=1 rust/shims/{client,pi,opencode}/*.test.mjs
SQUEAL_BIN="$PWD/rust/target/debug/squeal" pnpm exec vitest run --maxWorkers=2 test/bench/
SQUEAL_BIN="$PWD/test/contracts/cli/squeal-ts.sh" SQUEAL_BIN_KIND=typescript pnpm exec vitest run --maxWorkers=1 test/contracts/cli/cli.parity.test.ts -t 'cli/status-text-(codex-bundle|pi|opencode-session)$'
(cd rust && SQUEAL_NODE=$(command -v node) cargo test --locked -j 2 -p squeal-daemon --features dev-harness --test store_and_engine -- kit:: --ignored --test-threads=1)
(cd rust && cargo test --locked -j 2 -p squeal-daemon --features dev-harness --test hook_process -- pi:: opencode:: --ignored --test-threads=1)
```

| Check | Node 26.13.0 | Node 22.19.0 |
| --- | --- | --- |
| CLI contracts, 5 files including 298 parity cases | 315 passed | 315 passed |
| In-process start handoff / hooks / kit driver / plans | 12 / 22 / 21 / 8 passed | 12 / 22 / 21 / 8 passed |
| Bench, 12 files, release | 78 passed | 78 passed |
| Client / Pi / OpenCode, synthetic sockets | 93 passed, 0 skipped | 93 passed, 0 skipped |
| Bench, 12 files, debug | 78 passed | 78 passed |
| TS wrapper command paths | 3 passed, 295 skipped | 3 passed, 295 skipped |
| Rust kit journal matrix | 1 passed, 215 filtered | 1 passed, 215 filtered |
| Pi / OpenCode hook processes, both pin orders | 9 passed, 89 filtered | 9 passed, 89 filtered |

`SQUEAL_BIN` does not redirect TS imports. The 63 in-process tests do not
launch Rust. The Rust kit consumes the exported plans on the engine, not via
CLI subprocesses. Both runs printed `K1-K10: 66 PASS, 3 KNOWN (Vitest K4/K5/K10, 011 C12), 0 FAIL, 0 UNEXPECTED PASS`.
The hook process tests exercise the opt-in internal harness.

The parity judge rejects unexpected passes. The nine Rust D8 older-store
cases stay until Wave 12. `COMMAND_PATH_GAPS` still applies to **both**
binaries: Codex without a plugin root, Pi and OpenCode render commands with
the actual executable or bundle path. Neither the committed bundle wrapper
nor the native CLI runs from the reference TS source path. These three
stdout differences were checked separately with the TS wrapper. No gap edits.

The new shipping smoke started a real clone, ran its one-test checkpoint,
read status, invoked Claude Code SessionStart, waited on a source edit and
checked the selected test and all three writers before stopping. An initial
fixture with the entire dependency directory symlinked returned EOF on the
checkpoint. The final fixture uses a real directory, a Vitest package link
and the benchmark's config shape. No CLI fallback. `Request::Stats` is tag
**7** with null parameters, not tag 10 (hook lifecycle). `scratch/socket.rs`
uses XDG then canonical `/tmp/squeal-<euid>`; the client also supports a
clone-local endpoint. The pathless status daemon field can read `down` on a
live Rust clone, so the bridge checks active registrations via Stats. Named
waits without lint need a separate same-blob, same-revision Oxlint witness.
`preStop` excludes shutdown writes. No performance or ARM result is inferred.

## Additional release subprocess findings

Both versions, from the repository root with the release `SQUEAL_BIN`:

```sh
pnpm exec vitest run --maxWorkers=1 test/cli/warmup.test.ts -t 'exits 1 on known failures, every test file current'
pnpm exec vitest run --maxWorkers=1 test/harness/work-per-call.test.ts
```

- Warmup: **1 failed, 8 skipped** per Node. The CLI exited 1 as expected.
  Line 97 expects a checkpoint ID and failure count on the same line. Rust
  printed `Checkpoint completed at revision 0: 6 of 6 test files done`, then
  `Known failures: 1 (1 test); all 6 test files current` and the failing test.
- Work per call: **1 failed** per Node. Start exited 0, then line 122 failed
  with `daemon ready not met in 60000 ms`. `test/daemon/helpers.ts:278`
  pings the TS worktree socket, not the native clone socket. The later Node
  SQL/file instrumentation would not measure native calls. No limit changed.

## Repository checks

`pnpm run lint` exited 0: 5527 files, 3 warnings, 2 infos outside this row.
`pnpm run typecheck`, `bash -n bench/boat-run.sh` and `git diff --check`
exited 0. `pnpm run check:private` exited 1 on the inherited wave brief
`tasks/wave-11a-4.md:12` only (the rule's own quoted example). The row-only
scan `pnpm run check:private 700fd8a668` passed. The local denylist was empty.
Squeal's changed-path wait had no overall verdict for unselected workflows,
docs, `bench/session.mjs`, Rust and shim files. All 13 selected files were
current. The quiet wait had no failures or pending work and one unrelated
baseline unknown, `test/checkout/left-under.test.ts`.
