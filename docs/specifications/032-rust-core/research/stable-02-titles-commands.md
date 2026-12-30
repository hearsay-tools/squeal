# Stable 0.1.812 to 0.2.0-beta.255: commands (S5)

[Title ledger](stable-02-titles-commands.tsv), read in source code. IDs follow the S3 inventory (b54a6eee41), restricted to cli, harness, lint, ci, ci-action, proof, integration and e2e. Each ID denotes one literal title, not a count of parameter combinations. 622 and 623 are helper calls, not tests. `inner` includes installer mechanics without a native user outcome. Paths in short notes omit `rust/crates/squeal-`. All 5007 reviewed, none unread. I checked every sixth ordinary entry from each of eight readers and all reported differences. A code reference does not prove a test exists.

| rust-test | rust-code | decided | inner | missing |
| ---: | ---: | ---: | ---: | ---: |
| 543 | 3230 | 483 | 426 | 325 |

## Missing: verified by experiment

S = built tag `squeal--v0.1.812` (ace84ed8f3), B = published linux-x64 `squeal--v0.2.0-beta.255` (cd67d09146, SHA256 `dcb2e99334222151be859da99049716fbebddfbb3b1baeb7c45c7e85a6adfdce`). Isolated homes on Ubuntu 24.04, Node 26.15.1 except 151 (22.19.0). Each pair started the daemon and actually ran a failing sentinel (exit 1). Numbers below are GitHub Actions run IDs on `probe/s5-6524.182`. Results cover the stated examples, not every variant in a row.

### 1. Wrong result, silence, damage or no way back

| IDs | Reproduction and observation |
| --- | --- |
| 151 | 032-1185, 52684114079. Vitest test expects one eager `import.meta.glob('./plugins/*.ts')` match. Wait 3 s, `ci record`, `ci export`, clone, add a second match, commit, `ci select --base HEAD^ --export ../e.gz`. S selected 1 for listing, kept 0. B selected 0, kept 1, made 0 shards. Forced test failed on both. Same-commit imported lookup S pass (0), B unknown (3). After addition both lookups 3. |
| 287 | 032-1171, 52681008190. SIGKILL `ci record --out ../parts -- node --test a.test.cjs` during delayed `git ls-tree`. Helper ticks at kill and 5.2 s later: S 1 to 1, B 1 to 53. |
| 606-608 | 032-1171, 52679729514. Test calls `require(n)()` with `n='./x.cjs'`. Edit x, `code --base HEAD`: both 3. S warns 0 of 1, incomplete static closure. B stderr empty, JSON count still available. |
| 736-737 | Same run. Interrupt `code --base HEAD` while `nodeTest.prepare` and its child append every 40 ms. At CLI exit and 550 ms later, S [2,2] to [2,2] twice, B [2,2] to [16,16] (SIGTERM, JSON) and [16,15] (SIGINT, plain). No stdout. |
| 1300-1302 | 032-1174, 52681008190. Turn a passing a.test.cjs red, `status --json --wait 0 a.test.cjs`. Both 3 unsynced, S pending, B current/pass. Stall `git ls-files` 2 s, wait 300 ms: S current/fail, B current/pass. At 10 s both exit 1. Gate on selection, not the file state. |
| 1321 | 032-1175, same run. From sub/ with lookup-only baseline, `status --json ../a.test.cjs ../b.test.cjs`: S recommends `retry ../a.test.cjs`, B `retry a.test.cjs` (exit 1, sub/a.test.cjs missing). |
| 1767-1768 | 52683622148. Limit Vitest include. Have one passing test import an excluded-by-include `test/e2e/task-cli.test.ts`. Name the latter with `status --json` and `--wait 3000`: S 3 not-run, B 0 source/pass both times. Failing reader: both 1. |
| 2132 | 032-1180, rare, deferred. 52682713443. Commit installer sets executable on x.cjs with `git update-index --assume-unchanged x.cjs`. Test reads mode. `status --at HEAD^ --run --wait 16000`: S 3 not comparable, B 0 pass to pass. Control fail to pass on both, content rewrite 3 on both. |
| 2591-2592 | 032-1181, 52682713443 and 52683115874. First native update with package present but link removed: S leaves OpenCode plugin array empty, B restores it. With link only in opencode.jsonc and empty primary, S recognizes the link (fetch stub refuses), B writes it to primary too. |
| 3081-3082, 3232, 3311, 3889, 3892 | 032-1179, 52681970458. Codex without session env or CLI on PATH: S gives absolute command, B bare `squeal`. Unknown child stop creates no store on S but one on B. In Codex and Claude Code start parent and linked child, break child test (both child waits exit 1), deliver child tool event from parent, then end child. S reports CHILD_FAIL, consumers 2/2/1. B registers at parent revision 0 without failures, consumers 2/3/2. |

