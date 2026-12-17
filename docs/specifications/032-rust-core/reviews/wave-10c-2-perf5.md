# 032-321: Wave 10c-2 Perf Repair v5

**FAIL: 2 proven blockers, 0 should-fix, 0 nits.** The engine confirmed a stale pass across `check-ignore`. The directory cache also exhausted the process descriptor limit on trees the base handled.

## Verification

- `export GIT_NO_REPLACE_OBJECTS=1`. `git rev-parse HEAD` locally and on boat: `78ffc6f7a357f9633a82e2382e3840dffb3b53c0`, tree `1a444b5741b7f4fbb872ae2dcd9f3e1e8587cfb3`. Matches `origin/cand/032w10c2-perf5`. `git diff --check a38dd8ebf0bb2cc0eae07474c0c2780105549880..HEAD` and `git status --porcelain` empty, including after the build and gates.
- Disposable Linux boat `bx_uxnu9ts7`, Node 26.13.0, pnpm 12.15.0. `pnpm install --frozen-lockfile`, `pnpm run lint` (5,519 files, no fixes, 3 warnings, 2 infos), `pnpm run typecheck`, `pnpm run build`: exit 0. `pnpm run check:board`: `161 files, 326 open and Triage rows, ok`. `pnpm run check:private a38dd8ebf0bb2cc0eae07474c0c2780105549880`: `784 added lines in 14 files`, `ok` (empty denylist skipped). No sandbox `~/.squeal`. After the probes, `boat deletion status` completed and `boat info` returned 404.
- `squeal checks` and `squeal status --wait 60000` on the 14 candidate paths: exit 3 twice (clean revision 0 and revision 1 with only this draft), `Selection: unknown, not empty`, remote dormant. Unscoped wait returned quiet with known failures 0. No affected-test verdict claimed. Rust is outside this test group.
- `gh run list --commit <HEAD>` and `gh run view`: Private material `50154730660` and Rust `50154730545` passed on attempt 1 (Ubuntu x64, Ubuntu ARM and macOS 26). Rust parity `50154730619` attempt 2 pending. Attempt 1 failed `remote::results::proven_coverage` at `tests/registration/remote_results.rs:92` (0 coverage rows, expected 1). Passed on both independent pairings below. Cause unverified.

Rust 1.100.1, debug `SQUEAL_BIN` from `cargo build --locked -p squeal-cli`, `RUST_TEST_THREADS=1`, `SQUEAL_REAL_HOSTS=1`. Both orders of `SQUEAL_NODE` first on PATH and `SQUEAL_PEER_NODE`: `cargo fmt --check` clean, `cargo tree --locked -p squeal-cli` zero forbidden edges, `cargo clippy --locked --all-targets --features squeal-daemon/daemon-allocator -- -D warnings` exit 0 in debug and with `--release`.

`cargo test --locked -p <crate>` with `-- --include-ignored` and `--features daemon-allocator` for the daemon. Pass counts per pairing:

| Selection | 26.13.0 / 22.19.0 | 22.19.0 / 26.13.0 |
| --- | ---: | ---: |
| `squeal-engine --lib` | 16 | 16 |
| `squeal-engine --test assembly` | 183 + 2 | 183 + 2 |
| `squeal-engine --test listing --test outcomes --test paths --test revision --test revision_disk` | 23 / 20 / 2 / 7 / 4 | 23 / 20 / 2 / 7 / 4 |
| `squeal-watch` feed / native | 8 / 8 | 8 / 8 |
| `squeal-daemon --test daemon_service --test store_and_engine` with `--skip kit:: --skip launch::process::real_scope_` | 164 / 178 | 164 / 178 |
| `squeal-daemon --lib` filtered to `::fast::` | 74 | 74 |

Assembly initially failed `cancel::pytest_stop` and `cancel::routed_pytest_stop` on both pairings: `Python 3.13 is absent from uv's managed Pythons`. After `uv python install 3.13 3.10`, `--test assembly -- --include-ignored pytest_stop` passed 2/2 on each. Ran the remaining engine targets separately. The following differential probes used separate throwaway archives of each endpoint, rebuilding the changed crates and extending existing test targets only.

## Blockers

### B1 (proven, D15): a settled input can change during Git and still confirm as current

`rust/crates/squeal-engine/src/listing/mod.rs:184-185,204,223-227`, `revision/observe.rs:42-50`, `assembly/confirm.rs:91-110`. The saved leaf stat crosses an external `check-ignore` wait. On a trusted match the ledger reads nothing more. In-place writes do not change the directory stamps checked at the end. `compare` sees no withdrawal and returns ready. This is not a demand for an atomic filesystem snapshot: the edit completed before the existing post-Git comparison, and the base caught it.

