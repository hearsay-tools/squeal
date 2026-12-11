# 032 Rust core: status

Stage: approved (2026-12-11); Wave 0 landed in 0.1.801, Wave 1 in repair after review
Started: 2026-12-11

## Decisions so far

- 2026-12-11, the human (task `152e8132`): rewrite Squeal's core in Rust. Motivation, in order: daemon memory (the TypeScript fixes of 0.1.795 to 0.1.796, task `acd4db1a`, did not move the per-worktree Node floor enough), cross-worktree SQLite lock contention, hook start latency, and Node 22.19 in repositories and containers that have no JavaScript.
- 2026-12-11, the human (task `152e8132`): target architecture. One cgroup-detached Rust project daemon per git clone (`<commonDir>`), serving `squeal-<clone>.sock` with one worktree engine per registered worktree (explicit environment and temp directory, no process-global environment, cwd or version); one prioritized writer per database (`store.sqlite`, `code.sqlite`, `lint.sqlite`) with idle `PRAGMA shrink_memory`; jemalloc or mimalloc; interned path tables; a native watcher (inotify, FSEvents); native tree-sitter; `oxc_parser` and `oxc_resolver`. One native binary for the CLI and the shell hooks (Claude Code, Codex, Antigravity); thin JavaScript shims for Pi and OpenCode. The Node runner host stays for JavaScript runners (Vitest, Jest, node:test, ESLint) on each worktree's pinned Node, over today's JSON-line protocol; pytest and the generic and container process hosts move to Rust. Retired at cutover: the store process, the front-desk and store-relay worker isolates, idle-gc, web-tree-sitter WASM, `@parcel/watcher` and the Node daemon bundles.
- 2026-12-11, the human (task `152e8132`): a confirmed hard cutover. `squeal update` and `install.sh` warn, list active worktrees and daemons, ask for confirmation (`--yes` for scripts), stop every Node daemon and the store process cleanly (WAL flushed), swap the binaries and shims, and start the Rust project daemon on the existing SQLite results with no schema bump.
- 2026-12-11, the human (task `152e8132`): anti-drift rules. The Cargo workspace lives under `rust/` on `main`, excluded from the TypeScript build, `plugins/*/dist` and Squeal's own complexity and inputs, with its own CI job gated on `rust/**` and shared fixtures. TypeScript `src/` goes into maintenance mode (bug, provenance and crash fixes only; new features in Rust; a TypeScript behaviour fix adds a regression fixture and a `rust-parity` row). The store schemas, `KEY_FORMAT_VERSION` and the runner-host wire protocol are frozen and proven by golden key vectors, SQLite round-trip tests and the black-box suites run against either binary through `SQUEAL_BIN`, with spec 016's `KNOWN` / `UNEXPECTED PASS` gap pattern.
- 2026-12-11, the coordinator (`4398b747`): spec number 032. Peer coordinators asked which in-flight rows touch the frozen surfaces: `91cf3136` (011-498), `23b9edd2` (011-497) and `acd4db1a` (025 waves 16 and 19) none; `8cbd81f3` row 025-58 adds a per-worktree `store.sqlite` table (working name `worktree_listing_views`) and may raise `VIEW_ENCODING`; `ee5e5c6c` cand/0.1.797 adds a SIGUSR2 contract to the store process, and planned row 018-106 may extend the runner-host remote messages. The tuned TypeScript idle memory baseline is `../025-performance/research/idle-ram-baseline.md`.
- 2026-12-11, the coordinator (`4398b747`): three `/researcher` topics in parallel (`research/README.md`): `frozen-store-and-keys`, `wire-and-cli-contracts`, `toolchain-and-platform`.

- 2026-12-11, coordinator `8cbd81f3` (progress): row 025-58's `worktree_listing_views` gains a `listed` column (1 a listed directory with identity and view, 0 a path component with identity only); in review on `cand/025-58r4` (`0f836aae75`), exact schema in spec 025 `reviews/025-58-r4.md`. Whichever of 025-58 and Wave 0 lands second regenerates `test/contracts/store/` (spec D3).

