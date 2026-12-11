# Specifications

One folder per feature or subsystem. Folder name is `NNN-short-title`, numbered in the order work started.

Each folder contains:

- `spec.md`: the agreed design. Written before implementation, kept current after.
- `status.md`: stage (`draft`, `approved`, `in-progress`, `shipped`, `superseded`), linked issues and PRs, open questions.
- `lessons.md` (optional): what we learned once it shipped.
- `attachments/` (optional): preserved snapshots, sample payloads, logs.

Use `TEMPLATE.md` for a new spec. Reference code by commit hash or PR number; do not paste code that will drift.

## Index

| # | Feature | Stage |
|---|---------|-------|
| 001 | Core validation loop (watcher, revisions, Vitest adapter, state, events, status) | shipped; frozen 2026-10-17 as history, split into 011, 012, 013 (`001-core-loop/split-proposal.md`) |
| 002 | Codex adapter (second harness: hooks, delivery, install) | shipped |
| 003 | node:test runner (second runner: closure, affected selection, results) | shipped |
| 004 | Slow suites by policy (e2e and integration suites at checkpoints) | shipped |
| 005 | Agent adoption (getting agents to rely on Squeal instead of their own test runs) | in-progress |
| 006 | Model evals (a recurring baseline of how models use Squeal) | shipped |
| 007 | pytest runner (third runner: environment, Python module graph, results) | shipped |
| 008 | OpenCode adapter | shipped |
| 009 | Pi adapter (in-process extension: delivery, wake, install) | shipped |
| 010 | CI cost (triggers, docs-only skip, one full Node in shards) | in-progress |
| 011 | Core (observation, keys, scheduling, state, status, store, daemon, policy, adapter contracts; from 001) | shipped |
| 012 | Claude Code adapter (hook events, idle waiter, packaging; from 001 D9) | shipped |
| 013 | Vitest runner adapter (instance, invalidation, closure, runs, gate; from 001 D4) | shipped |
| 014 | squeal ps (every daemon and test process with CPU and memory, the host totals, what should not be up) | shipped |
| 015 | The code squeals (complexity, coverage and CRAP per function, shared between worktrees; opt-in) | approved |
| 016 | Extensions, narrowed: one correctness kit for every runner and the three repeat seams (runner per check, one observed-path write, runner names out of `harness/shared`); public half decided later | shipped (0.1.320) |
| 017 | Lint checks: a project's own ESLint as a live check, one per file (the human, 2026-10-26) | approved |
| 018 | CI and shared results (Squeal in CI, importing CI results, a remote store; the human, 2026-10-31) | research |
| 019 | Run triggers (per-runner run moment, a checkpoint at commit, a Stop that requires every slow test; the human, 2026-11-02) | shipped (0.1.402) |
| 020 | One quality gate: `squeal code --base`, a one-shot pass/fail check of changed functions for pre-PR and CI (#167; the human, 2026-11-09) | in-progress (first slice released in 0.1.423) |
| 021 | Remote store and remote execution (a live shared store and its engine; test runs on another machine over SSH, then on demand; the human, 2026-11-11) | approved; wave 1 building |
| 022 | Selection strategy (an option to re-run a test file by the modules it loaded, beside today's import closure; the human, 2026-11-14) | approved; phase 1 shipped (0.1.496); phase 2 closed, stored lists dropped (022-05, 2026-11-21) |
| 024 | Antigravity adapter (CLI on Linux: hooks, native plugin, install and updates; the human, 2026-11-22) | approved |
| 025 | Performance improvements (source-path status promotion, narrow hook delivery and read-only status, coverage wire and batching, idle daemon and observer tuning, SQLite WAL and write-lock slicing; the human, 2026-11-22) | in-progress (Wave 1 landed in `0.1.600`) |
| 026 | Tiered local checks and cloud sandboxes (cheap checks on edit with heavy tests on demand / pre-PR or over remote providers `ssh`, `command`, and `agent37` EU `vm`; the human, 2026-11-23) | shipped (0.1.616–0.1.623) |
| 027 | Docker execution (per-batch slot isolation and env templating; container runner-host over `docker exec -i` with Node 22.19+, `dev:inode` mount proof, and `build-content` default / `image-id` opt-in keying; the human, 2026-11-26) | approved |
| 028 | Jest runner (Jest 29/30 adapter implementing `RunnerAdapter` and the Spec 016 kit, VM `runtime` observer, multi-project discovery, subprocess then recycled warm host; the human, 2026-11-26) | approved |
| 029 | Proxmox remote provider (built-in Proxmox VE provider for LXC and QEMU clone-from-template lifecycle behind Spec 026's `RemoteMachineProvider` seam; the human, 2026-11-30) | approved |
| 030 | Manual command execution (`squeal exec`: stateless passthrough command holding the daemon, following the `pools.json` stack with crash-safe remote tree sweep, and gating local runs through host `capacity` permits; the human, 2026-12-06) | draft |
| 031 | boat.dev remote provider (dedicated `boat.dev` remote provider behind Spec 026/029's `RemoteMachineProvider` seam; the human, 2026-12-09) | research |
| 032 | Rust core (a Rust rewrite under `rust/` on `main`: one project daemon per clone, one native binary for the CLI and hooks, frozen store, key and runner-host contracts, a confirmed hard cutover; ADR 0006; the human, 2026-12-11) | draft |
