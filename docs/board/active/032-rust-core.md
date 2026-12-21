# Open rows: Feature 032: Rust core

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/032-rust-core.md`.

## Feature 032: Rust core

Spec folder `specifications/032-rust-core/` (stage: approved 2026-12-11; ADR `decisions/0006-rust-core-rewrite.md`). Research: `research/frozen-store-and-keys.md`, `research/wire-and-cli-contracts.md`, `research/toolchain-and-platform.md`. Waves 0 through 7, Wave 7q (Slices 7q-a `6bc604c9dc`, 7q-b `dd3e5622da`), Wave 8 (8a `2929ac3b65`, 8b `fc680ea63a`), Wave 9a (import graphs and `squeal impact` `ba2b358e8d`), Wave 9b (native `tree-sitter` complexity, bounded keeper listings `032-27`, and `lint` `351cb4eacd`), Wave 9c (`squeal checks` `032-56`/`032-256`, `squeal-ci` `032-24..26`, folded `018-75`, and removal of all 5 Wave 9 `KNOWN` gaps `a985551d8a`), Wave 9.5 (Native Rust remote execution: 9.5a `5802963739`, 9.5b `01f7e27a84`, 9.5c `127ef8c7e0`, 9.5d `b7c6869eb3`, coordinator `023ea3a6`), and Wave 10 (Correctness Gate: 10a `a48cc621e5`, 10b `33bdbe535e`, 10c-1 `2c43164ea9`, 10c-2 harness `1ef4927412`, Perf v1-v5 `96a60ba412`, paired boat.dev scorecards & closeout, coordinator `a6e23fe7`) landed on `main`. Stopped cleanly after Wave 10 (2026-12-18); Waves 11 and 12 await the final release coordinator after human review. `rust-parity` rows (spec D3, D13) go under their own heading below as TypeScript fixes arrive.

No active Wave 0 through Wave 11 rows remain (`032-304` through `032-347` archived, plus `032-323` archived in pre-Wave 11 and `032-57` archived in Wave 11a-3); zero `rust-parity` rows remain open. Wave 11 is complete on `main`; beta release publication (`squeal--v0.2.0-beta.1`) and Wave 12 (TS core deletion & stable cutover) await the human.

### Carried after Wave 10 (coordinator `a6e23fe7`)

- **Wave 10 complete (`032-304`..`032-322` archived):**
  - **Kit K1-K10 & CLI parity (`a48cc621e5`, [wave-10a-r6.md](../../specifications/032-rust-core/reviews/wave-10a-r6.md) PASS):** all 69 kit forms across `vitest`, `node-test`, `jest` 29/30, and `pytest` 3.10/3.13 scored **66 PASS / 3 KNOWN (Vitest 011 C12 only) / 0 FAIL / 0 UNEXPECTED PASS** on both Node 22.19 and 26.13, plus **315/315** `SQUEAL_BIN` CLI parity passing on both Nodes with zero new gaps beyond Wave 11 (`COMMAND_PATH_GAPS`) and Wave 12 (D8 store migration) in `test/contracts/binary-gaps.ts`.
  - **Carried Wave 7, Wave 9.5d, and `032-321b` host proofs (`33bdbe535e`, `4ee0dfd0cb`, [wave-10b-host-evidence.md](../../specifications/032-rust-core/research/wave-10b-host-evidence.md)):** closed Wave 7 `S1`, `R2-S2`, `032-253` producer metadata, oversized policies (155,000-`w` release proof `116.6 s`/`114.2 s`, `cleanupFailures = 0`), real Pi RPC & OpenCode 1.18.35 release proofs (`waitMs=0` and `1500`), and Wave 9.5d `beside:` concurrent edit dispatch & command-hold stop.
  - **4-surface live daemon e2e (`2c43164ea9`, [wave-10c-1-r6.md](../../specifications/032-rust-core/reviews/wave-10c-1-r6.md) PASS):** live daemon loops proven end-to-end on both Node 26.13 and 22.19 for **`oxlint 1.90.0`**, **`ESLint 10.13.0`**, **`complexity`**, and **`CRAP`** (incl. local Vitest coverage mapping and warm peer-result reuse).
  - **Paired boat.dev scorecards at landed Perf-v5 `96a60ba412` vs TS `ace84ed8f3` (`--profile oxlint --steps 24 --repeat 3`, AMD EPYC, Node 26.13.0, 18/18 runs `Correctness: PASS`, in `bench/results/TREND.md`):**
    - `ref` (`2026-12-18-ts-ace84ed8f3eb-vs-rust-96a60ba412a8-default-AMD-EPYC-2`): Rust **88** vs TS **91** (`-4% noise`), `cmd.start.main` `-92%`, `cold.publication` `-58%`, `cmd.status.p95` `-52%`, `idle.rss` `-57%`, `code WAL` `-81%`, `0` long writes.
    - `wt-3` (`2026-12-18-ts-ace84ed8f3eb-vs-rust-96a60ba412a8-default-AMD-EPYC-3`): Rust **90** beats TS **69** (`+30%`), `warm.ready` `-98%`, `cmd.start.main` `-79%`, `verdict.p50` `-17%`, `broad` `-14%`, `idle.rss` `-57%`, `Stop +420s.rss` `-89%`, `Stop +120s` WAL `-100%`, `0` long writes vs `7.7`.
    - `size-l` (`2026-12-18-ts-ace84ed8f3eb-vs-rust-96a60ba412a8-default-AMD-EPYC`): Rust **63** beats TS **60** (`+6%`), `0` hook timeouts on 4,000+ files (`preToolUse.max` `627 ms`, `postToolBatch.max` `1,611 ms`, `stop.max` `1,314 ms`), `peak.rss` `-34%`, `peak.pss` `-42%`, `idle.rss` `-56%`, `cmd.impact.s` `-78%` / `rss` `-92%`, `code WAL` `-84%`, `longWrite.maxMs` `-52%`.
    - `wt-6` baseline note: TS `ace84ed8f3` crashed `2/2` times during idle (`Error: lost daemon during idle` on 8 GB AMD EPYC boat VMs in Runs 4 and 5) before Rust `wt-6` ran.
- **Wave 11 handoff checklist (for final release coordinator):**
  - Wire remaining unported CLI commands from `src/cli/main.ts` into `squeal-cli`: `start`/`stop`/`run`/`retry`/`hold`/`exec`/`warmup`/`remove`, `status <path>`/`--wait`/`--at`, `code gate`, `lint`, `proof`, `failures`, text `ps`, `init`/`setup`/`update`, `hook`, and harness `status`.
  - Complete `032-57` (public `start` live handoff); `032-323` (Spec `019 D5` commit-report producer and bounded `HEAD`-move sync) landed in pre-Wave 11 (`61bb3d82c6`, `reviews/pre-wave11-032-323-r4.md` PASS).
  - Retire `squeal-dev` / `private-pair` (`D4`), ship static `musl` Linux binaries (`x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` with `JEMALLOC_SYS_WITH_LG_PAGE=16` + ARM64 CI smoke test) alongside macOS binaries, and implement confirmed hard-cutover UX in `squeal update` and `install.sh`.
  - Investigate pre-existing intermittent macOS CI flake in `rust/crates/squeal-cli/tests/remote/pools.rs:59` (`daemon_owns_sleep_until_settled_and_only_none_falls_back`, Unix socket `Invalid argument (os error 22)`).

### Carried after Wave 9.5 (coordinator `023ea3a6`)

- **Wave 9.5 complete (`032-291`..`032-303` archived):** Slice 9.5a (`5802963739`, `reviews/wave-9.5a-r3-addendum.md`, `askSeq: 1462`/`1789`), Slice 9.5b (`01f7e27a84`, `reviews/wave-9.5b-r2-addendum.md`, `askSeq: 2957`), Slice 9.5c (`127ef8c7e0`, `reviews/wave-9.5c-r3-addendum.md`, `askSeq: 4427`/`4721`), and Slice 9.5d (`b7c6869eb3`, `reviews/wave-9.5d-r4.md` PASS, `askSeq: 6922`/`7479`) landed on `main` with zero TypeScript `src/` or `plugins/` edits and zero live user store writes.
- **Open Question #4 settled (2026-12-15, human, task `152e8132`):** ship static `musl` Linux binaries (`x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl`) in Wave 11, with two explicit Wave 11 guards: (1) set `JEMALLOC_SYS_WITH_LG_PAGE=16` for `aarch64-unknown-linux-musl` and run a real binary smoke test on `ubuntu-24.04-arm` in CI; (2) keep pure-Rust TLS (`rustls` + `ring` + macOS-only `security-framework`, zero `openssl-sys`/`native-tls`/`aws-lc-rs`/`tokio`/`reqwest`/`hyper`) across Wave 10+.
- **Wave 11 cutover wiring notes for remote execution:**
  - Unify `squeal-cli` `pools sleep` (currently speaking TS per-worktree NDJSON with direct `reattach`+`sleep` fallback) with the public Rust clone daemon's `Request::Remote` tag-13 transport (`squeal-daemon/src/socket/remote.rs`), and check `sleep.rs` realpath hashing vs TS `worktreeIdFor(realpathSync(root))` for removed worktrees (`032-303` R1 note).
  - Wire the tested standalone `squeal-cli` `exec_ssh` and `outage_text` modules into the shipping `exec`, `hold`, `retry`, `wait`, and `proof` CLI dispatchers, and verify the real shipping launcher binary handles `remote-tunnel agent37 <id>` cleanly (matching `squeal` and `squeal-dev`).
  - Pre-Wave-10 quality cleanup (`Q6`–`Q10`, `S3`–`S8` from `quality/2026-12-5.md`), Wave 10 kit/benchmark gate (paired against tuned TS baseline), Wave 11 packaging/`032-57`/`D4` (`squeal-dev` retirement)/cutover UX, and Wave 12 cutover release belong to the final release coordinator.

### Carried after Wave 7 (coordinator `4987e069`)

Pause for human inspection and a separate daemon subtraction pass. Waves 8 and 9 await new dispatches in smaller landable slices. No release, live store writes or public launcher. See `specifications/032-rust-core/status.md`, `tasks/wave-7.md`, the Wave 7 reviews and `quality/2026-12-4.md` (Q3 belongs with mixed hosts).

- Use explicitly initialized disposable clones. Read `rust/crates/squeal-daemon/src/bin/squeal_dev/hook/NOTES.md`, the daemon's `src/service/NOTES.md` and `tests/hook_process/history/NOTES.md`. Preserve the owner, registration, generation, turn and original deadline. Do not retry an ambiguous mutation. No waiting on Git under a transaction. The scratch stores are not one atomic commit. Crash prefixes can be unusable.
- S1: keep launch contention distinct from a busy private writer. A Claude waiter can exit silently while launch owns the lock, unlike the TypeScript polling loop. Before cutover test an already idle consumer, real launch then Ready with a failure at the saved key and no new prompt. Resolve waiting before a pin without treating contention as absence, rebinding or replaying. Registration alone does not prove a missed wake.
- Audit payment independently of displayed text. Lost output can spend a policy-only hold but leave a delta owed even when both clipped reasons are identical. Keep UTF-16 cuts separate from the 1 MiB encoded reply and seed limits. Oversized policies, Pi synchronous rejection, OpenCode wake races and the 500 ms debug misses need explicit host evidence before cutover. No waiver under D15.
- Preserve provenance and freshness: a stopped match is not a current claim. Require the exact producing row as well as local history before attributing time or caller. The scratch producer lacks tier-start loads and same-key flip notes. Missing notes cannot prove no earlier pass (011 C5). See `research/wave-7-producer.md`.
- Keep the two Slow admission boundaries separate (`research/wave-7-slow-ci.md`). Serialize competing live requester pin reads before checkout, not lifecycle mutations. After checkout, preserve one pinned Groups request through terminal publication, including unready discovery and intermediate ready states. Recheck the nonce, policy, consumer and deadline before dispatch. Neither boundary permits replaying Busy or another submission.
- For tests that immediately reacquire a private guard, a sibling fork can retain a descriptor until exec even with close-on-exec. Use the existing exact-child proof (`squeal-daemon/src/test_isolation.rs`). Prepare fixtures before starting Fast. Keep the same start through reentry. The earlier eight-thread dispatch failures remain unexplained. See the [final review](../../specifications/032-rust-core/reviews/wave-7-r4.md).
- R2-S2: before cutover, exercise first Slow Poll against Fast Admit's separate prior comparison after bind, in both orders. 263 covers EnginePreflight, not this cut. No demonstrated lost hold here.
- Wave 9.5 roadmap (human decision 2026-12-14, task `152e8132`): after Wave 9 lands on `main` and before Wave 10's kit/benchmark gate, add native Rust remote execution in 3 to 4 small landable slices covering `src/core/runner-host/remote/` (SSH transport and tunnels, Proxmox/boat.dev/SSH providers, machine leases/claims/pool router, git/tar/blob-cache tree sync, remote install/disk checks/dormant-wake/coverage pull, and `squeal remote` CLI commands). Do not start Wave 9.5 in coordinator `d21c1c3e`.

### Still relevant from earlier waves

See `quality/2026-12.md`, `quality/2026-12-2.md` and `quality/2026-12-3.md`. D14 settles the environment and VT decisions. Notes the next briefs must carry (details in `specifications/032-rust-core/status.md`):

- Read `reviews/wave-6-r3.md` and `rust/crates/squeal-daemon/src/service/NOTES.md`. `squeal-dev` is a private driver, not a shipping command. Use only explicitly initialized scratch clones. Supply the worktree environment again on registration. Pin both server and registration across waits. Never replay a mutation on an ambiguous reply. A quiet owner has no current claim. Require a fresh view and verify actual outcomes.
- 032-57 stays open. `squeal-daemon/tests/live/NOTES.md` maps 12 vectors to real launch and socket operations. Still prove the public `start` record, claim, predecessor-only stop, timestamps, version, output and exit, including no extra waiter or residual claim.
- Keep the lifetime guard through socket and writer shutdown. Linux user scope is separate from the `setsid` fallback, which does not move cgroups. Avoid unrelated forks in a future launcher holding a claim: a child can keep a close-on-exec lock until exec. A socket with unsafe mode is not evidence of absence.
- D14: #379 tracks the replacement patch exception. Triage decides timing relative to cutover. The original hard-link edits are covered.
- Preserve exact snapshot evidence and acknowledgements, including unnumbered changes. Withdraw invalid keys in the transaction, not at a later refresh. Never wait for external work inside a transaction. Keep u32 path ids and metadata digests. The SQLite errors the reader does not map are not proven unreachable. `worktree_exits` applies to one engine, not the clone.
- Wave 6 R2 S1: 032-81 now fences cold growth by project only when the scan proves membership. A pending unnamed host such as Vitest keeps the full fence. Keep the growth, first-offer and config-switch controls in `squeal-engine/src/assembly/NOTES.md`. Two Local slots are not a hard execution cap: Unleased edits count against later grants.
- 032-71: compare the [first smoke](../../specifications/032-rust-core/research/wave-6-smoke.md) with the [repeat after repairs](../../specifications/032-rust-core/research/wave-6-smoke-r2.md). Time the first publication separately from the first result. Identify transient children and idle writes. Wave 10 needs a matched launcher benchmark with code and lint work.
- Later: older code and lint stores stay `KNOWN` gaps until cutover (D8, Wave 12). The command path that harness lines print is decided at cutover (D12 Wave 11; three `KNOWN` gaps on both binaries). All Wave 8 and Wave 9 `rust-parity` rows (`032-24` to `032-28`, `032-56`, `032-256`) landed; only `032-57` remains for Wave 11.
- Running commands: path lists go to git on stdin or under a byte bound, never unbounded argv (rows 032-24, 032-27, 032-28, 032-29 all landed). `squeal-exec` copies Node's `execFile`/`spawnSync` exactly, so a `docker` or `git` that ignores SIGTERM hangs TypeScript and Rust alike. A bounded wait belongs in both, as a TypeScript fix plus a rust-parity row.
- Accepted exceptions: the local time zone under a `TZ` Node rejects (`squeal-zone` NOTES), and `compare_utf16`'s private-use clamp next to a lone surrogate (`squeal-code` NOTES).
- Known divergences recorded in NOTES: `ps-source`'s `tree.ts` drops a BOM; `ps-model` deep JSON and a lone-surrogate escape in store values. Text `ps` (without `--json` or `--locks`) exits 2 in this build.
- TypeScript wording bug: `src/core/ps/work.ts` prints "its record, token and last use are has a format this release does not know"; a maintenance fix regenerates six lines of `test/contracts/ps-snapshot/`.

### Wave 11: Complete (`032-334` through `032-347` and `032-57` archived)

All Wave 11 rows have landed on `main` (Waves 11a-1 `a8d26a0f1d`, 11a-2 `48ad46188b`, 11a-3 `4a5da459c4`, 11a-4 `65d9c42bdc`, 11b `7f8905587d`, 11c `2866f637a4`). No active Wave 11 rows remain; see `specifications/032-rust-core/status.md` for exact landing SHAs, 4-target release bundle measurements, non-blocking follow-ups (`wave-11c-r11.md` S1 Darwin per-PID `ps`/`lsof` `!alive(pid)` guard, `install.sh:1140` registration-row validation, PR #367 OpenCode overlap), and the human release sequence for `squeal--v0.2.0-beta.1`.

### rust-parity: TypeScript fixes the Rust port must carry (spec D3, D13)

Each row names a TypeScript behaviour fix or pre-cutover parity producer that the Rust port must carry and the cases both implementations must pass. All `rust-parity` rows (`032-24` to `032-28`, `032-56`, `032-57`, `032-256`, and `032-323`) have landed and are archived.

### Beta.5 follow-up R6 (2026-12-21, human decision 11468)

[Brief](../../specifications/032-rust-core/tasks/beta-5-r6.md). R5 remains blocked. No release authorization.

| Task | Status | Scope | Done when |
| --- | --- | --- | --- |
| 032-348 | planned | Bounded fourth wait repair. | Prove delayed Status and deadline boundaries with fresh evidence and bounded work. |
| 032-349 | planned | Native hook budgets and cold registration. | Separate watchdog and registration causes. Prove timely calls without lost notifications. |
| 032-350 | planned | Concurrent status at a commit. | Account for the unknown after joining two requests and fix any demonstrated admission defect. |
| 032-351 | planned | Investigate native broad edit throughput and busy discovery. | Bound queue, discovery and execution costs and identify a measured repair with CPU and memory evidence. |
