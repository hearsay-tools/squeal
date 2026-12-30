# 0006. Rewrite the core in Rust, on main, behind frozen contracts and a confirmed hard cutover

Date: 2026-12-11
Status: accepted (the human decided the direction in task `152e8132` and approved this record, 2026-12-11)

## Context

ADR 0001 chose TypeScript on Node to prove the interaction model fast, and named Go or Rust as rejected "for v1" because iteration is slower. The model is proven. What now costs users is the runtime under it:

- **Memory.** A settled idle daemon holds 152 to 363 MiB PSS, and with the code store process 187 to 476 MiB per worktree, on 0.1.786 to 0.1.789 (`specifications/025-performance/research/idle-ram-baseline.md`, boat.dev, Node 26.13). Native malloc memory is 50 to 70% of it; V8 heaps 44 to 160 MiB. Waves 16 and 19 of spec 025 (0.1.789 to 0.1.795) took 12 to 54 MiB off per worktree. The floor is one Node process, one V8 isolate per worker thread and one glibc arena set per worktree, times the number of worktrees.
- **Lock contention.** Daemons of one clone sleep in SQLite's busy wait for about a tenth of their time, and the wait grows with the number of worktrees (021-34 design, section 1: cezar 10.1% with 8 worktrees, this repository 8.8 to 10.0%). One writer per clone removes it. 021-34 found that a Node project daemon on one thread would be slower than today at peak (1.1 to 1.5 cores of main-thread work per clone), so a shared daemon needs real threads.
- **Hook start.** Every hook starts Node and loads a 6 MiB bundle.
- **Node in non-JavaScript repositories.** pytest projects and containers need Node 22.19 or later only to run Squeal.

## Decision

1. **The core moves to Rust.** One project daemon per git clone (`<commonDir>`), detached from the cgroup of the harness that started it, serves every worktree of the clone through one socket (`squeal-<clone>.sock`). Each worktree is an engine with its own explicit environment, temporary directory, watcher, keys and scheduler; nothing reads a process-global environment, cwd or version. One prioritized writer per database. One native binary is the CLI and the shell hooks of Claude Code, Codex and Antigravity; Pi and OpenCode keep thin JavaScript shims that talk to the socket.
2. **The Node runner host stays, for JavaScript runners only.** Vitest, Jest, node:test and ESLint run in today's runner host on each worktree's pinned Node, over today's JSON-line protocol. pytest and the generic and container process hosts move to Rust.
3. **One repository, one branch.** The Cargo workspace lives under `rust/` on `main`. It is not a second repository and not a long-lived branch. It is excluded from the TypeScript build, from `plugins/*/dist` and from Squeal's own complexity and inputs; it has its own CI job, gated on `rust/**` and the shared contract fixtures.
4. **TypeScript `src/` goes into maintenance mode** once the TypeScript rows in flight on 2026-12-11 have landed: bug, provenance and crash fixes only. New features are built in Rust. A TypeScript behaviour fix adds a regression fixture that both implementations must pass and a `rust-parity` row on the spec 032 board.
5. **Frozen contracts.** Until cutover, these change only through a spec 032 row that changes both sides in one landing: the schemas of `store.sqlite`, `code.sqlite` and `lint.sqlite` and their stored encodings; `KEY_FORMAT_VERSION` and every key input; the runner-host wire protocol. They are proven by executable contracts, not by review: golden key vectors generated from TypeScript and checked by Vitest and by `cargo test`; SQLite round trips in both directions; and the black-box suites (`test/cli/`, `test/harness/`, `test/kit/`, `bench/`) run against either binary through `SQUEAL_BIN`, with spec 016's `KNOWN` / `UNEXPECTED PASS` pattern for the gaps not yet closed.
6. **A confirmed hard cutover, no coexistence.** `squeal update` and `install.sh` warn, list the active worktrees and daemons, ask for confirmation (`--yes` for scripts), stop every Node daemon and the store process cleanly with the WAL flushed, swap the binaries and shims, and let the next hook start the Rust project daemon on the existing results. No schema bump; no result is re-run because of the switch.
7. **Retired at cutover:** the store process, the front-desk and store-relay worker isolates, idle-gc, web-tree-sitter WASM, `@parcel/watcher` and the Node daemon bundles.

**Amendment to 6 and 7, 2026-12-30 (032-1170).** The human: "We never updated the codebase to make rust the default option and we never updated the hub to serve it as a regular update."

6. Stable 0.2 is a normal update, not a second command or a choice. On supported machines the first updated entry installs Rust. A hook starts that work outside the hook and says when it is not watching. Finish the groups already running, not every future edit. Stop the old daemons, flush, switch once and keep the stores. A fresh run is acceptable. Two engines on one store are not.
7. Do not ship a TypeScript engine in stable 0.2. Keep the names that existing launchers import, the fixed Codex adapter and seed, the harness shims and the Node runner host. On supported machines only an explicit rollback may use a verified previous installation retained on the user's machine. Unsupported hosts stay on their existing installation. A missing download is not a rollback. See [the release checks](../specifications/032-rust-core/tasks/032-1170.md).

## Alternatives considered

- **Keep tuning TypeScript.** Spec 025 continues and its fixes stay worth landing, but it moves tens of MiB against a floor of hundreds per worktree. It does not give the project daemon threads.
- **A Node project daemon with a worker thread per worktree** (021-34 option 4). It removes the lock waits, but each worker thread is another V8 isolate (30 to 60 MiB), so the memory gain stays at 3 to 8%.
- **A separate repository or a long-lived branch.** Rejected: drift. Every TypeScript fix would have to be ported by memory, and the contracts could not run against both sides in one CI run.
- **Running both versions side by side after cutover.** Rejected by the human: two writers of different versions on one store, two daemon kinds in `squeal ps`, and step-down rules for both. A confirmed stop is simpler and honest.
- **Go.** A single binary and fast builds, but a garbage-collected heap again, and no `oxc` or native tree-sitter bindings of the same maturity.
- **Rewrite the runners too.** Rejected: Vitest, Jest and node:test run inside Node by nature; Squeal adapts proven tools (vision, principle 5).

## Consequences

- Two implementations live on `main` until cutover. The contracts are what keeps them one product; a change to a frozen surface without its contract update fails CI.
- Contributors need a Rust toolchain for `rust/` work. TypeScript work needs nothing new.
- New features wait for the Rust core or are built there first; the TypeScript version gets fixes only.
- Cutover is one release that stops running daemons after a prompt. A user who declines keeps the TypeScript version until they accept.
- The release, plugin packaging and `install.sh` grow per-platform binaries (`linux-x64`, `linux-arm64`, `darwin-arm64`, `darwin-x64`).
- ADR 0001's choice of TypeScript is superseded for the core by this record when the cutover ships; its runner and harness choices stand. ADR 0002's store decision stands, with `node:sqlite` replaced by a Rust SQLite library on the same files.
