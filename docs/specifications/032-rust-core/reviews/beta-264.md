# Beta.264, combined review

**PASS `2c255d6a7254cc0ba9e6357ee2bdde8cd9f8fdc0`.** No proven new blockers. Base `b2bae79d0e591a4659c84443376dacce6701f6a2` (beta.263 source). The supplied checkout was `d9324486e7`, not the source. Switched the isolated review branch to the source before review. `GIT_NO_REPLACE_OBJECTS=1 git rev-parse HEAD` gave the full source above. `git status --short` empty. Local `squeal checks` listed 0 tests and the service reported `installed dependencies differ`. `squeal status --wait 60000 docs/specifications/032-rust-core/reviews/beta-264.md`: `Named test files have no verdict: no runner here can list test files` for the same reason. No local build or test. Only Linux jobs.

## Invariants checked at the joins

- `assembly/seldom.rs`, `writer.rs`, `drive.rs`, `squeal-watch/src/native.rs`: a run can preserve the interval, not waive its own comparison. No cheap pre-listing skip on a lost watch, a changed watch, a known move or an old look. The fence after listing still precedes keys. A clean regular look can double the pause up to 300 s. Without a complete watch every 30 s look matters.
- `listing/again.rs`: a common directory descriptor saves opens, not the check on its name or on a repository appearing inside it. `connect/channel.rs`, `pump.rs` and `assembly/host/routed.rs`: enqueue before wake, drain the wake before testing the queue. Publish the reply before ringing, including on a separate pass host. Cuts, unsent work, environment and recheck work cannot rely on that ring alone.
- `assembly/remote/proof.rs` and `lane/proof.rs`: one union of candidate products per comparison, not one proof for all tests. Only the writing row can lose an ignored product. Sent inputs, observed differences, selection and completion are separate evidence. `bootstrap/git_index.rs`: the staged pack carries the index blobs, not whatever the working files now hold.
- `remote/node.rs`, `worktree/src/probe.rs`: an exact pin needs the actual program, and a host reporting a new identity cannot keep comparing with the old one. A broken listing must stay distinguishable from a different failure. Suppressing an uncovered hint for a configuration is not acknowledging a failure.
- `status_wait/look.rs` and `stale.rs`: a comparison known to be outstanding must not yield current results. A recorded input movement can explain an old result, never prove a new one. D3 and D15 still apply through rollback.

## Verification log

1. Random hunt 53006532643 passed. Probe `096ede780c` based on source, shared `random-hunt.yml` with seed offset, four orders, peer session cycles, linked worktrees and catch-up. `gh run view 53006532643 --log`: one `HUNT CLEAN` and `1 passed; 0 failed` for every seed 41 to 56. 320 steps done, 118 deliberately left unsettled, 250 settlements, 660 cold engines, 15,345 results compared. Local 41 to 44 and 49 to 52, fake SSH 45 to 48 and 53 to 56. Ten catch-up steps in the last eight seeds. Each machine seed recorded both connection reset and refusal in the stand-in and two `BACK ... settled true` results after restart. No red seed. These are transport refusals, not a dependency refusal.

Separate build 53006604856: `cargo build --locked -p squeal-cli` in independent checkouts and target directories, unoptimized, both passed (128 and 125 s). Stripped binaries SHA-256 prefixes `d47b35be58a1` (source) and `5e5425b6e1fa` (base). Source `pnpm install --frozen-lockfile`, `pnpm run lint` (5,681 files, 16 warnings), `pnpm run typecheck`, `pnpm run build`, `git status --short` and `git diff --exit-code --stat`: exit 0, no drift. `git diff --check b2bae79d0..2c255d6a`: empty. On the exact source, Private material 53005036433 passed. Rust 53005171271 was cancelled. No full CI verdict claimed.

