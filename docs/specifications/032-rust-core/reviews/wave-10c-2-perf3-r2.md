# 032-321: Wave 10c-2 Perf Repair v3 R2

Verdict: FAIL

One proven blocker in B2's reader budget. No other should-fix items or nits. B1, the original five-file B2 case and S1 are fixed. A declared input that a test also reads at runtime can now delay its only failure for two minutes.

## Independent verification

- `cand/032w10c2-perf3-r2`, `GIT_NO_REPLACE_OBJECTS=1`: `git rev-parse HEAD` locally and on boat.dev returned `5281b678aed4baa26c366754e47a5f6c4890fa20`, tree `4ac2298eb7e80079a99326f54e038e3da3723bed`. Clean before review edits. `git diff --check 99283d8fc2..5281b678ae`: exit 0, no output. Full range 44 files, +2,072/-268. Reviewed [R1](wave-10c-2-perf3.md) and `2b34651e518c9048d0288a1904ae2d0f23cd2080..5281b678aed4baa26c366754e47a5f6c4890fa20` (16 files, +588/-201).
- No TS `src/`, plugin dist, Cargo manifest/lock or new top-level integration binary in the full range. `rust/Cargo.toml:15` retains `unsafe_code = "deny"`. No added unsafe overrides. Only isolated Rust scratch stores, no live `~/.squeal` writes.
- Node 26.13.0, pnpm 12.15.0: `pnpm install --frozen-lockfile`, `pnpm run lint` (`Checked 5523 files`, 3 warnings, 2 infos), `pnpm run typecheck`, `pnpm run build`: exit 0, no drift. `pnpm run check:board`: `161 files, 325 open and Triage rows, ok`. `pnpm run check:private 99283d8fc2`: `2072 added lines in 44 files over 99283d8fc2, ok` (empty local denylist skipped).
- `gh run list --commit 5281b678aed4baa26c366754e47a5f6c4890fa20`: Rust 50062719415 (Ubuntu x64, Ubuntu ARM and macOS 26), Rust parity 50062719273 and Private material 50062719286 succeeded. No TypeScript full-suite result listed. No full Vitest suite or `bench/` run here.
- `squeal checks` lists no Rust coverage. `squeal status --wait 60000 $(git diff --name-only 99283d8fc2..5281b678ae)` twice: exit 3, not a pass. Output excerpts:

```text
Revision: 0
Selection: unknown, not empty: tests not listed: remote dormant (starts on first code edit or squeal run)
No verdict: Tests not listed: remote dormant (starts on first code edit or squeal run). Worktree: known failures 0; tests not listed: remote dormant (starts on first code edit or squeal run).
```

Including this review path twice at revision 1 (`5281b678 + 1, dirty`): exit 3, `No verdict: no test file's closure holds` for all 45 paths. `Worktree: known failures 0; not current: 295 of 2900 test files (295 unknown); remote dormant (starts on first code edit or squeal run)`.

One disposable Linux boat.dev sandbox `bx_kjyv4s4f`. Cargo 1.100.1 in `rust/`, `SQUEAL_REAL_HOSTS=1`, `SQUEAL_BIN=$PWD/target/debug/squeal`, `SQUEAL_NODE` / `SQUEAL_PEER_NODE` with matching primary PATH. Debug info off for dev/test, debug assertions on. Both orders: `cargo fmt --check`, `cargo tree --locked -p squeal-cli` (zero forbidden dependencies), `cargo build -j 2 --locked -p squeal-cli` and `cargo clippy -j 2 --locked --features squeal-daemon/daemon-allocator --all-targets -- -D warnings` with and without `--release` passed.

`cargo test -j 2 --locked --no-fail-fast`, `D` = `-p squeal-daemon --features daemon-allocator`. Two engine test threads, one daemon test thread. Passed counts, zero failed:

| Target and filter | 26.13.0 / 22.19.0 | 22.19.0 / 26.13.0 |
| --- | ---: | ---: |
| `-p squeal-engine --test assembly -- --include-ignored` | 184 | 184 |
| `D --test store_and_engine -- --include-ignored` | 179 | 179 |
| `D --lib -- --ignored` | 130 | 130 |
| `D --lib -- --include-ignored ::fast::` | 74 | 74 |
| `D --test daemon_service -- --include-ignored --skip launch::process::real_scope_` | 164 | 164 |
| `D --release --lib inventory::tests::size_l -- --ignored --nocapture` | 1 | 1 |

Additional debug `cargo test -j 2 --locked D --lib inventory::tests:: -- --include-ignored --test-threads=1`: 9 passed each, no `size_l`. Release committed holds (cold, edit, identical replay) in ms: 26 primary `15.944, 113.644, 38.371`; 22 primary `18.775, 127.691, 45.348`. Changes `12006, 55983, 0` both.