### 2. Less than stable or a changed safeguard

| IDs | Reproduction and observation |
| --- | --- |
| 175, 309 | 52681970458. `code --parts` missing input evidence: both name src/plugins/kept.ts. S JSON says why and counts 2 more. B omits both. |
| 631, 651, 691, 744, 789, 794, 800 | 52679729514 and 52681008190. `code --base HEAD` with outside loader failure, setup output, manual group, a 1 s budget or Vitest worker termination timeout. S explains scope, plan, budget and what counts. B loses progress and qualification in text. Manual group and short budget both exit 3 on each. Completed Vitest run still 0. |
| 893, 1360, 1411, 1438, 1446 | 52683115874. Change tracked red input at install or rewrite it inside the red test. S proves with unstored red, B refuses (3). |
| 906, 1383, 1386-1387, 1391, 2058 | 52684114079. Vitest folder count, installer adds ignored x.log on red only. S 3, refuses foreign green listing. B 0, green stored. `--repeat 2` gives 0 on both. Add ignored log both sides: S 3 needs folder, B 1 not green. Pristine both 1 not red. Different guard, no false proof demonstrated. |
| 1404-1405 | 52683115874. SIGKILL proof in red test. After 15 s ticks S 1 to 2, B 1 to 1. Next proof succeeds on both, S sweeps killed checkout and private HOME, B leaves both. |
| 1441 | 52683622148. Installer recreates `config/local` hidden by `--without`. S 3 not comparable, no runs. B hides after install, 1 not red. Without installer both 1. |
| 1748-1749, 1755 | 52684114079. Two slow files, one failing, one sleeps 5.5 s. `run --slow --wait 1800`: S 0, B 3 with 2 pending. At 10 s both 0, failure visible. |
| 2070, 2217 | 52683622148. Vitest reads tracked folder. `status --at HEAD^ --run`: S fail to pass. B not comparable, needs test/fixtures/. Extra ignored name refused by both. |
| 2094, 2134 | 52684114079. Commit run, 5.2 s test, 300 ms wait: B takes about 6 s, no alone/holder explanation. Both report installer failure in a separate control. Specific ping timing not isolated. |
| 2590, 2601, 2608 | 52683115874. Same-version update with 1 active daemon: S up to date (stub installer), still serves. B `update --yes --version 0.2.0-beta.255 --source <local assets>` warns, stops 1, activates same version. Next status has no daemon. |
| 3597, 3702, 3716 | 52681970458. Pi and OpenCode `hook bind` without CLI on PATH: B bare `squeal`. Idle delivery itself not exercised. |
| 4273 | 52683115874. Hold boundary mark lock, `stop --until-start`: S SQLite waits 1.699 s, exits 0, mark set. B native lock 0.009 s, exits 1, mark still soft. |
| 4448 | 52681970458. Turn Vitest optimizer on. SessionStart note S 1, B 0. Off: both 0. Status retains history on both. |
| 4768 | 52681008190. Warm Oxlint, force-add ignored vendor/kept/b.js with config. S warning/error, B unknown/error, not a silent pass. |

### 3. Wording

