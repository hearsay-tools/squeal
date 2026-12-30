# 032-1221: shared import lists, writer review

**Second review: PASS ea30e95fce577bb9af70d79a6b45f8ccc8248ce9** (writer, B1 closed, zero new blockers). See [second review](#writer-second-review).

**FAIL 207f3485400eb8a4b9056184176671209d225245** (writer, one proven blocker B1). Base `c9f4cfa66cfb0bd688424ed62f729dfa794bf353`. A wait on a passing source now fails because of another project's test that does not read it.

**PASS d50ff95c473f7136df128b88f9a1dec065ad2d5f** (032-1244 alone, zero findings, same base).

## Verification

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD`: the supplied checkout started at `d9324486e7`. Switched to the requested pin, `207f3485400eb8a4b9056184176671209d225245`, also the remote branch tip. `git status --short` empty. The alias-only checkout gave `d50ff95c473f7136df128b88f9a1dec065ad2d5f` and an empty status. Private material passed on the writer (52829411022) and alias (52827577125, 52827502759).
- Linux run **52829918471**, separate clean base and head checkouts: `cargo build --locked --release -p squeal-cli` finished in 5m44s and 5m34s. Reused the binaries below. On head `pnpm install --frozen-lockfile`, `pnpm run lint` (5,679 files, 16 warnings, 2 infos), `pnpm run typecheck`, `pnpm run build` and `cargo fmt --check -p squeal-daemon -p squeal-engine` exited 0. No tracked drift. Run red: I omitted the daemon feature in `cargo test --locked -p squeal-daemon --lib inventory::tests::mirror` (E0433, E0425, exit 101).
- Linux run **52831127455**, same head with `--features dev-harness`: `34 passed; 0 failed; 1 ignored; 1205 filtered out`. Three separate jobs ran the reader script against the release binaries and the bundle at `squeal--v0.1.812` (`ace84ed8f3`). The script prints observations, not a gate. B1 is in its output despite a green run.

## B1 (proven, blocking): one project's failure decides another project's source wait

005 D2 selects the tests whose closure holds the source and exits for those files only. This changes both the machine result and exit code (032 D15). It does not require stale test results. Both results are current.

Reproduce with the `multi` case in `.github/review1221/read.py` at probe commit `69339a774d`:

1. List `t.test.mjs` in two Vitest projects. Import `#who`, resolved to `left.mjs` in `left` (passes) and `right.mjs` in `right` (fails). Give both `signal.txt` and 1,040 files under `data/**` as declared inputs. Include a separate `u.test.mjs` in `left` only.
2. In the first checkout run `warmup`, then `status --wait=12000 left.mjs --json` (left only, exit 0) and SessionStart. In the second, change only a comment in `right.mjs`, run `start` and wait on `t.test.mjs`.
3. Edit a comment on `u.test.mjs` in the first checkout, wait on it, then ask `status left.mjs --json` and `status --wait=12000 left.mjs --json` there.

The lists total **4,411,757 bytes** (2,205,855 left + 2,205,856 right + 46 for `u`). These are `test_files` and `test_file_keys` projections, key prefixes, after step 3. The second checkout held the right row before step 3 on both Rust builds.

| Build | Right writer | Right `updated_at` before / after | Local / writer key after | Both answers for `left.mjs` |
|---|---|---|---|---|
| Base | first | 1798661665060 / 1798661665765 | `a315a66b21` / `a315a66b21` | left pass, exit 0 |
| Head | second | 1798661658217 / 1798661658217 | `a315a66b21` / `8da47add56` | left pass + right fail, exit 1 |
| Stable | second | 1798661664332 / 1798661664332 | `7900ff548a` / `12cba3f5af` | left pass, exit 0 |

Head did publish: `u.updated_at` changed from 1798661655965 to 1798661658915 and its key from `9014c74068` to `358ceec954`. The right row stayed put even through the verdict. The wait said `"outcome":"settled","waitedMs":46,"code":1,"result":"fail"`, `"selects":2`, `"complete":true`. The snapshot did the same in 53 ms. Head's `impact left.mjs right.mjs --json` reported one reader for `left.mjs`, project `left`, without a stale fallback.

`rust/crates/squeal-daemon/src/inventory/rows.rs:107-114` skips taking back the right list. `squeal-cli/src/status_wait/walks.rs:48-49,67-73` correctly declines it at the different key. Now `another_reads` (lines 24-28) cannot rule out `right`. `selection.rs:321-325` accepts the live **path** for both projects. The base can also lack proof just after a peer writes. The regression is that the local publication no longer restores it.

**Fix and retest.** Keep the previous publication rule for paths listed in multiple projects, including partial publications, or carry exact live project/path readers to status. Do not treat absence as proof of non-membership. Extend `squeal-cli/tests/status_wait/readers/projects.rs:149-155` to require both single-project answers after relisting as well as the shared input. Keep a distinct large single-project case proving rows can still stay with peers.

**Controls.** All three builds selected only `right` for `right.mjs` (exit 1) and both projects for `signal.txt` (exit 1). The comparator accepted the real shared-input pair. Removing `right` from its input left only `left:pass` and printed `oracle actual True ... caught True`. This was a planted omission in the comparison, not a product failure.

## Independent alias check (032-1244)

- Linux run **52832114145** at `d50ff95c47`: `cargo test --locked -p squeal-engine --lib shared_walks::aliases` (2 passed) and `cargo test --locked -p squeal-engine --test assembly -- --ignored --test-threads=1 shared_walks::an_alias_with_a_query_is_not_left_out shared_walks::a_second_worktree_walks_nothing_and_has_the_same_keys` (2 passed). Run red: the extra probe looked in the wrong directory for compiled libraries. No comparison from that probe.
- Linux run **52832632259** (probe `e46956159f`, clean pins, separate targets): `cargo test --locked -p squeal-engine --test assembly --no-run`, then `aliases.py` built an external test against each checkout with `cargo test --offline --manifest-path ... --test probe -- --exact walk::review --nocapture`. One parameterized test passed on each. It used the real runner and an in-memory `WalkStore`. This tests the engine, not the daemon's large-list threshold.

Each project had five ordinary `~/sN` imports and one dynamic import: `ui?local/later` with `'ui?local'` pointing at `src`, or `kit?later` with `/^kit\?(.+)$/` pointing at `src/$1.mjs`. The target was `src/later.mjs`.

| Target on first / second side | Base, both projects separately | Alias fix, both projects separately |
|---|---|---|
| Absent / present | Stored 6. Took 6, then `the one of t0.test.mjs is another here`. | Stored 5. Took 5, made 1 locally. |
| Present / absent | Took 5, refused 1. | Took 5, refused 1. Stored 0 of 1 after the local walk. |
| Absent / absent | Stored and took 6. | Stored and took 5. Made 1 locally. |

Base's absent `t0` rows held only the snapshot and test paths, with packages `vitest` and `ui` or `kit`. The alias fix stored neither absent row. The present rows held `src/later.mjs`. Every candidate run confirmed five equal, zero different. All six keys matched an unshared start in every case. The query key prefixes absent / present were `b489a3b8` / `aa9560a8` and `7b006c3c` / `d06deea8`. Final keys alone would miss the base's initial wrong take.

`src/runners/vitest/graph.ts:381-386` cuts off the query before naming a package. `rust/crates/squeal-engine/src/assembly/shared_walks/aliases.rs:66-76` now matches that name for literal and escaped query prefixes. Both storing and taking go through `printed`. No change to key inputs, stored encodings or wire format.

## Limits and next review

Stopped writer investigation at B1 as requested. The reader job also exercised three checkouts, equal and differing files, linked imports, hooks, `why`, run and checkpoint commands. No complete verdict on those paths or null-key transitions. `run <file>` parses a group name; the narrow command is `run tests <file>`. No removal/recreation, branch switch, concurrent edit, restart, interrupted write, mixed-version rollover, prune or eight-seed differential review. No five-checkout CPU, write-volume or edit-latency measurement (planned: base and head twice each, 180 seconds). No benchmark result claimed. No full workflows or local validation against live daemons. No additional should-fix items or nits. Recheck B1 first, then resume the unfinished writer cases.

## Writer, second review

`git rev-parse HEAD`: `ea30e95fce577bb9af70d79a6b45f8ccc8248ce9`, the supplied tip, one repair on the failed writer. Clean tree. Same base and stable as above. `inventory/own.rs:131-148` now checks paths across both the remembered and incoming projects before skipping a write. No reader change.

Private material passed (52835743048). Linux **52836204097**, clean pinned checkout: `cargo build --locked --release -p squeal-cli` finished in 4m26s. `pnpm install --frozen-lockfile`, `pnpm run lint` (5,679 files, 16 warnings), `pnpm run typecheck`, `pnpm run build`, clean-tree check and `cargo fmt --check -p squeal-daemon -p squeal-engine` exited 0. `cargo test --locked -p squeal-daemon --features dev-harness --lib inventory::tests::mirror`: `35 passed; 0 failed; 1 ignored; 0 measured; 1205 filtered out`, including the unchanged single-project partial of a two-project path. Below, scripts under `.github/review1221/` reused the release binaries (SHA-256 prefixes `18b29309fb0d` head, `4ab10cee4857` base from 52829918471).

### B1 closed after local publication

**52837104330**, `multi.py` at `b5ef41f767`. Repeated B1 with the same 4,411,757 bytes, then reversed the roles. The right row went from the peer's `8da47add56` at 1798663784713 to the local `a315a66b21` at 1798663786008 alongside the `u` edit. The reverse edit took it back at 1798663786987. After each local listing, both `status` and `status --wait=12000` were complete: `left.mjs` left pass (0), `right.mjs` right fail (1), `signal.txt` and `t.test.mjs` both (1). All 48 pairs of snapshot and wait across this script's settled checks matched base.

- **Proven, pre-existing note.** On each side immediately after the other side listed, before its own publication, `left.mjs` still got both projects and exited 1 on **both** builds. The repair restores the previous behavior, not an exact project identity in the live reader reply.
- Added `v.test.mjs`, then added and removed `t` from `right` on both sides. With only `left` (4,411,717 bytes), `right.mjs` selected none (3), the other three selected left (0). With both (6,617,573 bytes), the B1 answers above returned. On the join, the unrelated `v` stayed with the peer at 1798663794708, local / peer keys `8bdabd4029` / `138c575d31`.
- With 1,020 extra tests, edited only `right.mjs`. Each side showed right at revision 1 (`0463bbd5f8` or `f6cf0c3895`) while left and `u` still had null keys at revision 0. Raced all four snapshots and waits against this partial publication. Snapshots gave either `unsynced` (3) or the settled verdict. All waits gave the settled verdict. No guarantee that every command read inside the partial interval.

### When the peer keeps the row

**52837469162**, `life.py` at `f51ef85ac3`. Compared 250 answers per Rust side (25 observations, five names, snapshot and wait). No difference in exit, completeness, reason or selected path/state/verdict. SQL below is from the first checkout's perspective. The labels stand for roles, not stored identifiers.

| Observation | Writer | `updated_at` | Local / writer key prefix | `left.mjs` here |
|---|---|---:|---|---|
| Third checkout listed, local `u` changed | third | 1798663939646 | `fdc4154e0c` / `5b4f7dbaba` | fail |
| Third changed test and import beside local edit | third | 1798663943419 | `fdc4154e0c` / `4bdc8275f5` | fail |
| Third deleted test | second | 1798663943419 | `fdc4154e0c` / `4bdc8275f5` | fail |
| Second switched branch | second | 1798663947374 | `fdc4154e0c` / `ab3fe4ace4` | fail |
| Switched back, stopped and removed second | second | 1798663949162 | `fdc4154e0c` / `4bdc8275f5` | fail |
| Reused path with different imports | second | 1798663953058 | `fdc4154e0c` / `5b4f7dbaba` | fail |
| Stopped all and restarted two | second | 1798663957666 | `fdc4154e0c` / `5b4f7dbaba` | fail |
| Local fix, then regression | first | 1798663958977, 1798663959796 | both `ab3fe4ace4`, then both `fe8361b914` | pass, then fail |

- 4,411,702 to 4,411,703 bytes here. `why` agreed, including the third checkout's own pass on `right.mjs`. `impact` named the local reader and `signal.txt` without stale fallback. On the first cut both hooks reported one failure, 2 of 3 files current. `run tests left.mjs --wait=10000` and fixture checkpoint `run --all --wait=12000` exited 1. The peer row stayed put through the checkpoint.
- A linked folder import removed the key (4,411,879 bytes). Both null keys and the third writer stayed at 1798663966196 through the checkpoint. Named status, narrow run and checkpoint returned 3, not pass. Hooks counted only 1 of 3 current. Removing, restoring and removing that import gave `left.mjs` pass, unknown, pass. `why` had no initial match, then pass current, pass **stale**, pass current.
- **Proven, pre-existing limitation:** `impact` can name a different checkout's reader when no key exists. Head and base marked the fallback stale (one closure). In a manual group without promotion all three builds instead listed no readers for these four paths. Named status still selected the unknown file. See `squeal-impact/src/read.rs:186-228` and `squeal-impact/tests/scenarios/mod.rs:107` for the promotion rule.
- On one store, Rust to stable 0.1.812 to Rust, stopping validation in all three checkouts and editing the test at each change. In each stage `status`, wait and `why` showed pass, fail, fail in the three checkouts respectively. Each `impact` had the right import and shared input, no stale record. `pragma quick_check` gave `ok` after each stage. The first checkout's keys in the shared row comparison were `76c747b03c` / `5f490cbb86`, `173ccd551f` / `981133e6de`, `ed6a39168c` / `c22332bc05`.

### Differential check

**52838059510**, `seeds.py` at `1a139272da`. Seeds 1221 to 1228 chose the imports, worktree and edits. Two checkouts per seed. Five steps: differing committed tests, flip an imported value, add and commit a new import and module, replace the import and delete the module, stop both checkouts and restart in reverse order. Changed unrelated `u` on each side before reading. Copied each resulting tree without its store into a new repository and ran `warmup` there. List totals 4,411,702 to 4,411,703 bytes.

- No differences in 80 head/base comparisons or 160 comparisons to fresh starts. Compared both forms of named status (exit, completeness, reason, project/path, state and verdict), `impact` (staleness, readers and mechanisms), `why` (check, outcome and validity). Names: three alternative imports, shared input, new module while present and each test file for status. Not a comparison of times, histories or the 1,040 padding names individually.
- At least one differently keyed peer row remained on 6, 6, 7, 5, 8, 5, 6, 5 of ten observations respectively (48 of 80 total), zero on base. At seed 1221 step 0, `t` held `right.mjs` at 1798664183619, local / peer keys `2a2f3a79` / `03da6922`. Local `u` moved at 1798664184092. Local status selected `t` for `other.mjs` and `signal.txt` (fail, exit 1), not `right.mjs` (3). `impact` gave import and declared routes, `why works` a current failure.
- Planted one fault in the comparison input per job: replaced the wait on `signal.txt` with completed `unmatched`, exit 3, no reader. All four comparisons caught it, twice against a pass and twice against a failure. No product mutation.

### Five-checkout cost

**52838850067**, `met.py` at `9f660f91c4`. Four separate Linux jobs. Five committed variants, each with two differently keyed long lists, alternating imports, 4,411,714 bytes total per listing. After `warmup`, rotate one comment edit of `u` per second across the five for 180 seconds. Time from edit through `status --wait=8000 u.test.mjs --json`. All 720 verdicts complete, exit 0. No sampled thread disappeared.

Deltas from `/proc` before and after the window. MB are decimal, `wchar` / `write_bytes` (bytes passed to writes / bytes charged to storage). CPU seconds are user plus system ticks divided by ticks per second. Engines summed over five threads, excluding runner children. The daemon includes the writer and engines. Its `wchar` also includes non-file writes.

| Build | Store writer MB | Writer CPU s | Engines MB | Engines CPU s | Daemon MB | Daemon CPU s | Wait ms median / p95 / max |
|---|---:|---:|---:|---:|---:|---:|---:|
| Base 1 | 1332.06 / 1333.08 | 5.40 | 0.051 / 0 | 14.21 | 2145.58 / 1343.27 | 25.52 | 364.5 / 426 / 473 |
| Base 2 | 1331.95 / 1332.96 | 5.02 | 0.051 / 0 | 14.16 | 2145.44 / 1343.16 | 24.62 | 412 / 422 / 542 |
| Head 1 | 30.18 / 30.41 | 2.45 | 0.051 / 0 | 10.96 | 842.89 / 39.67 | 18.13 | 304 / 370 / 506 |
| Head 2 | 30.20 / 30.41 | 2.28 | 0.051 / 0 | 9.98 | 843.44 / 40.26 | 16.46 | 300 / 368 / 396 |

Base changed the writer or time of `t`, `u` and `v` on every edit. Head changed only `u`. For example head 1 kept the fifth checkout's `t` and `v` at 1798664474231, keys `0e08ee26` and `4edf7ec2`, from the first edit to revision 36 there. The store writer wrote about 98% fewer bytes in this fixture. Some edits waited longer: comparing the same repeat and edit index, 6 of 180 in repeat 1 and 1 of 180 in repeat 2. Largest difference +90 ms (index 34, 506 vs 416). Separate runners, not evidence of a fixed latency bound.

### Not tested in this round

No kill mid-transaction, timed ten-minute refresh, forced store cleanup after removal, simultaneous different-version writers or exhaustive race scheduling. `git worktree prune` did not prove store eviction. No separate alias re-review, local affected validation (registration unavailable), full suite, parity workflow or release benchmark. The cost sample is one synthetic workload, not the live repository. No new blocking or should-fix findings. The pre-existing notes above remain outside this repair.

**PASS ea30e95fce577bb9af70d79a6b45f8ccc8248ce9**