2. Observing without nudging. `python3 -u .github/watch.py <case>` on two independent clones side by side. A guest writes its cwd and waits just before return. Change another test's input and release it. Read only SQLite until both files have the right verdict, approximately every 40 ms. Restore a known pass, leave it alone for 41 s (one regular look logged), make the change again. Seconds to current failure, source / base:

| Change | Watch, guest end | Watch, idle | Limit, guest end | Limit, idle |
| --- | ---: | ---: | ---: | ---: |
| Module | .303 / .307 | .212 / .212 | .431 / .344 | 18.988 / 19.113 |
| New entry in listed folder | .352 / .440 | .172 / .214 | .316 / .358 | 19.119 / 19.129 |
| Remove a read file | .349 / .350 | .172 / .172 | .302 / .392 | 19.149 / 19.103 |
| Switch branch with changed module | .718 / .888 | .173 / .173 | .309 / .350 | 19.008 / 18.999 |
| Ignored content | .297 / .341 | .349 / .352 | .254 / .336 | 19.109 / 19.097 |

Run 53008101688 failed the probe's limit assertion. Interposing libc did not intercept the actual watch, so only its normal-watch first four rows count. A separate local `node:test` raw `fs.readFileSync` of the ignored path kept its old pass in both builds for 68 s, also on plain status. This is not a module load (003 D5); use a declared input or a runner observing filesystem reads. No worsening shown. Run 53008708493 used a local Vitest reader next to a remote node:test run for the last row, and refused `inotify_add_watch` with ENOSPC for all five limit cases. All start notices and guest markers checked. No other edit needed. The next 30 s look caught each idle limit edit.

3. Git changes in flight. Run 53011226234, `python3 -u .github/gitmoves.py head` and `base`. Two remote Vitest files each created a folder, had a child create an ignored product, read it and paused after reading `1` from a shared input. While paused, move Git and call the source's `ensure_git_tree` on that same guest, with a scratch mount on a different device. Guest `ls-files -s` matched here in all eight trials. Add (staged `2`, working `3`) and rename used `pack-objects --stdout`. Traces on both builds, by change:

| Change | First read | Next read | Source / base, seconds from release to both red |
| --- | --- | --- | ---: |
| Commit | 1 | 2 | .338 / .388 |
| Add | 1 | 3 | .365 / .388 |
| Rename | 1 | absent | .365 / .385 |
| Reset index | 1 | 2 | .339 / .387 |

No old pass in store samples. Named `status --wait` exited 1, two current failures. `ls-files` named both products together on source, separately on base. This compares the daemons, not two versions of the pack helper.

Earlier runs: 53009346097 was a fixture name collision. 53009918552 wrote and read the very same file directly. This tests `rewritten`, not a fresh observed path (`src/runners/observe/inputs.ts:68`). Both files stayed unknown for 42 s. Run 53010830935 isolated this: all four ordinary cases without products returned two current failures on both builds. With a direct rewrite, both said `inputs changed during 3 runs in a row` for the output and returned 3, not a pass. Pre-existing note, not a new failure. A follow-up could distinguish verified scratch outputs on remote runs.

4. `python3 -u .github/cycles.py` runs 53011673217 and 53012096753. Real 26.13.0 to 22.19.0 at one path during a held remote `node:test` run, then back. On source the old remote execution gave way to a local 22 failure, then a remote 26 pass. Two sessions each heard `NODE22FAIL` once and `FAIL -> PASS` once. Same with a stop and restart between moves: named exit 1 again, no repeated notice. On base the first move left listing unsynced at the 5 s wait. With an exact 26 pin and a starter whose file did not change, a further local edit while it pointed to 22 ran on 26 on source and 22 on base. The guest-only pin variant ran on 26 on both.

Two more cases: local Vitest beside remote `node:test`, and remote Vitest planning. Break the Vitest configuration with alpha, fix, beta, fix, beta, fix. Restart after every step. Each fix returned two current passes. Twelve expected listing warnings in the two sessions across the two cases, twelve seen, each naming the right cause. No repeat after restart. No uncovered-file hint about the config. Base gave two warnings per break per session and an uncovered-file hint on the first repair.