| IDs | Reproduction and observation |
| --- | --- |
| 1296, 1322, 2351, 2445 | 52681008190. From sub/ name missing or partial paths; name two lookup-only files; wait 350 ms with a test running. B lacks path suggestions, groups less and gives less about pending work. Both short waits 3. |
| 1655, 1769 | 52683622148. Checkpoint with a load error: S 1 file did not load, B 1 test (later status says file). Unlisted test with no reader: both 3, S not-run, B unmatched. |
| 1757-1759, 2464-2470 | 52681970458. Quiet wait with slow work: B lacks S's slow policy and next command on the quiet line. |

## Missing: read in source code, not determined by the paired examples

Each range below has a separate source finding per ID in the ledger. These are not additional confirmed faults. Sibling branches of an experiment are not assumed to have run. Not reproduced: artificial clocks, saturation, process races, injected legacy state and providers outside the isolated fixtures.

| IDs | What I could not confirm |
| --- | --- |
| 592-594, 596-600, 625-626, 689, 693-696, 740-743, 745, 747, 767, 770-775, 777-780, 790-791, 793, 796-797, 801-803, 807, 812-813, 816 | Gate rerun budgets, output order, estimates, setup, selection, stored advice, loader grouping and teardown variants. |
| 761, 814, 1409, 4856, 4859, 4917 | Load rerun and capacity explanations. No saturation induced. |
| 877, 883-888, 892, 917, 930-931, 933, 937-939, 946, 949, 956, 1364, 1366, 1431, 1436 | Comparison blockers beside keyed results, project/setup, remote, missing file and refusal distinctions. |
| 958-965, 981, 1496-1501, 1503-1504, 1506-1508, 1524-1525, 1527, 1558, 2219-2220 | Container consent, dormant remote, outages, retry cutoff and proxy text. |
| 1020-1021, 1025-1028, 1234-1236, 1272-1273, 1275, 1306-1310, 1313-1314, 1317-1320, 2352, 2358, 2401, 2429-2430, 2446-2449, 2453-2455, 2457, 2513-2514 | Named wait during discovery and handoff, retry grouping, claimant, tier, checkpoint and pool details. |
| 1100, 1102, 2576, 2589, 2610, 3511, 3536, 3697, 3699 | CLI detection, activation and restart warnings, package metadata and skills in actual harness hosts. |
| 1620-1621, 1624-1627, 1649, 1658, 1662-1664, 1668, 1676, 1681, 1684, 1688-1689, 1695, 1700, 1703, 1708, 1711, 1726-1727, 1732-1734, 1738-1739, 1765 | Retry and run lane, unread state, promotion, install, policy reload, lint waits, scheduler errors. In 52683622148 two overlapping checkpoint waits (500, 700 ms) both returned 3 on both, S separate IDs, B one ID. No stranded work shown. |
| 1770, 1773 | Pending discovery and pytest versions of the unlisted test case. |
| 2059-2060, 2066-2067, 2078, 2081-2084, 2097, 2099, 2102-2103, 2116, 2124-2126, 2138, 2140-2141, 2154, 2158-2166, 2168, 2185, 2211-2213, 2232 | Late directory changes, shared commit queues, group setup, timing, slot owners, listing, retry and CI provenance. |
| 2524-2529, 2539, 2547-2548, 2558, 4104 | Legacy stop, broken lock paths, socket replacement and old runner descendants. |
| 2652, 2662, 2692, 2697, 2715, 2717, 2764, 2766 | Deadline races, install, path truncation, discovery and warmup load. |
| 3273, 3306, 3400-3401, 3418, 3423, 3426-3427, 3430-3432, 3595, 4055, 4073, 4090, 4269 | Dead clients, internal forks, stopped or restarting daemon, expired consumers and live Stop retries. |

## Highest-risk rust-code (read in source code)

| IDs | What a regression would cost |
| --- | --- |
| 174, 349 | Uncertified input accepted, or a new file defeating CI narrowing. |
| 1399 | Proof for an unchanged test without the required changes. |
| 3324, 3849, 4199, 4374 | Missed handoff or owed registration, unnecessary Stop, or a second agent never hearing of uncovered edits. |
| 4549, 4724, 4899 | Stale importer, a thrown rule taking out its worker, or duplicate lint transitions. |