`git status --short` remained empty on boat.dev. `boat deletion status bdop_13d8302771f84e89a3861616721c5ad0`: completed. Sandbox absent from `boat list`, `boat info` returned 404.

## R2-B2. Proven blocker: a runtime read also covered by `inputs` loses its short-tier slot

`rust/crates/squeal-engine/src/assembly/edit.rs:66-94,148-154` treats `key.declared.contains(path)` as evidence that the file **only** depends on the declaration. An observed filesystem read need not appear in the runner's import reach or `c.paths`. The test is reached but never enters `cut.readers`, so it goes straight to `Origin::EditCatchUp` even when the entire short tier is free. Before `521f96aa89`, `assembly/groups.rs:145-149` kept this single miss as `Edit`.

This breaks the B2 reader budget. Spec 011 C4 step 4 excludes declared inputs **alone**. `src/core/scheduler/edit-cut.ts:98-125` explicitly includes a declared path when `keys.observedOf(ref)` also holds it. `edit-select.ts:94-108` gives this reader a slot after direct importers. A broad wait masks the delay.

**Reproduction on the exact build:** a throwaway Rust driver outside the checkout linked the assembly test's rlibs. Use the `tests/assembly.rs` scratch, pump and ack helpers with `discovery.rs`'s Vitest install. One `a.test.mjs`, Vitest `cache:false`, `isolate:false`, `include:['*.test.mjs']`, `data.txt` containing `1` without newline:

```js
import { it, expect } from 'vitest';
import { readFileSync } from 'node:fs';
it('read', () => expect(readFileSync('data.txt', 'utf8')).toBe('1'));
```

```json
{"inputs":["data.txt"],"observe":{"runtimeInputs":true},"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}
```

Start with an empty seed at 0. Pump until ready and current, write `2` to `data.txt`, assert `!confirm_inputs(1000)`, pump to inventory ack at 0. No request or wait. Both Node orders returned this with ordinary discovery. Enabling `enable_kit()` only to inspect `pending_kit_report()` before result ack confirmed the same schedule and the observation:

```text
observed=[{"testFile":{"project":"","path":"a.test.mjs"},"paths":["__snapshots__/a.test.mjs.snap","data.txt"],"directories":[]}]
declared=true baseline Accepted [Pass, Pass]
clock=0 phase=Some(Queued) current=false
clock=119999 phase=Some(Queued) current=false
clock=120001 phase=Some(Running(RunId(4))) current=false
result Accepted [Fail, Pass]
```

Removing only `inputs` let the same observed reader run and return `Accepted [Fail, Pass]` at 0 on both Nodes, after its initial observation retry. These are scheduler milliseconds. The delay is `squeal-scheduler/src/queue.rs:4,30-48`, not test runtime.

**Repair:** expose per-file observed path membership from `Keying` to the cut. For a held changed path, count a runtime read even if the same path was declared. Keep it in the budgeted readers, not the bare direct fallback. Add a no-wait regression with a declared-and-read file and a separate declared-only control. Require the reader's failure at 0 and keep the control in catch-up. Do not restore an unconditional small-edit shortcut.

## What fits and next inputs

- **B1:** `hook_read/guard.rs:60-75` checks news once through `stop_facts/guard.rs:157` or `Check::News` before inventory, as does `hook_read/owner/mod.rs:270-281` for standalone owners. Same transaction, deadline, identity and live-handle checks retained. No blanket SQL error conversion. `hook_read::fresh_failure_and_withdrawal` verified all four guards true before one key became NULL, then `Ok(false)` for tests, owner, facts and peek without a revision bump. `unchanged_hook_passes` pinned 2/2/3 status calls and zero membership relists.
- **B2 apart from the blocker:** the scan transfers reach to the inventory ack. When runner reach is unavailable, the uncut work stays `Edit`. Mixed edits query bare paths separately. Edited files, reached namesakes and bare runner-direct importers do not spend `tierSize`. Remaining runner-direct files precede transitive readers by part, shortest duration first, unknown last. The five-file no-wait test got `z.test.mjs`'s accepted failure in the first tier at 0 and all four transitive readers by the second. The mixed test woke 49 backlog files at 0 via `request_backlog`. `wide_all` and `wide_named` passed with 51 transitive readers via `mid.mjs`, first edit tier at most four and a later tier over four.
- **S1:** `inventory/tests.rs:223-238` gates only the ignored 2,000-pair timing test on `not(debug_assertions)`. The ordinary 16-pair replay and damaged-sibling tests passed in debug. The release assertion is still strictly below 150 ms.
- Hold paired Run 4 until the repair passes independent review and exact-SHA CI. Coordinator: TS `ace84ed8f3` vs repaired Rust SHA, oxlint, `ref,wt-3,wt-6` and separate `size-l`, 24 steps, three repeats. Paired latency, tails and scores remain unverified.
