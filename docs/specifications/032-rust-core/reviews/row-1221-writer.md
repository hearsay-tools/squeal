# 032-1221: shared import lists, writer review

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