Reproduce in `tests/assembly.rs` with `Scratch::new`, its real Node 26 `node:test` importing `n.mjs` and expecting 1. Add `"inputs":["missing.txt"]` to the config. Set `n.mjs` mtime to epoch + 1 s, `git add .`, and supply a Git wrapper in the registration. Run `result(&mut e, 10000)` to a pass and confirm once at 11000. Arm the wrapper with `.git/edit`. When `$1` is `check-ignore` and armed, run `printf 'export default 2;' >n.mjs` before `exec /usr/bin/git "$@"`. Call `confirm_inputs(11001)` without another watch drain. Both runs logged `status` then `check-ignore --no-index -z --stdin`; both read back the new bytes.

| Commit | `confirm_inputs` | `status().files[0].current` | `pending_pass_changed()` |
| --- | --- | --- | --- |
| `a38dd8ebf0` | false | false | true |
| `78ffc6f7a3` | true | true | false |

A separate `--test listing` probe with `abc` overwritten by `xyz` returned 0 changes, 0 touches, 0 updates and the old accepted hash on the candidate. The base returned 1 change and 1 update. The wrapper only fixes the timing of an ordinary editor write. A later hint does not repair this confirmation.

**Repair:** retain single-stat reuse when no ignore subprocess ran. After a nonempty ignore request, refresh the leaf evidence used for reuse and link rules, or arrange the external wait before collecting that evidence. Preserve scope checks and the end-of-pass directory proof. Add the engine regression above; require withdrawal without an intervening drain.

### B2 (proven, lifecycle): the 128-directory threshold does not bound live descriptors

`rust/crates/squeal-engine/src/listing/inspect.rs:154-186`, `listing/mod.rs:204-226`, `revision/disk.rs:75-130`. The threshold runs once before a whole prefix chain, not as each descriptor is retained. The walk stays live through Git and hashing. Listed disk reads then pin the entire depth again. The limit is per process, not per worktree.

Two `--test listing` probes under `ulimit -n 256` on Linux, using `Repo`, `git add .` and the initial full observation:

- Write `a0/f` through `a124/f`, then `z/` plus 69 `sub/` components and `item`. The last miss grows 125 pins to 195. Hashing needs another 70. Base: all 126 files present. Candidate: `reconcile ... at revision 0: Too many open files (os error 24)`. The same layout remains on retry.
- No deep paths: start two registrations with 126 one-level directories each. Give the first a missing extra and pause its `check-ignore` for 300 ms, signalling entry via `.git/ready`. Start the second full observation during that wait. Base: both succeeded. Candidate: `inspect "a93/f": Too many open files (os error 24)`. No macOS default limit is assumed.

**Repair:** bound the group during descent, not just between paths. Leave headroom for concurrent roots and subprocess pipes. Spill pins to the existing closed-stamp verification path before waits or under pressure. Listed descent cannot follow parent links, so it need not keep a descriptor stack for `..`. Keep ordinary `Disk::new` link resolution intact. Add low-limit child-process tests for both shapes and repeat the evicted-group swap tests.

## What fits

- D2 and scope: six commits, 14 files. No TS `src/`, bundle, Cargo manifest/lock, `squeal-keys`, daemon source or new top-level test binary. `unsafe_code = "deny"` unchanged. The only watch edit exposes `needs_rearm`. No new dependencies, CLI, TLS, protocol, schema or key changes.
- `listing/inspect.rs` and `revision/disk.rs`: no-follow descent, marker checks, pinned root duplication, edge checks against parents and reopening evicted groups reject the tested ancestor rename, symlink and nested checkout. Directory views still re-resolve on their second read. Missing, directory and other entries do not seed a reused stat. Outside paths stay opaque. Leaf links hash raw `readlinkat` bytes. Restored, racy (under 2,000 ms), changed and negative-ctime records retain the hash and post-stat loop and three-read `WouldBlock` limit. No new Linux-only shared stat assumption found.
- `listing/git.rs` and `listing/mod.rs`: accepted sorted IDs require both registration and append-only ledger owner identity, fresh matching status bytes and matching index stamps around status. Present, held and extra paths are merged afresh. A changed extras set or new view replaces the registration. Foreign stages cannot publish.
- `listing/subscription.rs`, `assembly/writer.rs` and `squeal-watch/src/native.rs`: only the engine's private watch uses attached staging. Public staging always updates. Sync follows successful updates even if the pass is discarded. Errors discard the sync proof. Loss or pending rearm forces update, as do changed exclusions, registration, ledger or observed link rules. Both pairings passed the drained-loss retry and `unchanged_hook_passes` (2/2/3 full passes, zero `ls-files`).

## Next inputs

Repair B1 and B2 before landing. Retain the pass counts and remeasure the ignore and wide-tree paths. Worker-reported release medians on `bx_3wuzt5rp` (9 triples, 63 passes per size): `full_pass` 19.352 to 11.535 ms at 500 tests and 60.801 to 30.161 ms at 2,000. These are not independent paired benchmark results. Coordinator owns Run 6 after Run 5 finishes and a repaired candidate lands. No `bench/` or full Vitest run in this review.