5. Delayed `git status`. Run 53012433960 expected one 20 s delay. Both daemons cut the first attempt at 5 s (`squeal-engine/src/assembly/mod.rs:173`), so the probe's marker was missing. Run 53012751251 held every retry until the same deadline. `python3 -u .github/slow.py ok` and `fail`: 19.99 s to release. Manual Vitest, one old failure and one pass. Edit an import, then a Git setting and a listed directory, staging the added file during the wait.

- Source `status`, `why cfg`, `failures` at 2, 10 and 16 s: pending comparison, no old current result. JSON included `result: none`, `reason: unsynced`. At 2 s base said both files current, `why` said `PASS, current`. The source pending text went away after success. With exit 128 it correctly stayed until Git recovered. Each final manual run found two failures.
- Scope note: the request described `why` naming the Git setting, index or folder. Row 032-1266 expressly leaves `why` unchanged. It named changed paths including `data/new` and `src/value.mjs`, not the setting. Named `status` explained the stale pass with `the Git config file of the repository, src/value.mjs` without printing the value. `status_wait/stale.rs:72-100` names config, branch, commit and matching paths, not the index as such. No claim that it identifies a changed directory entry as a cause.

6. `python3 -u .github/take.py base` (53013000430), `stable` (53013365659). The first stable fixture stopped before editing and never reached its gate, hence the separate repetition. On an unchanged beta.263 store the count stayed at 1 run / 200 test files through takeover and 6 s idle. Back on beta.263, and separately on 0.1.812, break three files and confirm execution by a marker during a 1.8 s delay. Edit twenty more inputs and request a clean stop. Break a fourth while down. Start source. Both initial snapshots had 200 not current. After 5.70 and 14.84 s respectively all 200 were current, failures exactly 3, 4, 5 and 6. Fix 3 and break 7. Clean stop and return to beta.263 from each. Failures exactly 4, 5, 6 and 7 (0 and .67 s to settle after status). Four named waits exited 1 with four failures each, all requested stops exited 0. No wrong current pass or failure sampled.

7. Cost. Run 53014930589, `python3 -u .github/cost.py head` and `base`. Separate Linux jobs, two linked worktrees per build with 200 ordinary Vitest files each. After both were current, alternate ten edits to imported files and three new test files between trees, 2.4 s apart. Wait five more seconds. Each step ran just the expected file once, finishing with 202 and 201 current. Counted the daemon's `writers.*.committedChanges` (main 7,852 to 13,090 on both, code and lint zero), not the net growth of the tables. The initial trigger-based attempt 53013681275 changed the scratch schema and neither build recorded edits. Discarded it.

| Build | Runs | Files run | Git calls | status / ls-files / check-ignore / rev-parse | Rows written |
| --- | ---: | ---: | ---: | --- | ---: |
| Source | 13 | 13 | 101 | 43 / 17 / 30 / 11 | 5,238 |
| Base | 13 | 13 | 102 | 44 / 17 / 31 / 10 | 5,238 |

No increase in those totals. One pair is not evidence for a speed claim.

## Findings and limits

No blocker, no new should-fix or nit. Two pre-existing observations (raw filesystem reads in step 2 and direct rewrites in step 3), and a scope clarification in step 5. Cross-checked the individual reviews last, including the 1273, 1276-once, 1283 and 1284 repairs and the 1280 addendum under 1275. No evidence that combining these changes reopens their blockers. Keep the known event-backlog and near-deadline loss cases with 1297.

Not tested here: macOS, real network or provider loss, all rows already excluded from this review, a full 300 s quiet period, actual version-manager installations, crashes during handover, large repositories or a release build. The fresh-clone, used-store, processor comparison and release CI are separate checks. Require the exact release proof before shipping.
