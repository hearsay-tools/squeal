# 032-321: Wave 10c-2 Perf Repair v3 R3

Verdict: PASS

[R2-B2](wave-10c-2-perf3-r2.md) closed. 0 blockers, 0 should-fix, 0 nits.

## Independent verification

- `GIT_NO_REPLACE_OBJECTS=1`, `git rev-parse HEAD`: `75fd899cdc34dc7fcd806089b49cd529eb824585` locally and on boat.dev, matching `origin/cand/032w10c2-perf3-r3`. Both checkouts clean. `git diff --numstat 5281b678ae..75fd899cdc`: three Rust files (`keying/mod.rs` +8, `assembly/edit.rs` +5/-3, `tests/assembly/discovery/edit.rs` +65) plus the R2 review and repair brief. `git diff --check 99283d8fc2..75fd899cdc`: exit 0, no output. No `src/`, `plugins/*/dist/`, Cargo manifest or lockfile changes across that full range.
- Node 26.13.0, pnpm 12.15.0: `pnpm install --frozen-lockfile`, `pnpm run lint` (`Checked 5519 files`, 3 warnings, 2 infos), `pnpm run typecheck`, `pnpm run build`: exit 0, no drift. `pnpm run check:board`: `161 files, 325 open and Triage rows, ok`. `pnpm run check:private`: `2232 added lines in 46 files over 99283d8fc23d711e126d48ace0f4a8fbe7f7d592, ok` (empty local denylist skipped).
- `squeal checks` lists no Rust tests. `squeal status --wait 60000 $(git diff --name-only 5281b678ae..75fd899cdc)` returned 3: remote dormant at revision 0. Repeated at revision 8: `No verdict: no test file's closure holds` for all five paths. Latest candidate read: `Worktree: known failures 0; not current: 31 of 2900 test files (7 stale, 24 unknown), 300 tests (300 stale)`. Not a pass. Including this review twice at revision 9: same result for all six paths. Pathless wait: `Returned on quiet: the edits since revision 8 affect no test file`.
- `gh run list --commit 75fd899cdc34dc7fcd806089b49cd529eb824585` and `gh run view`: Rust 50075753204 passed (Ubuntu x64, ARM and macOS 26), Private material 50075753627 passed. Rust parity 50075753289 in progress, engine host step passed on both Node versions. No TypeScript full-suite result listed. No full Vitest suite or benchmark run here.

One Linux x64 boat.dev sandbox, Cargo 1.100.1 in `rust/`, `SQUEAL_REAL_HOSTS=1`, `SQUEAL_NODE` / `SQUEAL_PEER_NODE` with primary on PATH, debug info off. Both 26.13.0 / 22.19.0 and 22.19.0 / 26.13.0:

- `cargo fmt --check`, `cargo build -j 2 --locked -p squeal-cli` and `cargo clippy -j 2 --locked --features squeal-daemon/daemon-allocator --all-targets -- -D warnings`: exit 0. `cargo tree --locked -p squeal-cli`: 0 forbidden dependencies.
- `cargo test -j 2 --locked -p squeal-engine --test assembly -- --include-ignored` (two test threads): 183 passed, 2 failed per order. Both failures at `cancel.rs:233`: `Python 3.13 is absent from uv's managed Pythons`. After `uv python install 3.13`, same command with filters `pytest_stop declared_runtime_reader`: 3 passed, 0 failed each. Both cancellation fixtures recovered. The new regression passed on both attempts in each order.
- `cargo test -j 2 --locked -p squeal-daemon --features daemon-allocator --test daemon_service -- --include-ignored wide_` (one test thread): first job interrupted during 22-primary wide tests. Complete rerun: `wide_all` and `wide_named` passed, 2 passed, 0 failed per order.
- `boat deletion status bdop_cb384cc1eb39426b850baccc6e40caef`: completed. `bx_xdz3wjqm` absent from `boat list`, `boat info` returned 404.

## R2-B2 and next inputs

`rust/crates/squeal-engine/src/keying/mod.rs:102-108` looks up the same project and interned test path used by `keying/observed.rs:139-149`. It checks that file's recorded paths, not project-wide evidence. For a held change, `assembly/edit.rs:70-96` now matches `src/core/scheduler/edit-cut.ts:110-125`: a declaration does not disqualify an observed read. Observation alone adds the file to `cut.readers`, never to the runner-direct fallback. At `assembly/edit.rs:122-174` it competes after direct importers for the part's `tierSize` slots. A declaration alone still goes to `Origin::EditCatchUp`. No unconditional small-edit shortcut.

`tests/assembly/discovery/edit.rs:139-200` sets one slot, no wait or backlog request. After `data.txt` changes, only `a.test.mjs` returns an accepted failure at scheduler time 0. The declared-only control is noncurrent and queued at 119999 and returns alone, accepted, at 120001. These samples bracket the 120000 ms quiet period. No change to R2's other resolutions.

Coordinator: require completed exact-SHA CI before paired Run 4. Compare TS `ace84ed8f3` with Rust `75fd899cdc`, oxlint, `ref,wt-3,wt-6` and separate `size-l`, 24 steps, three repeats. Paired performance remains unverified.
