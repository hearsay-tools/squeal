# 032-321: Wave 10c-2 Perf Repair v4

Verdict: PASS

0 blockers, 0 should-fix, 0 nits. Reviewed `cdfb169a45b1598c319651a5d4eff9ab6cbbc5a7..2a6c2af8224cfd8b668696832f792efffbb779ca` against the [v4 brief](../tasks/wave-10c-2.md#perf-repair-v4-032-321-astra-priority-1-proof-preserving-sqlite-hook--snapshot-optimization) and D15.

## Independent verification

- `GIT_NO_REPLACE_OBJECTS=1`; `git rev-parse HEAD` locally and on boat: `2a6c2af8224cfd8b668696832f792efffbb779ca`, tree `a0d69d8563464e5857fce8d894247ff7a9363693`. `git diff --check cdfb169a45..2a6c2af822` and `git status --porcelain` empty, including after build and tests.
- Node 26.13.0, `pnpm install --frozen-lockfile` (12.15.0), `pnpm run lint` (5,524 files, 3 warnings, 2 infos in unchanged tests, no fixes), `pnpm run typecheck`, `pnpm run build`: exit 0, no bundle drift. `pnpm run check:board`: `161 files, 325 open and Triage rows, ok`. `pnpm run check:private`: `770 added lines in 15 files` over the base, `ok`; local denylist rule skipped (empty). Private material CI `50116191164` passed.
- `squeal status --wait 60000` on the 15 changed paths, repeated: exit 3, revision 0, `Selection: unknown, not empty`, `No verdict: Tests not listed: remote dormant`. Unscoped wait returned quiet, known failures 0. No affected-test pass claimed. Rust is outside that test group.
- `gh run list --commit <HEAD>` and `gh run view`: Rust parity `50116191579` passed on attempt 1. Rust `50116192040` passed across Ubuntu x64/ARM and macOS 26 on attempt 2. Attempt 1 failed x64 `expired_owner_keeps_queued_revocation` (engine, `Some(false)` vs `None`) and ARM `identical_idle_after_prompt_across_owners_rejects_the_original_observation` (`ServerGuard::acquire`, `WouldBlock`). Neither failure establishes a regression in the changed code. The latter also passed on both independent runs.

One disposable boat `bx_j3qxr857`, Rust 1.100.1, `SQUEAL_REAL_HOSTS=1`, `RUST_TEST_THREADS=1`, debug `SQUEAL_BIN`, `SQUEAL_NODE` first on PATH and `SQUEAL_PEER_NODE` reversed for the second pass. Both orders: `cargo fmt --check` clean; `cargo tree --locked -p squeal-cli` zero forbidden dependencies; `cargo clippy -j 2 --locked --features squeal-daemon/daemon-allocator --all-targets -- -D warnings` exit 0 in debug and with `--release` before `--`.

`cargo test -j 2 --locked -p squeal-daemon --features daemon-allocator` plus the arguments below. Counts are passes per invocation, not distinct tests. Zero failures or ignored tests in each selection.

| Arguments | 26.13.0 / 22.19.0 | 22.19.0 / 26.13.0 |
| --- | ---: | ---: |
| `--lib writer::database:: -- --include-ignored` | 4 | 4 |
| `--test store_and_engine -- --include-ignored --skip kit::` | 178 | 178 |
| `--lib -- --ignored` | 130 | 130 |
| `--lib -- --include-ignored ::fast::` | 74 | 74 |
| `--test hooks_and_settlement -- --include-ignored` | 278 | 278 |
| `--test hook_protocol -- --include-ignored --skip dev_hook::pair::respond` | 63 | 63 |
| `--test daemon_service -- --include-ignored --skip launch::process::real_scope_` | 164 | 164 |

**Additional probe, separate throwaway copy:** `--lib review_failing_order -- --nocapture`, 1 passed. Seven failing files with quote, backslash, ASCII, BMP and astral names under an escaped worktree ID. SQLite reported `SEARCH meta USING INDEX sqlite_autoindex_meta_1 (key>? AND key<?)`. Adjacent `+`, `-` and sibling keys left the guard unchanged. Empty, high-Unicode and orphan suffixes inside the range refused news but did not change recovery order. For each file, changing the failure run, withdrawing the key, deleting the whole witness or changing validity invalidated the old guard while the new full read's guard revalidated. Dropping `failure_texts` propagated `SqliteFailure` on both paths. No probe edits in the checkout. No sandbox `~/.squeal` created. `boat deletion status` completed; `boat info` returned 404.

## What fits

- `writer/database.rs:45,134`: the per-kind mutex stores only the successfully computed embedded D5 reference digest. Every snapshot resolves the scratch file again, opens read-only with `SQLITE_OPEN_NOFOLLOW`, starts a transaction and checks live pragmas and ordered schema before the callback. The mutation test covers all three stores.
- `results/history.rs:245-332`: `quote(wt)` uses the writer's JSON escaping. The half-open comma-to-hyphen range after the closing quote is exact under binary TEXT ordering. News charges borrowed rows before buffering, then hashes `R` and the two length-framed TEXT cells after their inventory row, not in escaped-key order. Present but unverified witnesses and leftover keys fail with `InvalidQuery`. Whole absence is historical, not a match. Recovery still selects admitted verified files, sorts by project/path and does not inherit the hook cap. The point-read oracle and both producer and recorded Stop marks suites passed.
- `test_news/rows.rs:180`, `proof.rs:227`, `mod.rs:84`: both paths read the same prior, ordered check union, history and attribution. Guard replay uses the same binary identity order, checks saved membership and fingerprints, skips setup and told-only rows for witnessed frames, then processes failing frames after inventory in check order. It retains repeated key charges and the 2,048-file, 16,384-check, 131,072-row and 8 MiB limits. Only `QueryReturnedNoRows` maps to false on error. Pin replacement, key withdrawal, missing components, corruption, oversize frame evidence and SQL errors are covered.
- `test_news/mod.rs:212` distinguishes told-only removals from indexed state writes. `hook_read/project.rs:69` reserves `MarkOnly` for no delivery. `Slots` preserves file positions; `Decode` still supplies walks when needed. All three use the same raw-byte scan in `owner/durable.rs:31`. `guard.rs:53`, `stop_facts/guard.rs:157` and `owner/mod.rs:271` still compare test evidence before inventory. `unchanged_hook_passes` passed in both orders with unchanged exact 2/2/3 status passes and zero cached/other `ls-files` calls.
- Only the brief and scoped daemon Rust files changed. No TS, bundles, schema, manifests, lockfile, new top-level test binary, unsafe exemption or live-store path change.

## Next inputs

Worker-reported isolated release medians in ms (before → after, not independent benchmark results): snapshot/read/guard at 500 files `1.774/10.482/11.917 → 0.387/9.532/8.213`; at 2,000 files `1.300/46.775/47.628 → 0.364/44.040/31.085`. Scaled 2,000-file Stop median `515.584 → 416.248`, with a `554.687` ms outlier. Do not infer a 500 ms guarantee.

Coordinator owns paired Run 5 after landing: TS `ace84ed8f3eb094a23aca0bf28fb20aa36366dfe` vs the landed Rust SHA, `ref,wt-3,wt-6` and separate `size-l`, Oxlint, 24 steps, three repeats. Pending. Keep the existing guard order and pass budgets. No `bench/` or full Vitest run in this review.
