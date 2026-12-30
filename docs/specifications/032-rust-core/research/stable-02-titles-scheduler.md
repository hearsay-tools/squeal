# S5: stable scheduler titles against beta.255

Hold stable for the wrong-install pass (032-1172) and the two `runtimeFiles` cases in 032-1173. The other differences below did not show a false verdict or a broken recovery path.

| [Title IDs](stable-02-titles-scheduler.tsv) | rust-test | rust-code | decided | inner | missing | Total |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 to 1932, S3 literals | 214 | 1012 | 134 | 325 | 247 | 1932 |
| 1933 to 1956, computed titles | 0 | 15 | 1 | 2 | 6 | 24 |
| All | 214 | 1027 | 135 | 327 | 253 | 1956 |

**Read in source code.** S3 `b54a6eee41`'s `inventory.mjs` on `test/scheduler` at `squeal--v0.1.812` (`ace84ed8f3`), plus the nonliteral `it`/`test` expressions it skips. All 443 files represented. One row per source title, not per parameter value. Fixture helper calls in S3 stay as `inner`. Backslash, tab and newline escaped in titles. Rust references are at `squeal--v0.2.0-beta.255` (`cd67d09146`). `rust-test` means the cited body asserts the outcome, not that I ran it. `missing` includes not located. **253 titles are not 253 faults.**

