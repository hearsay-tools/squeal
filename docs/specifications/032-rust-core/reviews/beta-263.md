# Beta.263: combined source review

**PASS `b2bae79d0e591a4659c84443376dacce6701f6a2`** (unstamped source, base `4eccfab74afef09f0bbd77156d1f6df4139128c4`). 0 blockers, 1 should-fix (S1, does not hold the beta by the coordinator's ruling), 3 notes that beta.262 has too (N1 to N3). No wrong pass, lost failure or repeated work that is new in this source. CI, the fresh clone, the used store and the installer are not part of this verdict.

Original candidate `7d45919dcd74e89800174dadc456f48a1d56c39a` against `4eccfab74afef09f0bbd77156d1f6df4139128c4` (source of beta.262). The supplied checkout was `d9324486e7`, not the candidate. After `git merge --ff-only 7d45919dcd`, `git rev-parse HEAD` gave the candidate above and `git status --short` was empty. All builds and experiments are on isolated Linux runners. No local suite. The exact-source run list showed only the private-material check 52984215448, green. The coordinator owns beta CI and the package, fresh clone and used-store checks (process 6d).

## Invariants checked

- `assembly/gap.rs`, `lane/lifecycle.rs`: a timer can check whether a lane can now connect without listing the tree. A named wait can interrupt the pause of a lost lane, not a refusal. A failed early try must not move the ordinary deadline out.
- `status_wait/one_run.rs`, `registration/drive/retries.rs`: a request that ended lost cannot bar the next one. At the same inputs a wait for a machine-only result asks the machine, not another local run. A refusal is an answer, not evidence that the test passed.
- `assembly/standing.rs`, `ledger/unlooked.rs`: a named read at rest needs its own disk comparison, the same withdrawal generation and evidence of the programs that listed. On restart the stored folder names and installs belong to the previous registration. A missing comparison is not a match.
- `record/raw/observe.rs`, `transfer/git_looks.rs`: an observed read inside `.git` cannot make a reusable CI pass. Not recording a rekey is insufficient if the producer key could also be found locally.
- `context/runners.rs`: a session remembers the cause it heard, not the changing connection details. Listing again clears that mark. This mark is not a receipt for a failing test.

## Verification log

- Random hunt 52984597012, probe `792e5e0bb7` over the candidate. The workflow checks the parent and limits the delta to the workflow and the shared hunt. Four initial orders per arm, 20 steps each, sibling session cycles, seeds 25–28 local, 29–32 on a machine, 33–36 local with catch-up, 37–40 on a machine with catch-up. The machine here only models success. Loss and refusal need separate experiments.
- Source pair 52984781413 is invalid. The candidate built but the base used the same target directory and saw the new `runner_untold` field (E0063). Neither binary was used.
- Updated candidate `b2bae79d0e591a4659c84443376dacce6701f6a2`. `git show b2bae79d0e` adds only a comment and `#[cfg(target_os = "linux")]` on the module with five rest tests. `git rev-parse b2bae79d0e^` gives the original candidate. The Linux hunt still applies. The review file alone was replayed on the updated commit.
- Clean pair 52985353364: both source hashes verified, separate Cargo targets. `cargo build --locked -p squeal-cli` finished in 2m08s and 2m05s. Stripped executable digests start `295e7c07b6bf` (candidate) and `ebeeeff073d0` (base). On the updated candidate `pnpm install --frozen-lockfile` completed, `pnpm run lint` checked 5,681 files with 16 warnings, 2 infos, no fixes. `pnpm run typecheck`, `pnpm run build`, `git diff --exit-code --stat` exited 0. `git status --short` printed nothing.
- Command probes 52986295418 use that pair and a separate home and store per case. Full looks count `git status`, connection activity counts calls of the stand-in `ssh` separately from remote host starts and test-body entries.

# Continued by the second reviewer (Claude Opus)

The first reviewer was ended by its provider after about 15 minutes. All above is its work, all below is mine. Author and I are the same model. Source `b2bae79d0e591a4659c84443376dacce6701f6a2`, checked out and confirmed with `git rev-parse HEAD`. Its probe scripts were read before their logs were used.

## Raw logs of run 52986295418 (candidate binary only)

- **Rest (item 3, `rest.py`): clean.** A Vitest project here beside a node:test project on a machine that `pools sleep` put to sleep, 66 s at rest. Four arms. Unchanged: named status with and without `--wait` on both files gave the stored pass in 0.03 to 0.07 s, the machine was woken 0 times (count 1 before and after). File, listed ignored folder, `node` at the same path changed: the first named status said `unknown`, `unsynced`, with the remote it waits for, no old pass. With `--wait 14000`: file and folder exit 1 (right). `node`: no verdict in 14 s, the known row 1275. After stop, change, start: no old pass in the three changed arms, exit 1 in each with a wait. Unchanged: pass in 0.43 s.
- **Import (item 4, `imports.py`): clean.** CI recording and export of four tests (reads `.git/config`, lists `out/`, both, neither), taken over by clones with another `.git/config`, another build folder, both, neither. No wrong pass directly after the import, directly after a restart, or 2 s later. With a wait every verdict was right.
- **Machine states (item 2, `story.py`): not usable as a verdict.** Its own install step wrote a lockfile here and not on the machine, so the machine refused for good, and it then looked for a process that was gone. What it does show: after a refusal 2 to 9 full looks in 92 s without a request. Repeated in a new probe, see below.
- **A runner that stops listing (item 5, `news.py`): one fault, S1.**

## S1. The same cause is told twice (proven, new with 1276, not blocking by the coordinator's ruling)

`rust/crates/squeal-daemon/src/context/runners.rs`, `cause()`. For "any other" reason it compares the whole text, and the text starts with the name of the call that failed. `tasks/032-1276.md` says "once for each session and cause".

One edit makes `vitest.config.mjs` throw, beside a healthy or failing node:test project. One Codex session with a tool hook about each 0.45 s heard `could not list its test files: invalidate: runner host: BROKEN263` and 1.5 to 2 s later `could not list its test files: testFiles: runner host: BROKEN263`. Same revision, no edit and no listing between them. 5 of 6 breaks (machine refused, lost, and `node` replaced). The first call goes to the live host, the retry to a new one. The test that failed after the repair was told once, and its recovery once, in all three arms. No message was lost.

Ruling of the coordinator (process 6d): no wrong result, no lost alert, no damage, so it does not hold beta.263. Repair: leave the name of the call and `runner host: ` out of the cause, better also out of the text. Test: a live Vitest host beside a healthy node:test project, a hook each 0.4 s for 4 s, one message. The review of the row called its hooks further apart and saw one.

## Item 1: random hunt

Run 52986955052, this source and the base `4eccfab74a` with the same hunt files, built separately. The hunt was changed to time an old key instead of ending at once.

- **Seed 34, 8 runs on each source: found 8 of 8 on both.** The step writes other bytes to an ignored file that a test reads (`.build/out.txt`), after a killed restart and before the first listing has ended. The old pass stands for 114 to 137 ms here, 129 to 179 ms on the base, then goes by itself. After that every run ended `HUNT CLEAN`.
- **It is not row 1258.** There a look was already under way. Here I forced three more whole looks after the first one, on each source: the old key was still there after all of them (4 of 4 runs each). It goes only when the first listing ends, so it lasts as long as that listing. Cause by reading: `journal/batch.rs` compares the ignored files by their stat (`unlisted_stand`) only until the first look has taken the "not looked yet" mark away. 1272 closed this for folder names, for each look before the first listing, not for the content of ignored files. A row of its own is needed (N1).
- 16 new seeds, 41 to 56, on this source, 20 steps each, odd ones local and even ones on a machine, all with the catch-up step, sibling session cycles and half of the steps left unsettled: 16 of 16 `HUNT CLEAN`, no old key. With run 52984597012 (seeds 25 to 40) that is 31 of 32 clean and seed 34 as above. The hunt has no machine that is lost or refuses.

## Item 7: cost

Run 52987105568, 200 ordinary test files, ten edits and three new files, twice on each source in turn: **13 runs of 13 files, 45 `git status` calls and the same number of new rows in every table, all four times.** Not higher.

## Item 6: takeover

Run 52987105568, 200 ordinary test files. Each writer seeds, this source takes the store over with nothing changed, the writer gets it back. Then 43 files are edited, three of them broken, the daemon ends in the middle (SIGKILL or `squeal stop`), one more file is broken while none runs, and this source takes over. Then one repair and one more break, a stop, and back to the writer.

| Writer, end | Unchanged takeover | Open work taken over | Back in open work |
| --- | --- | --- | --- |
| beta.262, killed | 0 runs (1 before, 1 after 6 s) | right after 4.1 s, 4 failures | right |
| beta.262, stopped | 0 runs | right after 3.1 s, 4 failures | right |
| stable 0.1.812, killed | all 200 once, as the keys differ | **first `start` failed**, see below | right |
| stable 0.1.812, stopped | all 200 once | right after 3.1 s, 4 failures | right |

"Right" is every one of the 200 files current with the verdict that its bytes give. The failed `start` said `Connection reset by peer`, exit 1, and no daemon ran. `status` then said that no daemon runs and that one file changed since.

Repeated in run 52988593202, 12 times per arm, with and without waiting until the killed processes were gone, all 96 with a named status of the broken file and a comparison at the end:

| Killed writer | First `start` failed, this source | the same, beta.262 source |
| --- | ---: | ---: |
| stable 0.1.812 | 2 of 24 | 3 of 24 |
| beta.262 | 0 of 24 | 0 of 24 |

A second `start` worked 5 of 5 times. All 96 were right in the end and none named the old pass. So it is old and no more frequent (N2).

## N1 with the real program

Run 52988727553. An ignored file that a test reads changes 3 s after a restart, while the Vitest configuration holds the first listing. For the time of the hold, plain `status` said `all 3 test files current` and `why` said `PASS, current`, on this source, on beta.262 and on stable 0.1.812. This source and beta.262 dropped the old pass after 26.2 s, when the held listing timed out, stable only when it was released (40 s). The named status had no verdict on all three (exit 3, `unsynced`). After the release all three failed the test within 0.5 s. A changed name in an ignored folder and an edited tracked test file gave the same picture in run 52987105568: the hold also stops the looks, so 1272 cannot be seen there. (In that run the file for the content arm was tracked by mistake, its result is not used.)

## Item 2: a machine that refuses, is lost and comes back

Run 52987449507, both sources, one worktree per case, Vitest planned and run on a stand-in machine (`planning: remote`, `whenLost: not-run`). The runner host there is killed. The machine then refuses (another Node), is lost (SSH exit 255), or is lost and comes back refusing. Real time, no request in the idle spans.

| 95 s without a request | Full looks, this source | beta.262 source | SSH calls, both |
| --- | ---: | ---: | ---: |
| refused | 9 | 92 | 4 |
| lost | 7 | 94 | 2 |
| back but refusing | 4 | 93 | 0 |
| healthy again, 40 s | 1 to 2 | 1 to 2 | 0 |

While the machine is away an edit costs 1 look in 4 s (base 4), `squeal retry` 0 (base 3). A named wait costs 1 look. For a lost machine it makes 1 SSH call each time, for a refusing one none. The first wait after "lost" that meets the refusal ends in under 1 s with exit 3.

After the repair a source edit breaks the test. Seconds until the store has the failure:

| Asked with | refused | lost | back but refusing |
| --- | ---: | ---: | ---: |
| nothing but the edit | 107.3 (base 107.0) | 102.1 (101.8) | 7.3 (7.7) |
| `run tests --wait` | 1.5 (1.5) | 1.7 (1.5) | 1.8 (1.7) |
| two named waits | 107.1 (106.8) | **1.7 (101.7)** | 7.2 (6.3) |

All 18 cases ended with the right failure, and none showed a pass between the edit and it. The edit alone waits for the machine's own next try, on both sources (N3). `squeal retry` answers "not a test file Squeal has keyed" while the machine lists nothing, so it does not help there, on both sources.

An install while a machine is away was only seen in run 52986295418: 1 to 5 looks in 4 s, no loop.

## Notes, all in beta.262 too

- **N1, proven, wants a row.** An ignored file that a test reads changes between the first look of a start and the end of the first listing: plain `status` and `why` call the old pass current until that listing ends. Stable 0.1.812 does the same, for longer. Repair: compare the ignored inputs in each look before the first listing, as 1272 does for folder names.
- **N2, proven.** The first `start` directly after a SIGKILL of the stable daemon can end with `Connection reset by peer`. 2 of 24 here, 3 of 24 on beta.262. The next one works. Repair: one more try on this error.
- **N3, proven.** After a repair of the machine an edit alone can wait more than 100 s for the machine's next try. The text "Squeal tries again by itself and after each edit" promises more than that for a machine.

## What fits

- 1282 with 1278: a wait reaches a lost machine at once and leaves a refusing one alone, and neither brings back the look each second.
- 1264 part 2 with 1274 and 1272: no old pass at rest or after a restart, and no wake for an unchanged worktree.
- 1270 with 1272 and 1263: no result of CI is current where the clone differs, also over a restart.

## Not tested

- The random test with a machine that is lost or refuses: the shared job has none. The states above are single paths, not random ones.
- 1276 with the end of a turn, its waiter and Claude Code hooks on the combined source. Only Codex tool hooks here, the rest is in `row-1276.md`.
- Item 5 with `node` replaced beside a machine that lists: the known row 1275 gets in the way.
- N1 with a real slow listing instead of a held configuration.
- An install after which the machine is repaired. macOS, pytest, Jest, Node 22.19 as the main Node, a real remote machine, release builds. The binaries here are debug builds.
- Item 7 counts runs, rows and `git status` calls, not processor time or bytes written.
- 1229, the package, CI: the coordinator's.