- 2026-12-11, the coordinator (`4398b747`): research landed (`b85afa10e7`); spec, ADR 0006, board and Wave 0 brief drafted from it.
- 2026-12-11, the human (card on task `4398b747`): "Approve and dispatch". Slice 1 narrowed to pathless `code` and `status --json` (spec D10; `ps --json` Wave 3, `impact` Wave 9). The freeze is contract-gated (spec D3). TypeScript features: "Check what tasks are currently running - those should be allowed to land. Then we feature freeze." Rule written into `docs/process.md`, "TypeScript maintenance mode". ADR 0006 accepted.

- 2026-12-11, the coordinator (`4398b747`): Wave 0 landed in 0.1.801 at `afef611d1b` (rows 032-01 to 032-04). Review `reviews/wave-0.md` FAIL B1 (the store row dump wrote the observed-set meta rows by hand, so a change to `SharedPaths`' encoding moved no contract); repaired by the coordinator (`ff496ec29c`: the production writers seed them) and re-reviewed PASS (`reviews/wave-0-r2.md`). Row 025-58 landed first, so the contracts were regenerated at integration (`69c8d14162`: `worktree_listing_views` forced, `VIEW_ENCODING` /7), the first use of D3's rule. Candidate CI 48831960636 green after one rerun of a 5 s timeout in `agent37-git-sync.test.ts` (14 of 14 local passes); Rust 48831960487 green on all three runners, cold jobs 20 to 46 s. Not released by this coordinator; the next release ships it.
- 2026-12-11, the coordinator (`4398b747`): Wave 1 (rows 032-05, 032-06) integrated as `cand/032w1` at `1b768ad5d1`; the coordinator moved `squeal-store` to sha2 0.11.3 so the workspace builds one sha2. Review `reviews/wave-1.md` FAIL with five blockers: B1 number text on decimal ties, B2 lone surrogates in JSON, B3 the summary cap splitting an emoji, B4 terminal-colour stripping that differs between Node 22.19 and Node 26, B5 a read-only open creating `-wal` and `-shm`. Ruling on B5: not a blocker. TypeScript's `withStatusStore` read creates the same two files (node:sqlite probe, 2026-12-11) and D8 forbids writes, checkpoints and migrations, not sidecars; the repair adds clean-WAL and active-WAL tests only. Repair brief `tasks/wave-1-repair.md`, one worker (c67f961e). B4's repair makes the pattern an explicit argument; which pattern the Rust daemon uses goes to the human before the daemon wave (open question below). N1's ids half and N4 fold into Wave 2.

## TypeScript rows allowed to land before the feature freeze

Confirmed by every live coordinator on 2026-12-11 (board at `1d75e8c874`):

| Row | Coordinator | State | Touches `src/` |
|---|---|---|---|
| 025-58 directory views | `8cbd81f3` | landing as 0.1.800 (`cand/025-58r5`) | yes; adds `worktree_listing_views` |
| 018-106 a remote run proves declared inputs | `ee5e5c6c` | repair after a failed review | yes |
| 018-95, 018-100, 018-103 | `ee5e5c6c` | draft PR squeal#370, awaiting the human | no (CI workflow, `CLAUDE.md`) |
| 018-96, 018-101 | `ee5e5c6c` | draft PR in Squawk, awaiting the human | no (another repository) |
| 018-45 adoption measurement | `ee5e5c6c` | running | no |

Later on 2026-12-11, `ee5e5c6c` (progress): row 018-107, approved by the human as a correctness fix (`squeal ci record` changed whether tests pass), started in Wave 40; `src/runners/ci-runtime/` only, no frozen surface. A fix, so allowed under maintenance mode in any case.

None in flight: `91cf3136` (011-497, 011-498 released in 0.1.798 and 0.1.799), `acd4db1a` (025-54 to 025-57, 025-63 released; a speed bench of 025-63 runs, and a revert of 025-63 if it shows a slowdown counts as a fix, named to this coordinator first). Triage row `ci-record-child-hooks` is research only; a later change there is a correctness fix and goes to the human as one.

## Open questions

Spec 032, "Open questions" 1, 4 and 5 (environment hash for non-Node runners before Wave 5; musl before Wave 11; a SQLite floor for TypeScript).

From the Wave 1 review (B4): TypeScript's failure fingerprint strips terminal colours with the running Node's pattern, which changed between Node 24.15 and 24.21, so a failure message holding a colon-form colour code fingerprints differently on Node 22 and Node 26. After cutover the Rust daemon computes fingerprints; whether it picks the pattern by the Node that produced the stored failure or uses one pattern and accepts one false "changed failure" for such messages goes to the human before the daemon wave.