**Verified by experiment** where a run is named below. Stable rebuilt from the tag; published beta Linux x64 archive, SHA-256 `dcb2e99334222151be859da99049716fbebddfbb3b1baeb7c45c7e85a6adfdce`. Ubuntu 24.04, Node 26.15.1. Workflows in `.github/workflows/rust.yml` on `probe/s5-6524.178`: [A 850e88bf0b](https://github.com/hearsay-tools/squeal/actions/runs/52680124650), [B bd7985e0ff](https://github.com/hearsay-tools/squeal/actions/runs/52680760236), [C a09bb9f608](https://github.com/hearsay-tools/squeal/actions/runs/52681870607), [D 156c4c5a39](https://github.com/hearsay-tools/squeal/actions/runs/52682548343). All eight matrix jobs, from raw logs: smoke test executed, exit 1, one known failure. Numbers below are stable then beta. Each comparison proves only the stated case; related IDs not exercised are source leads, not additional faults.

## 1. Blocks stable

| Missing IDs | Smallest paired evidence |
| --- | --- |
| 672,675,677,679,1201,1212 | **B ancestor.** `baseline.onStart: "lookup-only"`, `nodeTest: [{name:"unit", include:["*.test.cjs"]}]`. No project install. Declare `dependencies.example: "^2"`, put only v1 in `../node_modules/example`, have one node:test test `require('example')`. `squeal start`, `squeal run --all --wait 6500`: 0 executions, abandoned (3) vs 1, loaded ancestor v1, clean (0). Same exits with the dependency in a workspace manifest, or a root dependency and manual `nodeTest` group `run suite`. No parent copy (A missing): 0 runs vs 1 current module-not-found failure. |
| 1398,1425 | **B rewrite, conflict.** Vitest, `baseline.onStart: "lookup-only"`, `observe.runtimeInputs: true`, `checks: [{name:"browser", runner:"vitest", at:"manual"}]`, `runtimeFiles: [{project:"", tests:["a.test.js"], paths:["data.json"], createdByRun:false}]`. `start`, `run browser a.test.js --wait 6500`. Rewrite an existing JSON timestamp each run, then read it: 1 run, pass (0) vs 3, unknown (3). Instead name `dep.js`, set `createdByRun:true`, import it directly: stable reports the conflict and runs once (0); beta opens config 4 times, runs 0 tests, still listing (3). No browser needed. These are explicit runtime-file rules, not ordinary file reads. |

## 2. Less evidence or scheduling control, no wrong answer shown

| Missing IDs | Paired observation and scope |
| --- | --- |
| 1143-1146,1148,1587,1592,1606,1620 | **A reinstall.** After a pass move `node_modules` aside, edit the test, wait 2 s. `ps --repo`: 0 vs 1 daemon; next status 0 vs 1 known failure. Beta runs against the partial install. C swap, restore after 1.25 s during a run: both eventually current, 2 vs 3 starts. No stuck failure shown. |
| 1373-1375,1383 | **B create, unmade.** As rewrite, but `createdByRun:true`, initially absent. Create once then read: 1 vs 2 executions, both pass. Never make it: 1 vs 3, both unknown. Beta `status --full` still calls policy pending after the run. Directory and link variants not tested. |
| 1431 | **B setup.** Vitest `globalSetup` throws. `run --all --wait 6500`: both exit 3, 1 unknown. Known failures 1 vs 0. Beta names the setup error under outstanding work, not as a failed check (`squeal-engine/src/outcomes/NOTES.md:64`). |
| 1193,1194 | **A smoke, D heal.** Fail `flips` on an external flag, remove it, `retry a.test.cjs --reason environment` or start a second worktree. Both become clean. `failures --json` total/replaced 1/1 vs 0/0, also with `--all-worktrees`; `why flips --json` has replaced failures only on stable. The beta automatic retry can race the flag removal, so not proof of peer healing. |
| 373-375,377-379,388,390,1934 | **A manual, C mixed.** Count config opens before requesting a manual-only Vitest group, alone or with eager node:test: 0 vs 1 both times. Both run the requested test. This establishes early config evaluation, not that every deferred request wakes a runner. |
| 29,33,575,581,589 | **A normal, low.** Vitest at edit, two 1550 ms files, `maxParallel:2`, two workers. Start gap with normal priority beside a 5500 ms ungrouped file: 1 vs 2153 ms. Low beside a normal group: 1735 vs 0 ms. One sample each, not a process niceness measurement or a commit-trigger test. |
| 31,572-574,580,1479,1505,1523-1527,1536-1537,1539 | **D load.** Four slow Vitest files, `quietMs:200`, `maxParallel:1`, `maxLoadPerCpu:0.01`, `maxDeferMs:3500`. At 2.3 s, load 2.24 vs 1.68 on 4 CPUs, starts 0 vs 2; eventually 4 current each. C load: 0 vs 3 starts. The scheduler accepts injected load, but the live engine starts at zero and I found no sampler. No test of two loaded worktrees or explicit bypass here. |
| 1510,1512 | **C rank.** `slow.rank: "tokens"`, four serial files, `inputs` includes `src/**`. Only s3 imports a helper with `.panel-body`. Edit `src/panel.js` containing `data-slot="panel-body"`: s3 first vs fourth. Helper hash change not isolated. |
| 179,186,336,342,795,1513-1516 | **C rank.** Vitest global setup teardown markers per four-file slow pass: 1 vs 4. Separate instances, not the same warm lifetime. Did not inject clock jumps or test the exact idle bound. |
| 567-568,1150-1151,1477,1480-1484,1548-1549 | **C slow.** Four 2 s files, slow `maxParallel:4`, `maxWorkers:1`, Vitest workers 2. At 2.3 s status says 2 running/2 queued vs 3/1. Only 2 actually started in each. After a fast edit, all 5 current. No kill or drain timing measured. |
| 305,772 | **C slot, merge.** During a 2400 ms node:test run, `hold -- sleep 3` or conflict in unrelated `conflict.txt` for 3 s. 1 start finishing during hold vs 2 starts with only the second finishing after release. Both recover. |
| 298-300,306,341 | **A hold.** `hold --max 1s -- sleep 6`, `status --full` at 2.6 s: 1 vs 0 bound-expiry notes. Not proof of a transaction or wake-time difference. |
| 220,496,504,506,510 | **B scratch.** Test lists `lib` and takes 2.6 s. Write `lib/.a.ts.swp` after 2 s; remove 600 ms later. 1 vs 2 runs, both current. Quiet-clock reset not timed. |
| 77,176,224,488-490,492-493,526,981,1743-1745,1748 | **A quiet.** Seven Vitest files, baseline fills misses, tier sizes 1. Edit f0 during its 3.1 s run. Both 1 current, 6 queued. Stable explains a 20 s quiet wait; beta says no recorded hold. Short store reads: `quiet:`, `yields:`, `edit-timings:`, `daemon-bootstrapped:`, `feed-delivered:` 5 vs 0. No disk-full, clock or retention test. |
| 110,166,177,888-891,893,898-899,901,1019,1674,1677,1774-1777,1785-1789,1796,1815-1817,1926-1927,1929,1943-1945 | **B batch.** Same seven. `status --wait 12000` on f6 through f3 while f0 runs. After 650 ms read `status f6.test.js f3.test.js --json`. Stable: promoted, batch 1/1 of 4 files, overrun deadline. Beta: none of these. Wait exits 0 after 8.3 vs 8.1 s. Missing publication, not evidence that yielding itself fails. No clock shift or busy-store injection. |

## 3. Wording only

| Missing IDs | Scope |
| --- | --- |
| 1216,1265 | **Read in source code.** Per-request refusal text and explicit null rather than omitted `notRun`. No paired failed-pass injection, so neither counts as a demonstrated fault. |

## Not determined, not counted as faults

| Missing IDs | What remains unproved |
| --- | --- |
| 532-534 | **B randomv, C presence.** With runtime observation, catch a failed read of a fresh random name each run. Stable 3 runs, unknown with fixed-name advice; beta 1 pass. No wrong bytes proved. Change one fixed missing file to present instead: both fail correctly. FIFO and existing-name variants not isolated. |
| 839-842,1636 | **C direct.** After restart edit a child import. Its reader ran ahead of the shorter file reader on both versions. No contrary rank found; transitive-only synthetic graph and live sibling not isolated. |
| 804,827-828,1464-1467 | **D pair.** Four edited manual node:test files, `maxParallel:1`, `status --at HEAD --run --all-missing --wait 13000`, then name f3 at 1.8 s. Both exit 3. Stable did not list the working files; beta started f0 through f3 in order. Not comparable for slot pairing. |
| 1335-1336 | **D broken.** Throw in Vitest config. Stable completes with 0 files (0), beta names listing failure (3). Does not create the individual closure failure or unkeyed listed file of the titles. |
| 1840-1842 | **B add.** Create an included test and immediately wait on it, then `run tests new.test.js`. Both exit 0 with one execution. Could not force the missed listing that the fixture injects. |
| 200,671,674,680,1213,1220-1222 | **Read in source code.** No install gate found (A/B above). Two revisions during the wait, a committed lock alone, first tier after recovery, slow request and transaction boundaries not isolated. |
| 1368,1376,1385-1386,1392,1395,1399,1406,1426 | **Read in source code.** B proves the two explicit policies only. Mid-run identity change, delete/recreate, shared writer, environment, patch, recorded-only import and slow global setup variants remain unverified. |
| 119-120,386-387,408,410-413,415,417-420,424,436,446-447,454-455,1550,1642,1645,1856-1857,1861-1862,1935 | **Read in source code.** No live remote or imported dormant inventory. Cannot establish missing-candidate proof, pin removal/restoration, wake on retry/held failure, extra wakes, package-specific keys or same-byte touches. |
| 759-761,958,1122,1125,1130,1257,1322 | **Read in source code.** No controlled lost remote, returning permit, successor or simultaneous timed-out report. Unknown settlement, aggregate deadline, wait logs and retry advice not proved. |
| 169,171,279,335,745,954,956,986,1487-1489,1530,1545-1547 | **Read in source code.** No clock control, half-queue contention, 5000-result lock load, prolonged gated retry or departing agent session. Drain order, grant logs and waiting clocks unverified. |
| 346,349,811,1048,1672,1763,1768 | **Read in source code.** Batch display above cannot establish which files rejoin or yield on precisely timed key, peer, progress or promotion changes. |
| 519,612,629,655,657,776-777,859,967,1135,1140-1141,1429-1430,1432-1434,1629-1630,1947 | **Read in source code.** No controlled failed recheck, ignored-path cleanup, setup/merge race, import backlog, invalid saved paths, concurrent refinement errors, vanished runtime or stopping crash. Native closure window 32 vs stable 16; no paired effect on user progress shown. |

High-cost `rust-code` IDs: 1,122,163,265,286,450,701,778,860,1024,1188,1270,1393,1541,1885. **Read in source code.** These guard absent or borrowed inputs, rollback, peer evidence, merge recovery, remote retries and stale results during edits. File and line per ID in the TSV. **Verified by experiment, 701:** B's inside-tree link advanced revision 0 to 1 on both. D's outside-tree `alias -> ../docs`, node:test requiring `alias/a.json`, with and without `inputs:["alias/a.json"]`: change 1 to 2, then `status --wait 3000 a.test.cjs` after 3 s. Stable fails (1); beta explicitly reports unsaved/unknown (3), not a current pass. Forced run fails on both. No stale-pass claim from a short delay (032-613, [linked folders](../tasks/beta-7.md#613-a-package-linked-to-a-folder-outside-the-worktree)).
