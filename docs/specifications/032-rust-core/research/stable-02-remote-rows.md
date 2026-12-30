# S2. Stable remote repairs against Rust beta.255

**Keep two follow-ups after stable.** I found no demonstrated D18 blocker in this comparison. That is not a pass for all the rows below.

1. **Wrong result, lost feedback, damage, broken return:** none established as a beta regression against stable. A blocked request was not a completed checkpoint. A waiting edit did run when the other worktree gave up its slot.
2. **Less than stable, still honest:** the second worktree lacked the useful local listing and prompt named answer while its pool was full (026-54/66/70). A local runner used once stayed up past its idle time under remote edits (026-109). Neither experiment showed indefinite loss or damage.
3. **Presentation:** on return from remote execution the CPU wait line no longer said where the work came from (026-94). The change from running to queued reflects a real scheduling change. This is not a waiver for machine output under [032 D15](../spec.md#d15-which-differences-matter-2026-12-13).

## Paired observations

**Verified by experiment, [stable 0.1.812](https://github.com/hearsay-tools/squeal/tree/ace84ed8f3eb094a23aca0bf28fb20aa36366dfe) / [beta.255](https://github.com/hearsay-tools/squeal/tree/cd67d09146002c60db4092edb2645aa9b73f8d60)**, in that order throughout. Ubuntu 24.04, Node 26.13.0. Stable was built from its tag with the frozen lock and `pnpm run build`, not a checked-in bundle. Published beta `squeal-linux-x64.tar.gz`, SHA256 `dcb2e99334222151be859da99049716fbebddfbb3b1baeb7c45c7e85a6adfdce`. Private homes and real loopback SSH using `test/e2e/remote-sshd.ts`, as in [review 1160](../reviews/row-1160.md). The tests wrote name, cwd, pid and parent pid. A passing message alone did not establish placement.

**Smoke.** On-demand Vitest SSH, all lanes, remote planning and `remote-key`, lookup-only, `a.test.mjs` always local, `b.test.mjs` remote. `start`, `run tests --wait 30000`, `status --json`. Both had one execution in the checkout, one in the guest tree, 2 current of 2. [Corrected smoke](https://github.com/hearsay-tools/squeal/actions/runs/52675658947), [probe](https://github.com/hearsay-tools/squeal/blob/e24960a72183298bd71aa15cea18a150163bea89/docs/specifications/032-rust-core/research/probes/stable-s2/pair.mjs). Discard run 52675444611: bad fixture directory argument before launch, exit 1 on each despite green jobs.

**A. Full pool.** One Vitest file `b.test.mjs`, one SSH pool `box`, `maxLeases: 1`, same repository. Add detached worktree B with the same dependencies. `run tests` in A claimed slot 0. Start B, wait 2.3 s, append a comment to B's test, wait 1.5 s. In B, `status --wait 7000 b.test.mjs`, then `run --all --wait 7000`. One observation per build and mode, elapsed milliseconds, **all eight exits 3**:

| whenFull | named stable / beta | run stable / beta | B while blocked | 12.5 s after A `stop --until-start` |
| --- | ---: | ---: | --- | --- |
| wait | 457 / 7012 | 289 / 49 | 1 pending / unlisted, all counts 0 | both 1 current, revision 1 checkpoint, same slot path |
| not-run | 462 / 124 | 290 / 46 | 1 pending / unlisted, all counts 0 | neither executed B or completed a checkpoint |

Stable selected `b` and explained the lease immediately. Beta named `box 1/1` but reached the deadline waiting for the edit comparison and prescribed another wait. Under `not-run` it named the full pool and listing failure. Neither build executed B locally or marked a checkpoint complete while blocked.

**A2. Release without requesting a run.** Sample B 3.5 s after start, before editing. Both knew the verified machine triple. In both modes stable was listed with 1 unknown, beta was unlisted with four zero counts. So this is **not** evidence that beta dropped a previously listed pending file. Add unused code, then edit `b`. Both noticed the full pool. In `wait`, with no intervening run request, release A: both reached 1 current and no checkpoint. In `not-run`, `run --all` exited 3 on both, no automatic run after release, then a later edit reached 1 current on both. No permanently stranded edit shown. Vitest supports dormant listing (`engine/src/assembly/host/facts:87`). Whether a gate, setup failure or interruption prevented this early listing is undetermined. See `engine/src/assembly/remote/dormant/mod:131`, `remote/mod:187,236` in that assembly, `cli/src/status_wait/mod:278` and `cli/src/run/live/kept:108`. The D15 deadline decision concerns late verdicts, not permission to lose a selection.

**B. Idle local host.** Use smoke with `runner.hostIdleMinutes: 1`. Every 14 s append a comment only to `b`, then `status --wait 10000 b.test.mjs`, five times. Each build: 5/5 exits 0, `a` ran once, `b` six times, 2 current. Count local processes whose argv contains `runner-host` and the local bundle, checked against `a`'s parent. From first to last snapshot: **1 to 0 in 73.74 s / 1 to 1 in 74.62 s** (same beta PID). Not evidence that an idle *machine lease* leaked. **Inferred from source, same tags:** stable `src/core/runner-host/remote/lane.ts:1471` uses `invalidateIfLive`; beta `lane/placement:95` remembers opened, `lane/planning:130` calls ordinary invalidate, `engine/src/assembly/host/routed/local:303` can open and `daemon/src/registration/drive:695` renews idle activity. This explains a possible extension, not its maximum.

**C. Return to local CPU.** One host slot. Sibling repository `hold -- sh -c 'touch got; sleep 13'`. Check the marker. Guest-only Git failure (`fatal: not a git repository`), `whenLost: local`, `run --all --force --wait 30000`, `status --full` at 6 s. Stable: 1 running, “back from the remote, waiting for CPU”. Beta: 1 queued, waiting for CPU. Its Notes still explained the Git fallback. Stable also showed checkpoint progress under Outstanding; beta did not in that snapshot. Both 1 of 1 not current, then exactly one guest attempt and one local execution, exit 0, 1 current. This exercises the fallback path, **not** a dead SSH server. [032-551 implementation decision](../../../../rust/crates/squeal-scheduler/src/capacity/NOTES.md#L101): queue a remote return for new admission rather than holding a running tier.

[Comparison log](https://github.com/hearsay-tools/squeal/actions/runs/52675919395) and [A/B/C fixture](https://github.com/hearsay-tools/squeal/blob/45462180f5021ecc61681af2c69aeb282036c621/docs/specifications/032-rust-core/research/probes/stable-s2/pair.mjs); [supplement log](https://github.com/hearsay-tools/squeal/actions/runs/52676511655) and [A2 fixture](https://github.com/hearsay-tools/squeal/blob/552de643fb2ac1f57e93fc8df0b6b7cca59e5e33/docs/specifications/032-rust-core/research/probes/stable-s2/pair.mjs). Throwaway jobs in `.github/workflows/rust.yml` on `probe/s2-6524.175`, not product changes. Use each linked revision, group `compare` for A/B/C and A2. Checked `gh run view <run> --log`: both matrix sides printed `S2 exit=0` in each valid run. The inner outcomes above, not that wrapper, decide the findings.

## Repair ledger

**Read in source code, 0.1.812 against beta.255**, except the paired observations marked A to C and smoke above. Read [026](../../026-tiered-and-cloud-execution/spec.md), [archived](../../../board/archived/026-tiered-and-cloud-execution.md), [active](../../../board/active/026-tiered-and-cloud-execution.md) and [archived triage](../../../board/archived/triage.md) plus [active triage](../../../board/active/triage.md). All 108 rows headed `026-` there, including proposals and moved rows. Numbers are not contiguous. Crosswalk below includes changes filed elsewhere.

`same` means the stated behavior has a corresponding path and guard, not that every timing, output byte or provider was run. Tests are source references to regression assertions, not a test-run report. For `not found`, any cited test is the nearest control, **not** proof of the unverified part. A research or cleanup row with no shipped change has no independent runtime test. `missing` requires a paired observation. A decision about internals is not approval for every observable difference.

Rust paths: `crate/src/path:line` or `crate/tests/path:line` means `rust/crates/squeal-<crate>/{src,tests}/path.rs:line`. Bare places start at `remote/src/`. Tests starting `T/` start at `remote/tests/remote/`. `E/` = `engine/src/assembly/`, `D/` = `daemon/src/`, `C/` = `cli/src/`, `S/` = `scheduler/src/`. `policy.md` = `plugins/claude-code/skills/squeal/references/policy.md`, `skill test` = `test/harness/skill-pools.test.ts:26`.

### 026

| Row | Stable behavior | Beta place | Guard or probe | Verdict |
| --- | --- | --- | --- | --- |
| 026-01 | Cheap edits vs pre-PR tests: research only | `policy/src/deferred:15` | - | not found: no independent repair |
| 026-02 | Per-worktree sandbox study | `providers/mod:22` | - | not found: no boat benchmark port required |
| 026-03 | Helper vs short daemon study | `policy/src/exits:39` | - | not found: decision implemented by 09 |
| 026-04 | Agent37 region benchmark | `providers/agent37/mod:129` | - | not found: measurement, not a feature |
| 026-05 | Defer keying per runner until its moment | `policy/src/deferred:24`, `E/remote/dormant/mod:131` | `policy/src/exits:89`, `ps/tests/model:411`, `engine/tests/assembly/remote/routing/provisional:297` | not found: policy and execution gates exist, not proof of no early keying |
| 026-06 | One oxlint process on the common edit | `lint/src/provider/oxlint/cache:84` | `lint/tests/lint/pass:119` | not found: cache reuse tested, not spawn count |
| 026-07 | Group run limited to base diff | `C/run/args:132`, `C/run/narrow:118` | `cli/tests/run/mod:67` | same |
| 026-08 | Code checks measure at merge base under tiers | `C/code_gate/collect:49` | `cli/tests/code_gate/mod:5`, `cli/tests/code_gate/mod:170` | not found: base and measurement covered separately, not tier combination |
| 026-09 | Two-minute effective unused exit when deferred; show stale disk state | `policy/src/exits:39` | `policy/src/exits:89`, `daemon/tests/service/history_idle:55` | same for exit; not found for combined stale notice |
| 026-10 | SSH and command machines, list/sleep/prune | `providers/mod:22`, `C/remote/mod:26` | `T/providers_core/machines:51`, `cli/tests/remote/pools/live:27`, `T/connect/runner:4`, `cli/tests/remote/pools:128` | same |
| 026-11 | Share a machine across lanes, busy through connect and run, group and slow allowed | `daemon_lane/runner:95`, `lane/placement:103`, `lane/sleep:55` | `engine/tests/assembly/remote/routing/capacity:244`, `T/lane/daemon:377`, `engine/tests/assembly/remote/routing/lanes:81` | same |
| 026-12 | Plan on guest, including non-Vitest runners and Git awareness | `lane/planning:282`, `machine_share/owner:173`, `lane/placement:31` | `engine/tests/assembly/remote/routing/pytest:43`, `engine/tests/assembly/remote/routing:275`, `T/agent37/git:159` | same for remote planning; not found for exact Git flag forwarding |
| 026-13 | Disk probe on connect, mapped coverage from guest | `disk_check:70`, `coverage:143` | `T/ssh/disk:20`, `T/bundle/coverage:24`, `T/bundle/coverage:53`, `daemon/tests/registration/remote_results:108` | same for mapping and probe; see K for extra coverage |
| 026-14 | Key by verified machine, retain actual executing core per file | `remote_key:53`, `remote_key:118` | `T/settings/keys:96`, `daemon/tests/registration/remote_results:95`, `daemon/tests/registration/remote_taken:267` | same |
| 026-15 | Agent37 create, attach, tunnel, sleep/wake, bounded errors | `providers/agent37/mod:129`, `providers/agent37/tunnel/bridge:19` | `T/agent37/lifecycle:10`, `T/agent37/tunnel/limits:52`, `T/agent37/tunnel:150` | same |
| 026-16 | End-to-end dogfood evidence | `lane/placement:103` | `engine/tests/assembly/remote:49`, smoke | not found: split verified, not the original cloud run |
| 026-17 | Keep deferred files on mixed restart and early nudge | `E/remote/dormant/mod:131` | `engine/tests/assembly/proof/restored:281` | not found: restart control does not defer a runner |
| 026-18 | No interval with an ownerless machines lock | `registry/lock:53` | `T/registry/store:107`, `T/registry/store:269` | same |
| 026-19 | Coverage follows exact accepted or alternate key, not sampled unknowns | `E/remote/coverage:39`, `D/journal/coverage:20` | `daemon/tests/registration/remote_results:108`, `daemon/tests/registration/remote_results:95` | same key selection in source; not found for over-cap alternate assertion |
| 026-20 | Failed list is not a baseline; refusal names why; abort fresh acquisition | `summary:122`, `providers/agent37/mod:129` | `cli/tests/run/failed_runner:376`, `T/agent37/lifecycle:169`, `T/settings/summary:145`, `ps/tests/native/hosts:7` | same for status and abort; not found for every ps field |
| 026-21 | Narrow code and run agree on observed readers | `C/run/narrow:118`, `C/code_gate/scope:157` | `cli/tests/run/mod:67`, `cli/tests/code_gate/repairs:20` | not found: separate selections, no paired parity assertion |
| 026-22 | Install pinned pnpm/yarn without corepack, including repair | `package_manager:174` | `T/bundle/install:118`, `T/bundle/install:158` | same |
| 026-23 | Independent expiring admission tokens, isolate host loss, wait rather than run here | `lane/submit:55`, `lane/placement:152` | `T/lane/mod:23`, `T/lane/mod:57`, `T/lane/concurrent:6`, `engine/tests/assembly/remote/routing/lanes:81`, `engine/tests/assembly/remote/routing/capacity:216` | same |
| 026-24 | Refuse unsendable ignored evidence only for affected files, keep sibling | `lane/proof:131`, `lane/settle:43` | `T/lane/peer:135`, `T/lane/real:171` | same |
| 026-25 | Put installed manager on host PATH, including warm attach | `tree/install:19` | `T/tree/install:58` | same |
| 026-26 | Do not count guest bundle recorder as a dependency | `src/runners/process/recorders.ts:32` | `test/runners/node-test/recorders.test.ts:109` | same: shared JS adapter |
| 026-27 | Reject lower Git major/minor before local-key reuse | `git_version:66`, `lane/compare:187` | `T/ssh/git:5`, `T/ssh/git:37` | same |
| 026-28 | Remember which guest produced a failure and expose provenance | `D/results/remote:19`, `C/why/mod:162` | `T/lane/reports:19`, `daemon/tests/registration/remote:323` | same for producer; not found for paired status and why rendering |
| 026-29 | Agent37 template/login override and gzip Node fallback | `providers/agent37/mod:129`, `providers/bootstrap/node:9` | `T/agent37/lifecycle:192`, `T/agent37/node:65` | same |
| 026-30 | Separate SSH group, close reasons, bounded stop, one reconnect on non-timeout loss | `ssh/mod:104`, `lane/placement:152`, `lane/submit:17` | `T/ssh/process:140`, `T/agent37/tunnel:150`, `T/lane/peer:108`, `T/lane/concurrent:60`, `T/connect/transport:66`, `T/connect/stopping:8` | same |
| 026-31 | Wait, retry, proof distinguish active outage from recovery | `C/remote/outage:168`, `C/remote/outage:202` | `cli/tests/remote/outage:33`, `cli/tests/remote/outage:50` | same for wait and proof; not found for every retry branch |
| 026-32 | Pipeline 16 closure walks, expose phase, heal unknowns beyond sample | `E/remote/discover:16`, `E/remote/discover:318`, `E/remote/mod:330` | `engine/tests/assembly/remote/routing/discovery:68`, `engine/tests/assembly/remote/routing/discovery:78` | same width; not found for exact progress and over-256 recovery |
| 026-33 | No impossible remote minimum, pass granted workers, edits outside background budget | `admission:111`, `lane/submit:104` | `T/lane/mod:125`, `T/lane/mod:129`, `engine/tests/assembly/remote/routing/capacity:244`, `engine/tests/assembly/remote/routing/capacity:270` | same for grant path; not found for both child worker counts |
| 026-34 | Explain machine ownership in the skill | `policy.md:91` | skill test | same reference; not found for ownership assertion |
| 026-35 | Project setup after sync, before lookup; cache successful setup by content | `remote_setup:73`, `tree/install:74` | `T/connect/runner:84`, `T/tree/install:120`, `T/bundle/setup:71` | same |
| 026-36 | Missing or different global tool refuses; per-file commands route only matches | `commands_there:127`, `commands_there:205` | `T/ssh/commands:36` | same |
| 026-37 | Prune vanished worktrees on start, abort without deleting a replacement | `prune:83` | `daemon/tests/registration/remote:278`, `T/registry/prune:136`, `T/connect/prune:204`, `T/registry/prune:191` | same |
| 026-38 | Proof excludes runtime and written outputs, retains real ignored reads, refuses guest-only input | `E/remote/proof:218`, `lane/proof:189` | `T/lane/peer:135`, `engine/tests/assembly/remote/routing/proof:51` | not found for full browser case on this tag; see 1160 boundary below |
| 026-39 | Match refs, staged changes, conflict stages and intent without replacing files | `providers/bootstrap/git_index:53` | `T/providers_core/git:24`, `T/agent37/git:174`, `T/agent37/git:53` | same |
| 026-40 | Repair drift once, reject persistent config rewrite | `lane/compare:203`, `lane/attempt:64` | `T/lane/peer:203` | same |
| 026-41 | Browser prerequisites via always-local, setup and per-file commands | `lane/placement:31`, `remote_setup:73` | `daemon/tests/registration/remote_results:100`, `T/connect/runner:84`, `T/ssh/commands:36` | same mechanisms; no separate browser fix here |
| 026-42 | Leading-space intent-to-add, proposed only | `providers/bootstrap/git_index:17` | `T/providers_core/git:24` | not found: generic intent is not this spelling |
| 026-43 | Remove unused machines by age, keep the uncertain | `prune_unused:59`, `lease/clock:22` | `T/pool_router/prune:145`, `T/registry/prune:39`, `T/registry/leases:200` | same |
| 026-44 | On-demand start, hooks and snapshots do not force wake | `dormant:51`, `E/remote/mod:187` | `daemon/tests/registration/remote:83`, `daemon/tests/registration/publication:383`, `cli/tests/status_wait/remote:63` | same |
| 026-45 | Claim eligible machines and evict above keep cap by group | `lease/mod:81`, `lease/mod:116` | `T/registry/leases:120`, `T/connect/prune:172`, `T/registry/leases:34` | same |
| 026-46 | Claim, heartbeat and release machine and slot together | `lease/share:110`, `lease/share:222` | `T/registry/slots:98`, `T/registry/share:35`, `T/registry/leases:74` | same |
| 026-47 | Reuse repository tree with ownership switch | `connect/paths:26`, `tree/owner:64` | `T/pool_router/lifecycle:10`, `T/connect/runner:155` | same |
| 026-48 | First end-to-end lease slice | `lease/share:222` | `T/pool_router/lifecycle:10`, A | same for handoff, not a replay of cloud suite |
| 026-49 | Validate ordered pools, default modes and per-stack settings | `pools:144` | `T/settings/pools:20`, `T/settings:19` | same |
| 026-50 | Cap live slots, keep pool identity, handle lowered cap | `lease/slot:107` | `T/registry/slots:11`, `T/pool_router/routing:233`, `T/registry/leases:148` | same |
| 026-51 | Jest members also wait while dormant | `S/remote:36`, `E/host/facts:123`, `pool_router/dispatch:98` | `scheduler/tests/plan:277`, `engine/tests/assembly/remote/routing:275` | not found: remote Jest and dormancy separately |
| 026-52 | Walk stack, skip unreachable, bind refusal, respect current cap | `pool_router/walk:67` | `T/pool_router/routing/members:70`, `T/pool_router/routing:233`, `T/pool_router/routing:147` | same |
| 026-53 | Prune and list by pool, report slots separately | `registry/sweep:179`, `C/remote/list:25` | `T/connect/prune:243`, `T/pool_router/prune:210`, `cli/tests/remote/pools:87` | same |
| 026-54 | Wait for lease, name it promptly, retain request without early completion | `pool_router/timer:5`, `C/status_wait/mod:278`, `C/run/live/kept:108` | `T/pool_router/routing:102`, `T/pool_router/routing/members:210`, `cli/tests/daemon/remote_walk/kept:195`, A | missing prompt named answer (2); same kept work |
| 026-55 | Capped SSH tree per slot, not per worktree | `connect/paths:29` | `T/connect/runner:155`, A | same |
| 026-56 | Second end-to-end pool slice | `pool_router/walk:67` | `T/pool_router/routing:102`, A, A2 | same for full and freed slot |
| 026-57 | Skill gives stack example and defaults | `policy.md:130` | skill test | same |
| 026-58 | Name lost machine and retry without leaving a request stranded | `C/remote/outage:202`, `E/remote/mod:261` | `cli/tests/remote/outage:50`, `engine/tests/assembly/remote/routing/idle/wake:19`, `daemon/tests/registration/remote:323` | same for named recovery; not found for exact retry end |
| 026-59 | Bound disk recheck and replacement, show next try, no false pass unlisted | `disk_recheck:115`, `summary:166` | `T/lane/daemon:122`, `T/ssh/recheck:223`, `cli/tests/remote/outage:33`, `cli/tests/remote/outage:13` | same |
| 026-61 | CI import alone stays dormant | `E/remote/wake:6` | `engine/tests/assembly/remote/routing/provisional:261` | not found: seed is not necessarily a CI import |
| 026-62 | Wake on new code or environment even when listed | `E/remote/mod:224`, `E/remote/wake:6` | `daemon/tests/registration/remote:83`, A2 | same for code; not found for isolated environment wake |
| 026-63 | Measure dormant listing cost | `E/remote/dormant/list:79` | - | not found: historical measurement only |
| 026-64 | Remote-only default remote-key, listing opt-out | `pools:144`, `pools:213` | `T/settings:19`, `daemon/tests/registration/remote_dormant:59` | same |
| 026-65 | Remember last verified triple by lane or pool | `registry/verified:47` | `T/registry/store:125`, `T/lane/daemon:42` | same |
| 026-66 | Local listing while dormant, stop its temporary hosts | `E/remote/dormant/list:15`, `E/remote/dormant/list:79`, `E/remote/dormant/list:206` | `daemon/tests/registration/remote_dormant:164`, `daemon/tests/registration/remote_dormant:82`, A2 | missing early listing in A2 (2), not absent universally |
| 026-67 | Adopt hits provisionally without launching a tier | `E/remote/dormant/mod:150`, `S/remote:36` | `daemon/tests/registration/remote_dormant:37`, `daemon/tests/registration/remote_dormant:105`, `scheduler/tests/plan:277` | same where listed |
| 026-68 | Wire listing around imports without clobbering later work | `E/remote/dormant/mod:150` | `daemon/tests/registration/remote_dormant:216`, `daemon/tests/registration/remote_dormant:82` | not found: race controls, not exact import ordering |
| 026-69 | Stored package closure equals walked key, moved to 025-59 | `engine/src/keying/reads:370` | - | not found as separate 026 repair |
| 026-70 | Report dormant selection and pending readers while unbound | `E/remote/mod:236`, `C/status_wait/mod:278` | `cli/tests/daemon/remote_walk/kept:195`, A, A2 | missing selection in A (2); not a proven loss after listing |
| 026-71 | No baseline completion when wake binds nothing | `E/remote/mod:236` | `cli/tests/daemon/remote_walk/kept:195`, `cli/tests/daemon/remote_walk/kept:232`, `scheduler/tests/plan:294`, A2 | same for blocked work and checkpoint |
| 026-72 | Structured not-run reason, including merged parts | `lane/outcome:33`, `store/src/not_run:21` | `store/tests/not_run:28`, `text/tests/work_decode:87` | same |
| 026-73 | Scheduler heals only eligible outage reasons | `S/remote:26`, `E/remote/mod:330` | `daemon/tests/registration/remote:323`, `engine/tests/assembly/remote/routing/capacity:216` | same classification; not found for all reason combinations |
| 026-74 | Store and read reasons, including legacy records | `store/src/not_run:13`, `C/remote/outage:168` | `store/tests/not_run:60`, `cli/tests/remote/outage:88` | same |
| 026-78 | Hook timing investigation dropped | - | - | not found: no repair to carry |
| 026-79 | Explicit null suppresses old parsed reasons | `store/src/not_run:13` | `store/tests/not_run:16`, `cli/tests/remote/outage:88` | same |
| 026-80 | Consistent not-run reports on fallback | `lane/outcome:5`, `lane/outcome:68` | `T/lane/reports:19`, `engine/tests/assembly/remote/routing/capacity:216` | same |
| 026-81 | One summary to status facts | `summary:298` | `T/settings/summary:145`, `T/settings/summary:216` | same |
| 026-82 | CLI outage uses those facts and the original reason | `C/remote/outage:52` | `cli/tests/remote/outage:50`, `cli/tests/remote/outage:88` | same |
| 026-83 | Regroup fallback, preserve refusal vs loss | `lane/placement:152`, `lane/outcome:68` | `engine/tests/assembly/remote/routing/capacity:183`, `engine/tests/assembly/remote/routing/capacity:216` | same for placement |
| 026-84 | Run host owns return to local capacity | `lane/placement:69`, `S/capacity/handoff:130` | `engine/tests/assembly/remote/routing/capacity:183`, `scheduler/tests/returns:157` | different on purpose: 032-551, see C |
| 026-85 | Central retry limits for grant, reconnect, proof | `lane/submit:76`, `lane/placement:164`, `lane/attempt:64` | `T/lane/peer:108`, `T/lane/peer:203` | not found: limits live apart, no combined budget test |
| 026-86 | Size remote ask from one view of widths | `lane/submit:7` | `remote/src/lane/sizing_tests:103`, `T/lane/grant:29` | same |
| 026-87 | All async runner methods dispatch through pool | `pool_router/dispatch:98` | `T/pool_router/routing/members:70` | same typed dispatch, not a JS list (032 D17) |
| 026-90 | Third returned grant then one reconnect, test held | `lane/submit:76`, `lane/placement:164` | `T/lane/peer:108` | not found: only single lost admission covered here |
| 026-94 | Show CPU wait after returning from guest | `lane/placement:74`, `D/registration/drive/host_wait:83` | `engine/tests/assembly/remote/routing/capacity/returns:148`, `engine/tests/assembly/remote/routing/capacity:183`, C | different on purpose: 032-551 queue; origin wording lost (3) |
| 026-95 | First waking edit runs affected tests even under lookup-only | `E/remote/mod:224` | `engine/tests/assembly/remote/routing/idle/edits:11`, `engine/tests/assembly/remote/routing/idle/edits:23`, A2 | same |
| 026-96 | Superseded host cannot write, set up or serve a taken tree | `tree/host:78`, `tree/owner:64` | `T/tree/lifecycle:126`, `T/tree/ownership:103` | same |
| 026-97 | Late heartbeat needs confirmed free daemon lock | `lease/clock:22` | `T/registry/leases:200` | same |
| 026-98 | On lease loss while busy, close when free, never across next wake | `machine_share/loss:46` | `T/pool_router/lifecycle:90`, `T/pool_router/races:60` | same |
| 026-99 | Failed start releases acquired machine | `E/remote/mod:53`, `machine_share/exit:74` | `T/pool_router/command_exit:65`, `T/lane/daemon:185` | same for exit during start; not found for exact 30 s ceiling |
| 026-100 | Shared proxy path, safe peer errors, reload changed CA even with same metadata | `providers/proxy/mod:151`, `providers/proxy/roots:64` | `T/agent37/api:48`, `T/providers_core/tls:167`, `T/proxmox/api:8`, `T/proxmox/proxy:114` | same |
| 026-101 | Adopt runtime-selected dormant results only on real hit | `E/remote/dormant/mod:222` | `daemon/tests/registration/remote_dormant:37`, `daemon/tests/registration/warm:213`, `daemon/tests/registration/remote_taken:167` | same for hit and unmade guard |
| 026-102 | Prefer pools.json, fallback only on absence; policy veto permits local | `settings/load:105`, `policy_remote:54` | `T/settings:58`, `T/lane/daemon:241` | same |
| 026-103 | Pools CLI, deprecated remote alias, help first | `C/remote/mod:26` | `cli/tests/remote/pools/help:63`, `cli/tests/remote/pools/live:27` | same |
| 026-104 | Skill names new file, command and local exception | `policy.md:91` | skill test | same |
| 026-105 | Collapse missing runtime conflicts by path and reason, keep readers | `text/src/detail/runtime:52` | `text/tests/detail:65`, `test/contracts/status-detail/detail-cases.ts:109` | same grouping; smaller golden case |
| 026-106 | Rekey observed missing runtime file and wake readers | `engine/src/keying/index:381`, `E/remote/wake:6` | `engine/tests/keying/impact:113`, `engine/tests/assembly/discovery/edit:176` | not found for deletion waking the dormant machine |
| 026-107 | Keep unsyncable ignored local input here when allowed; do not relabel sibling | `lane/proof:189`, `lane/settle:59` | `T/lane/real:171`, `T/lane/peer:241` | same |
| 026-108 | Replace vanished machine, fresh demand beats backoff, recover debt after restart | `machine_share/acquire:218`, `E/remote/mod:261` | `T/pool_router/lifecycle:29`, `T/agent37/lifecycle:192`, `engine/tests/assembly/remote/routing/idle/demand:22`, `daemon/tests/registration/remote_restart:56`, `daemon/tests/registration/remote:323` | same for those paths; see R for remaining cases |
| 026-109 | Release idle run-only local host under continued remote planning | `lane/planning:130`, `D/registration/drive:695` | B | missing at sampled deadline (2) |
| 026-110 | If runtime identity moved, requeue rather than lose completion | `engine/src/keying/index:381` | `engine/tests/keying/impact:113`, `engine/tests/assembly/remote/routing/proof:111` | not found: ordinary mid-run edit is not this identity race |
| 026-111 | Run-created input does not require an initial hit; verify presence at end | `engine/src/keying/policy:219`, `tree/host:184` | `engine/tests/keying/impact:113`, `engine/tests/assembly/proof/stored:98`, `engine/tests/assembly/remote:49` | same for missing guard; not found for exact fresh run count |
| 026-112 | Judge sent snapshot, leave mid-run local edit to scheduler | `lane/proof:96` | `T/lane/peer:178`, `engine/tests/assembly/remote/routing/proof:111` | same |
| 026-113 | Require created output on the executing tree and active file | `tree/host:184`, `lane/proof:222` | `T/lane/real:117`, `daemon/tests/service/boundary/unmade:74` | same for presence; not found for every override subset |
| 026-q1 | Unify registry and tree locks, proposed | `registry/lock:53`, `tree/lock:59` | `T/registry/store:107`, `T/tree/ownership:103` | not found: still distinct, no promised user change |
| 026-q2 | Delete unused TS lane wrappers, proposed | `daemon_lane/runner:95` | - | not found: no independent behavior |
| 026-q4 | Share process-group hook helper, proposed | `providers/hook/process:149` | `T/providers_core/machines:98` | not found: no independent behavior |
| 026-q5 | Share process start builders, proposed | `daemon_lane/runner:95` | - | not found: no independent behavior |

### Other paths and cross-cutting controls

| ID | Stable behavior | Beta place | Guard or probe | Verdict |
| --- | --- | --- | --- | --- |
| V | 021-13/14 project veto, SSH bundle executes in guest; identity changes preclude reuse | `policy_remote:54`, `bundle:127`, `lane/compare:87` | `T/lane/daemon:241`, `T/connect/runner:4`, `daemon/tests/registration/remote_taken:233`, `daemon/tests/registration/remote_taken:267` | same |
| V2 | 021-22 separate coverage policy from comparing installs, pins and variables | `environment:35`, `environment:64`, `remote_key:157` | `T/settings/keys:96`, `T/lane/real:266`, `engine/tests/assembly/remote/routing/capacity/pytest:255` | same for machine and Node checks; not found for isolated coverage-only diff |
| V3 | 021-23 require matching commands and Git; strip false Git failure before return | `commands_there:127`, `lane/settle:5` | `T/ssh/commands:36`, `T/lane/peer:241`, C | same |
| V4 | 021-24/25 cold transfer and restore: compressed bytes, modes, one repair and install lock | `tree_wire/codec:33`, `tree/install:26`, `tree_install:68` | `T/bundle/wire:113`, `T/bundle/wire:20`, `T/bundle/pnpm:12`, `T/tree/install:10` | same for transfer and repair; not found for default cache location assertion |
| V5 | Remote CPU optimization: cache blobs without stale reuse, check attributes, patches and Git bundle HEAD | `tree/git:88`, `blob_cache:91`, `providers/bootstrap/bundle_cache:64` | `T/bundle/cache:34`, `T/bundle/cache:88`, `T/agent37/git:128` | same for cache controls; not found for every mode and lockfile variant |
| V6 | 021-40 keep excluded files local and invalidate previously opened local side | `lane/placement:31`, `lane/planning:112` | `daemon/tests/registration/remote_results:100`, `T/lane/daemon:223`, smoke | same split; see B for idle cost |
| V7 | 028-07b Jest on SSH, no local install needed | `daemon_lane/runner:95`, `lane/planning:282` | `engine/tests/assembly/remote/routing:275`, `engine/tests/assembly/remote/routing/contract/ends:41` | same for listing and stop; not found for exact deferred key rule |
| H | 021-21 remote ceiling and tokens; no launch without admission, unused grant expires | `admission:111`, `admission:136`, `lane/submit:55` | `T/lane/mod:23`, `engine/tests/assembly/remote/routing/capacity:158`, `T/lane/concurrent:6` | same |
| H2 | 021-46 wholly remote backlog uses guest width, local fallback competes here | `S/asked:45`, `S/plan:384`, `lane/placement:69` | `scheduler/tests/plan:186`, `engine/tests/assembly/remote/routing/capacity:140`, `engine/tests/assembly/remote/routing/capacity:183` | same admission; 032-551 changes return as in C |
| H3 | 011-499 promoted remote batch uses guest width; mixed batch local with tail preserved | `S/plan:346`, `S/asked:45` | `scheduler/tests/promoted:22`, `scheduler/tests/promoted:47`, `scheduler/tests/promoted:134` | same |
| I | 026 wave fixes: running work and exec tokens prevent idle sleep, fresh call wakes, retire shared connect before exit | `lane/sleep:55`, `machine_share/sleep:90`, `machine_share/exit:74` | `T/lane/close:134`, `T/lane/daemon:270`, `T/lane/concurrent:119`, `engine/tests/assembly/remote/routing/idle:233`, `T/pool_router/lifecycle:49` | same |
| I2 | 026 wake and disk: replacement failure keeps claim, recheck does not grant another idle period | `disk_recheck:115`, `disk_recheck:175` | `T/ssh/recheck:223`, `T/ssh/recheck:252`, `engine/tests/assembly/remote/routing/idle/whole:197` | same for rechecks and idle retry |
| I3 | 021/026 orderly shutdown: stop both controllers, do not confuse signal with receipt, preserve proven siblings only | `lane/submit:17`, `lane/settle:74`, `connect/run:53` | `T/connect/transport:66`, `T/lane/concurrent:137`, `T/lane/concurrent:30`, `T/lane/peer:241`, `engine/tests/assembly/remote/routing/lanes:107` | same |
| I4 | Do not promote a superseded late result; keep committed work when retiring between writes | `D/results/mod:187`, `D/journal/coverage:20`, `E/run:58` | `daemon/src/results/inventory/tests:330`, `daemon/tests/results/evidence:94`, `daemon/tests/registration/remote_retirement:60`, `daemon/tests/registration/remote_retirement:71` | same for tested cuts; not found for every stop plus reconnect interleaving |
| J | 011-486 deleted path survives coalescing, failed invalidate and later edit | `lane/planning:22`, `lane/planning:92` | `T/lane/peer:81` | same |
| J2 | 011-493 rediscover tests on fresh connection or edits during listing, recheck Node pins | `lane/planning:233`, `E/remote/discover:129` | `T/lane/real:266`, `engine/tests/assembly/remote/routing/idle/handover:6` | same for relist; not found for named touch preserving the exact Vitest process |
| J3 | 018-106 freeze declared input selection per run even on resend | `lane/placement:159`, `lane/proof:66` | `T/tree/host:123`, `T/lane/real:117` | same |
| J4 | 018-111 bound literal pathspecs by bytes and count, do not conflate distinct Git names | `tree/git:14`, `tree/git:61` | `T/tree/sync:28`, `T/tree/sync:4` | same |
| K | 015-130 publish mapped coverage against proven result, not a pending run | `E/remote/coverage:39`, `D/journal/coverage:20` | `daemon/tests/registration/remote_results:108`, `daemon/tests/registration/remote_retirement:60`, `daemon/tests/registration/remote_retirement:71` | different on purpose: 032-726 also stores proven guest node:test coverage |
| L | 029 provider traits, Proxmox task status, log tails, VM clone, disk, bootstrap, replace deleted guest, persist changed target | `providers/mod:22`, `providers/proxmox/task:72`, `providers/proxmox/acquire:183`, `machine_share/acquire:218` | `T/proxmox/acquire:9`, `T/proxmox/api:71`, `T/proxmox/cleanup:142`, `T/proxmox/acquire:111`, `T/pool_router/lifecycle:29` | same in provider tests; not a live hypervisor run |
| N | 025-46 lower priority on launch of remote host and workers | `connect/paths:48` | `ps/tests/native/hosts:136`, `engine/tests/assembly/nice:55` | not found: argv construction, not effective guest thread priority |
| P | 030 exec pinned through sweep; dirty mark survives failure, must not clean a new owner | `exec_host/lanes:119`, `tree/owner:113`, `tree/owner:128`, `C/exec/mod:145` | `T/connect/exec:77`, `T/connect/exec:162`, `cli/tests/hold_exec/mod:205` | same |
| P2 | 030 local hold competes for permits, refuse on error, clean up after lost command | `C/exec/mod:62`, `D/registration/remote/mod:224` | `cli/tests/hold_exec/capacity/contention:25`, `cli/tests/hold_exec/capacity/refusal:13`, `cli/tests/hold_exec/admission:73`, `cli/tests/hold_exec/protocol:26`, C | same for admission and release; not found for exact ps display |
| R | 026-108 additional cuts: answer during slow recovery; retry lost machine with instructions; keep owed requests | `E/remote/mod:261`, `C/run/live/kept:110`, `C/remote/outage:202` | `cli/tests/daemon/remote_walk/held:54`, `cli/tests/daemon/remote_walk/lost:31`, `cli/tests/daemon/remote_walk/held:134`, `daemon/tests/registration/remote_restart:50` | same for those cuts; not found for old daemon warning, prompt dead-end wait or exact predecessor request transfer |
| R2 | 011-498 busy dormant apply retries without freezing writer or losing listing | `E/remote/dormant/mod:150` | `daemon/tests/registration/remote:83`, `daemon/tests/writer/mod:126` | not found for exact busy retry during apply |
| R3 | 023-94 commit daemon listing or lease failure is not a successful check | `C/status_at/mod:134` | `cli/tests/run/repo:121` | not found: ordinary repo command is not commit daemon proof |
| W | 001-307/312 and 005 warm-up forces own checkpoint, scope ignored reads and exclude declared ones | `E/run/warmup:6`, `C/status_wait/mod:520` | `cli/tests/status_wait/warm:47`, `cli/tests/status_wait/warm:5`, `cli/tests/run/second_worktree:129`, `cli/tests/status_wait/mod:280` | same core warm-up; not found for original slow wait explanation |
| W2 | 005 setup includes Jest, guards missing install, offers mixed commands | `C/setup/plan:195` | `cli/tests/setup/projects:115`, `cli/tests/setup/projects:128`, `cli/tests/setup/projects:152` | same for Jest; not found for partially listed containers |
| Q | Shared tier planning: order edits and backlog, size to grants and wall, keep promotions | `S/plan:58`, `S/plan:384` | `scheduler/tests/plan:164`, `scheduler/tests/plan:20`, `scheduler/tests/plan:208`, `scheduler/tests/plan:87` | same invariants; not found for historical timing constants |
| Q2 | Slow and named groups: own lane, manual/commit gates, follower and load waits | `S/groups:127`, `S/groups:246` | `scheduler/tests/deferred:116`, `scheduler/tests/deferred:154`, `scheduler/tests/deferred:62`, `scheduler/tests/lanes:273` | same invariants; not found for old per-lane shutdown timing |
| Q3 | Revision fences, incomplete work, stale replies and retries belong to their key | `S/runs:242`, `D/results/mod:187` | `daemon/src/results/inventory/tests:330`, `scheduler/tests/repeated:87`, `daemon/tests/results/evidence:94`, `engine/tests/assembly/listings:237` | same core fences; not found for each old growth or retry variant |
| Q4 | Cancellation, yields, cuts and overrun keep newer work eligible | `S/runs:133`, `S/beside:35` | `scheduler/tests/backlog_cancellation:87`, `scheduler/tests/runs:272`, `scheduler/tests/runs:328` | same for queue invariants; not found for each timing edge |
| Q5 | Local pool: host ceiling, background share, demand, waiter age and cap | `S/capacity/host/pool:128`, `S/capacity/handoff:130` | `scheduler/tests/capacity_host/policy:110`, `scheduler/tests/capacity_host/policy:170`, `scheduler/tests/capacity/handoff:335`, `daemon/tests/host_pool/siblings:20` | same cap principle; not found for every clock or load sample |
| Q6 | Named waits, synchronization and file selection end only on sufficient evidence | `C/status_wait/mod:124` | `cli/tests/status_wait/boundary:194`, `cli/tests/status_wait/remote:16`, `cli/tests/status_wait/remote:25` | not found for old socket, focus and promotion details; D15 032-512 changes deadline |
| Q7 | Write lease, command hold and connection release are not shared machine leases | `D/service/hooks/fence:80`, `D/host_pool/lease:194` | `daemon/tests/service/control:14`, `daemon/tests/host_agent/lifetimes:15` | not found for all former client pauses and lock handoffs |
| Q8 | Local process worker pooling, reuse and close at safe boundary | `E/host/routed/local:303` | `engine/src/assembly/host/routed/local:462` | not found for JS warm-worker recycling and transform eviction |
| V8 | 027-04 do not send a container-configured project to the guest or host | `E/remote/mod:86` | `cli/tests/status_wait/pruned:244` | not found: container execution alone does not test competing routes |
| V9 | Reject malformed coverage per record and clean up payloads that were not selected | `coverage:52`, `coverage:143`, `coverage:202` | `T/bundle/coverage:142`, `T/bundle/coverage:53` | same |
| I5 | Heartbeat alone cannot extend a stuck remote call or run | `connect/channel:35`, `connect/pump:216` | `T/connect/transport:162`, `T/lane/concurrent:60` | same |
| I6 | Failed local creation can be tried again after invalidation | `E/host/routed/local:205`, `lane/planning:130` | `T/lane/close:78` | not found: creation precedes caching but no direct failed-open retry guard located |
| I7 | Take Git lease after grant, stop pending guest refresh without losing local Git reads | `lane/submit:99`, `machine_share/git:74`, `machine_share/git:93` | `T/pool_router/lifecycle:190`, `T/agent37/git:53` | same |
| I8 | Scope machine owner to worktree, recheck after pause, never publish against another lease; preserve registry interop | `lease/clock:75`, `machine_share/acquire:124`, `registry/lock:210` | `T/pool_router/handoff:18`, `T/pool_router/handoff:22`, `T/pool_router/handoff:26`, `T/registry/compat:5`, `T/registry/compat:79` | same |
| I9 | Stop retrying retained setup failure, serialize pending send and avoid local fallback on cancellation | `lane/attempt:64`, `lane/planning:92`, `lane/settle:59` | `T/bundle/setup:71`, `T/lane/peer:81`, `T/lane/peer:241` | same for pending and cancel; not found for setup attempt count |
| R4 | 011-460/485 wait for wake, distinguish first install from a change, retire absent files on a fresh list | `E/remote/mod:198`, `E/remote/dormant/mod:150`, `D/results/write:133` | `daemon/tests/registration/remote_dormant:216`, `daemon/tests/registration/remote_restart:97`, `daemon/tests/registration/remote_dormant:82` | not found for exact first-stamp and retirement cuts |
| R5 | Refresh traits on rebind and avoid concurrent prune/import destruction | `S/remote:41`, `pool_router/walk:257`, `registry/sweep:179` | `scheduler/tests/plan:277`, `T/registry/prune:78` | same for rebind; not found for exact import race |

### What this does not establish

**Read in source code, same tags.** The tests distinguish the following events:

- **Machine unreachable vs gone.** `T/pool_router/lifecycle:29` first changes the SSH target. A failed wake retains the machine id. Confirmed absence drops it, and the next reach returns a different id (`machine_share/acquire:218`). A transient outage alone is not permission to provision again.
- **Lease vs idleness.** `T/registry/leases:200` checks a real daemon lock after heartbeat expiry. `T/tree/lifecycle:126` hands the tree to B and checks that A cannot even delete B's package file. `T/pool_router/lifecycle:49` holds two command tokens, releases one, then the other; only then should idle sleep signal once. This is separate from B's local process count.
- **Sync vs proof.** `T/lane/peer:81` rejects a delete, submits a change, and expects the delete on relist (`lane/planning:92`). `lane/proof:189` separates an unsent guest-only path from an existing ignored host path and a resendable tracked difference. `T/lane/real:171` checks both local fallback and refusal for the ignored input. `T/lane/real:266` changes the Node pin after a proven run. Matching Git, tool versions and the executing key are separate checks, not interchangeable evidence.
- **Lost connection vs stop.** A non-timeout drop under `not-run` may reconnect once; a timeout returns without that reconnect. Loss of lease is not permission to delete the successor's machine. If a stopped run replies, cancellation is not a blanket discard or a pass. `lane/settle:74` filters false Git failures and keeps proven completions before the interruption check. The daemon retirement tests fence result and coverage separately. No controlled physical disconnect or late-packet injection was performed on the release pair. A and B tested release of a slot and ageing of a local host, not those races. These are assertions read, not timings measured here. The provider tests use fixtures. No conclusion here about real vendor availability or hardware.

**1160 boundary, read in source code.** `git merge-base --is-ancestor df4759d331 cd67d09146` exits 1. The [1160 candidate](https://github.com/hearsay-tools/squeal/commit/df4759d33172ac9a0656a71c30a077091200f1ff) adds `lane/computed.rs` and changes proof and settlement relative to this beta. Its [corner and outage observations](../reviews/row-1160.md) cannot be credited to beta.255. In particular neither an ordinary ignored local input nor a split report proves the computed browser module exception. I did not classify that already identified repair as a new paired finding. Paired-Node tests in `daemon/tests/registration/remote_results` are marked ignored unless explicitly selected. They describe intended guards, not an ordinary CI pass.

## Stable commit index

**Read in source code, stable through `ace84ed8f3`.** Each hash maps to the behavior, Rust place, guard and verdict of its ledger row above. Numeric IDs mean 026. A commit can touch several behaviors; follow each applicable row. Refactors and review repairs inherit the observable invariant, not an assertion that Rust copied their mechanism. `Q` rows keep early shared scheduler changes separate from remote-machine claims. `X` are search hits with no independent machine repair (for example CI Git remotes, release packaging, import housekeeping and unrelated container changes). No Rust parity verdict is inferred from those hits.

The repository puts remote under `src/core/runner-host/remote`, tiers under `src/core/scheduler`, not literal top-level directories. Start with `git log --no-merges --reverse --format='%h %s' ace84ed8f3 -- 'src/*remote*' 'src/*tier*' 'src/*pool*' 'src/*ssh*' 'src/*-lease*' 'src/*/lease*' 'src/*warmup*' 'src/*warm-up*' 'src/*sync*'` (480 commits). Also check source subjects, current filenames and changes to remote, warm-up, `whenLost` and `whenFull` references outside those paths. There were no merges matching those pathspecs. The index covers 725 distinct hashes including 245 additional hits, 59 of the 725 marked X. A semantic change with no matching name, reference or subject could escape this search. The source walk does not establish exact parity for every historical race or formatter.

| Ledger | Stable commits |
| --- | --- |
| 05 | `8f87222c96`, `cf9fef0856`, `b51329afcd`, `ea065e0a81` |
| 06 | `33a79f7253`, `1e5c12af5c`, `5bd2d988e1` |
| 07 | `9d9d7796a5`, `1e40ba527c`, `099e59a2c2` |
| 08 | `b7d1ebc6f6`, `6a5e271419` |
| 09 | `aa68637de6`, `87f88308e5`, `5a01e2244d`, `e16b9091da`, `181859ed3e`, `e8eb12dc18`, `84cc75a05f` |
| 10 | `2679337437`, `5e5c3f40f2`, `31e6c56b2e`, `2bb5f1caad`, `ebb62b8c53`, `fb90ae32c3` |
| 11 | `e0c94ed140`, `8ce95636eb`, `fd3db54d6c`, `b2e9594b11`, `e102e6bc07`, `f3575e654e`, `328628b6be`, `cd4fb9061e`, `1e8cb79098`, `7f87c182de`, `7ab331e990` |
| 12 | `ae7092723f`, `374559a64e`, `faf913615b` |
| 13 | `50b2da8bde`, `f50c76bae9`, `876af18f58`, `332a0d54c8`, `d68426dc5d` |
| 14 | `0865303e72`, `1501476d53`, `fda660048f`, `921d60dcf3`, `5a7d1e891d`, `2bef14db89` |
| 15 | `1ef4256909`, `deb326045a`, `d6758a9bc1`, `44df1fb59a`, `e32ad6120d`, `faf913615b`, `f24f4380e1` |
| 17 | `36be72c8ba`, `ebd2085020` |
| 18 | `31e6c56b2e`, `5327e2fc2b` |
| 19 | `876af18f58`, `dff3d36ee3`, `7acbdcb73b`, `d9348ce020` |
| 20 | `df1d3c0474`, `4a75b6d06a`, `69fdb5426d`, `c1d70ad679`, `5b6cfc2cdf`, `e5a8998bfe`, `f59f1a5dd4` |
| 21 | `3f0e826ee3`, `9bf0245b0d`, `28ed66000b`, `213ab8463b` |
| 22 | `4a503e5d45`, `278c805e6e`, `09cd4357f8` |
| 23 | `e1ad9b02b8`, `0eb50e80fc`, `005aa2c665` |
| 24 | `40675875cb`, `a36eed8d84` |
| 25 | `a5ab42d989` |
| 26 | `3fbe35e9fb` |
| 27 | `9c39281bf1`, `09cd4357f8` |
| 28 | `69fe194471`, `be0536681a` |
| 29 | `871890a222` |
| 30 | `c1703a9a0f`, `6e988120b4`, `b21f7289ea`, `14f9307998`, `4fb2b54d91`, `65cab7ea13`, `647d052d9e` |
| 31 | `c469e2d85f`, `647d052d9e`, `3f312f3eb0` |
| 32 | `65cab7ea13`, `e6ba8b9bc9`, `a9e95841a4` |
| 33 | `b8a49be9a5`, `b3b32f7fad` |
| 35 | `ab841a0ec8`, `3e7072714c` |
| 36 | `70d7967f88`, `3e7072714c` |
| 37 | `9510c4045f`, `d15302ad88`, `92770eac02`, `1c1b037d5a` |
| 38 | `d7c578721b`, `66132fae4b`, `f3a3ac245a` |
| 39 | `374559a64e`, `faf913615b`, `132b75ed3b`, `ac448fc8ef` |
| 40 | `d93b47ea61` |
| 43 | `de621939a9`, `a994eff622` |
| 44 | `c24a5b075b`, `dc16be4e0f`, `95f28b2c91`, `29f7364a7f`, `da81a705e9` |
| 45 | `af09d9bbbe`, `784f961be1`, `4fe5bd04ba`, `9169e382e1` |
| 46 | `204008c10d`, `11e20a7044`, `4fe5bd04ba`, `076ae93581`, `9169e382e1` |
| 47 | `9553392f87`, `9f678af600`, `9046e7f093`, `076ae93581` |
| 49 | `140d036a8c`, `adc986789a`, `85d740bc97` |
| 50 | `47c7388f28`, `1f2a0171ac`, `301d5acf7f` |
| 51 | `ed19002371` |
| 52 | `6425fbdb33`, `6ebf482187`, `c6f4f970f6`, `301d5acf7f`, `3043570f1b`, `46d0e887b5`, `b74ef3a0b3` |
| 53 | `929561216b`, `9655c2eb19`, `27d3de2a73` |
| 54 | `58cd9f745b`, `f1919a7eba`, `09f61c81a1`, `c36c50d1d8`, `5107a305cc`, `762f6d89db`, `e774ffe947`, `0d9fb0fce7`, `fdc3af6e7d`, `38efbdb930` |
| 55 | `609aea085f` |
| 58 | `c8932c5ab5`, `14eedc0e44`, `3b03023292` |
| 59 | `1eeccb0ab7`, `8fe180d0d8`, `5039dd4535`, `2e34ec68d5`, `fe8a5f6950`, `969123aeb3`, `6fef5acdd8` |
| 61 | `89076bc2be` |
| 62 | `bbdf3884ad`, `84272ca348`, `12894fea4a`, `d59326594d`, `543caa7a97` |
| 64 | `6ea402b110` |
| 65 | `56ece6ce6a`, `e6415e8fc5`, `6fa492bdfb`, `cf47e4cc15` |
| 66 | `88a32f05c2`, `554659310f`, `8a088860c2` |
| 67 | `6b25126185`, `d1ba87248e`, `3ab27f5b5d` |
| 68 | `f81c9f6af6`, `c3d4bbd026`, `4aaa32eaa7` |
| 70 | `e28332fbe0`, `bf67b063a5`, `bf82a5c2e2`, `f9de6b8f27` |
| 71 | `b30b1a9535`, `c20dc065b2` |
| 72 | `bd0ed01818`, `88246742ee`, `e03a49d1a1`, `3520fe150d` |
| 73 | `cc94e32305`, `731eaaf89c` |
| 74 | `5f72942579`, `451ba0ff9d`, `640637d1be`, `54dea5c81a`, `d388c4e00a` |
| 79 | `0d41632a26`, `cead463495` |
| 80 | `73d2f5973e`, `8850bf6f53` |
| 81 | `83962f02f0`, `0434e82668`, `b755622919`, `039edd21a8` |
| 82 | `e12bc088c7`, `b755622919` |
| 83 | `35835ef872` |
| 84 | `a30fa391a4` |
| 85 | `5d7fdaf32e` |
| 86 | `1e9c4d99a2` |
| 87 | `9456629fff`, `9ee8575d85`, `220084d62b` |
| 94 | `9f22164f1a`, `be6bc95248` |
| 95 | `7c648d3229` |
| 96 | `bd9cdb6b2f`, `3e64a0c5fa`, `ef2afac97d`, `4ee6910e63`, `5bf11d361a` |
| 97 | `d2e2c00e44` |
| 98 | `98a5677c50`, `88088dc4ec` |
| 99 | `cd4fb9061e`, `88d3baa828`, `8c18a39acd`, `7eecdc96d4` |
| 100 | `964d6b0938`, `6661b5937d`, `e0daaaab87`, `fca6d5862a` |
| 101 | `25d4888a4c`, `a967be3ef9`, `feb613f7c2`, `e322844382`, `49dd0966a3` |
| 102 | `52fb304b44` |
| 103 | `06845dde82` |
| 105 | `e82a5b6622` |
| 106 | `5b4d86fea1`, `93707cbc00` |
| 107 | `d71a2619c1`, `b933926894`, `07771790fc` |
| 108 | `4a4d03e0b4`, `57e12c81a4`, `dd39db728f`, `5e402d3674`, `c04adbdbc5`, `f4539ec2b1`, `4ee6995d68`, `c46fbe0c5e`, `3ae09c864f`, `3e121d568e` |
| 109 | `095a2acc05` |
| 110 | `c16ce00b8b` |
| 111 | `bc5a6e773b`, `1b2bc09e68`, `5fa4dc7f87`, `3e06a6fee4` |
| 112 | `048d69f829` |
| 113 | `b5bb90b5ce`, `f825e2a9b1` |
| V | `b8f3767b58`, `427b25cb36`, `c922ac9fb1`, `e0c94ed140`, `8ce95636eb`, `fd3db54d6c`, `fb90ae32c3`, `4a11ff76a7` |
| V2 | `c922ac9fb1`, `81f33cbb91`, `25372cd318` |
| V3 | `ebc140a9e0`, `14d89a10c5`, `e424df691f`, `27bb705b93`, `0231521946`, `8b5e10b98f`, `09cd4357f8` |
| V4 | `10b4abf453`, `c870636c00`, `f0893dc27a`, `5574495862`, `8ce95636eb`, `7170df8d35`, `09cd4357f8` |
| V5 | `b09ffd015e`, `f065c37b71` |
| V6 | `4328afc33c`, `0ef6c28fe9`, `ab62a24f06` |
| V7 | `8600d69b34`, `a06358a666`, `cfee166547` |
| H | `ed68fab4f3`, `c922ac9fb1`, `a04c3eb718`, `052f42f4fc`, `822c842ceb`, `16f6fc940a`, `ea6589c4bb`, `cf7afc1c31`, `cb308f6209` |
| H2 | `388377c812`, `56719a78f6`, `3043570f1b`, `46d0e887b5` |
| H3 | `e34a4d3ca0`, `eb75208618` |
| I | `2bb5f1caad`, `ebb62b8c53`, `fd3db54d6c`, `b2e9594b11`, `e102e6bc07`, `f3575e654e`, `faf913615b`, `0eb50e80fc`, `6e988120b4`, `b21f7289ea`, `14f9307998`, `076ae93581` |
| I2 | `332a0d54c8`, `5039dd4535`, `2e34ec68d5`, `fe8a5f6950` |
| I3 | `47403f1732`, `5a893a1c7d`, `4de1638622`, `e5a8998bfe`, `6e988120b4`, `b21f7289ea`, `14f9307998`, `8f683e555a`, `97e1b2a3c8`, `8d7f726528`, `5980e58163`, `52adf9bcf9` |
| J | `f46ec61378` |
| J2 | `27002d5289`, `793d9e415d`, `6f59d78a14` |
| J3 | `9c28ad6f99`, `ad0e90220d` |
| J4 | `60a40ef301`, `018f0607a7`, `09384bf0d9`, `69715c9555` |
| K | `950e0e1af8`, `a50d189e29` |
| L | `fb90ae32c3`, `4a11ff76a7`, `984a1ef626`, `17cce23189`, `46a9c2bff2`, `c190f23fdd`, `79fa06582b`, `3bdf03a195`, `09015bf1ca`, `0a167614df`, `a93e6bcb0e`, `74cfb4a653` |
| N | `8c6a7e132b`, `dca33e7883`, `5d301bc676` |
| P | `77466c1c39`, `9111b25594`, `88d2215481`, `f41edb8e57`, `1014a75d91`, `fa0f65468d`, `5525d39e34`, `0d82b49d7f` |
| P2 | `88d2215481`, `1014a75d91`, `fa0f65468d`, `8784ca30b2`, `b307abd3fa`, `568a04f26f`, `279552fa6e`, `ea3c4c410d`, `c20a3498d8`, `7bb8f4404a`, `4f5cb48266`, `ae02c7bc29` |
| R | `dd39db728f`, `5e402d3674`, `c04adbdbc5`, `f4539ec2b1`, `4ee6995d68`, `c46fbe0c5e`, `3ae09c864f`, `3e121d568e`, `c5fcf088de` |
| R2 | `a8c79b3120`, `dafcac7d2c`, `5672b5daad`, `4fdf1cb3df`, `b998521e3d` |
| R3 | `d9a3b38769`, `809685380d`, `e9532e877d`, `a6479ccc55`, `69dbc9f033`, `fbf06daee3`, `4be68dc39d`, `4df0ab49b1`, `fb8eb54434`, `27d59ba3f1`, `b810dd76fd`, `2a8a775550`, `6e9c93acf4`, `c770a3fb42`, `9547e7cb13` |
| W | `148ee5afe5`, `2a19dc7459`, `ec87c3c5ee`, `c56a329ed0`, `25c28c6a8c`, `8efe661aec`, `ae153b5a23`, `2d2cd6e457`, `5816990e7b`, `9ebf055099`, `1bf971f940`, `7cb7bbd541`, `1fc2570398`, `894e213dc6`, `e371124472`, `bacee66ba8`, `ea04a7e41d`, `27fadb2e20`, `ce6b74c73b`, `888d494de8` |
| W2 | `16fb9e0478`, `15ec2cff28`, `dc198d6234`, `8afea5d5de` |
| Q | `718f65088b`, `f2fe1510eb`, `f0c044ac29`, `7a7215e067`, `af2db64391`, `f4252a2b57`, `a1d8c5d161`, `658a2d0439`, `2a4c63dc0a`, `16ff9142ae`, `0dc695e512`, `d8f1d85770`, `70fe87b19e`, `0107c7d335`, `086d32fb14`, `52f42a5cb7`, `a25584b654`, `e7b068ae3d`, `c301a19f73`, `4ca27fd6b7`, `0f8ed6f254`, `5b883e6b1c`, `99921ec3ee`, `781cbc6875`, `1cb7e78556`, `7cab69e3ca`, `0b853350d5`, `b779049895`, `1b476c5577`, `9fa7c66177`, `4a2292356e`, `b4e94a4d23`, `9fdb92342b`, `2ac64d24a9`, `b73ee1db1b`, `12e12189e8`, `a46053c73d`, `db8cf3039e`, `64508f0a2e`, `ad0788dc8b`, `e0faf316b6`, `b7baf348d3`, `1a6654e28e`, `9ee206bc98`, `b491f8bbcd`, `d6bd7b667d`, `672de23999`, `f654603be6`, `5e3ed873dd`, `003d532d87`, `17b3f0792c`, `a86f5d13b0`, `500aff37cb` |
| Q2 | `97d7f1ed56`, `fa922993a9`, `be08c34c04`, `7e5f255b94`, `5e008502b8`, `0b7fe09c49`, `ae6043db74`, `cb297c29e3`, `f4f8cf6a9e`, `79472a2e4d`, `a6b2a35455`, `53ffed0da4`, `16ff9142ae`, `d8f1d85770`, `3d9aa22c5f`, `fd2b435129`, `27d8bc45d7`, `b9a4d0e125`, `9cc3193575`, `030f3fdf47`, `b00db06277`, `38aa8fd52c`, `fd70f53c87`, `219ed5fed4`, `d220b20360`, `fb458a19e6`, `59de43aa70`, `385657e774`, `114032171d`, `61c076f92c`, `a94b6c2eed`, `1bd2cd4b8f`, `7cab69e3ca`, `b7c3adb52d`, `b173d47859`, `90e180a08d`, `e7451c3fbb`, `dc71eb186f`, `f2bc24c1c2`, `2d6ea5c443`, `8ce6efa01d`, `a49c89d933`, `ed26c0aed7`, `fd3dfaccd6`, `9d224c9c90`, `207df75aab`, `62e1a80058`, `8844fde2f4`, `4ddb75f486`, `dad066b0bc`, `68d972d437`, `3c6dce9bae`, `1a15404be0`, `9aeac4ef13`, `83a02c38c4`, `c163b017d9`, `6cbb990873`, `82584dfccf`, `9667d7338b`, `6e603606d9` |
| Q3 | `798abcd880`, `ff7cc77fc4`, `08c9e2dde0`, `aef1e518d6`, `0985492aeb`, `0affbdf302`, `1732cd34d6`, `95486eda54`, `2a27ad8380`, `e81baf14b5`, `6d6bb50ebe`, `687b03ab88`, `4620637b1d`, `6b0594ac4b`, `ef5a0a1a5e`, `1e8b4b57e6`, `a1f2bb473c`, `50eefd6ba1`, `d104695ed9`, `06f4add3f4`, `61a039cc2d`, `52229cae14`, `9834f80f10`, `6ff57ac307`, `f79578a2ee`, `0130ca0a47`, `bc77c5f88a`, `f53536b219`, `cf308f824c`, `408a17e005`, `9e369fd119`, `8bb8660f1c`, `6463a82046`, `987f5c58cc`, `bf190a8ee8`, `9f33d49a92`, `0c282a508c`, `85ca1d65b9`, `548331ff5d`, `b78be15e9e`, `fb116db89a`, `0cea3ea345`, `7673b8f07d`, `d7af23dc8b`, `576bec2621`, `cc3c04fab5`, `9bcea9b653`, `05930c98af`, `9c3bcd3d37`, `59988e5c94`, `700614efc4`, `8632296d49`, `01a91ac307`, `fe7ee13277`, `491b4a754f`, `0dbd35cd30`, `7fe7a4014d`, `4fd79c1c10`, `dccf1f428a`, `674bea12ff`, `2e9f1adc49` |
| Q4 | `47403f1732`, `5a893a1c7d`, `326d1974e5`, `8b12c67e6d`, `7b21d96d49`, `3c8f955c98`, `feb1a3a8eb`, `586fc2aa59`, `c42bd8c775`, `d38b34ca7e`, `32a223f41b`, `91202a3c57`, `7f0a33194b`, `17b3f0792c` |
| Q5 | `3d3a6275d4`, `3241735748`, `dd9184c43f`, `971e24eefb`, `6c0830caa7`, `a6e1c88fd5`, `14bdc5e233`, `f27f6279c3`, `1b476c5577`, `b7c3adb52d`, `fc54d74338`, `15d80c9eaf`, `346b561212`, `e0b1913ecb`, `b4c097b5f2`, `f75119c044`, `8cb363b6b6`, `58ca3630cb`, `233aa2cde6`, `abb9fa3fde`, `eca3335d43`, `d78c60d7dc`, `b609dc7936`, `cbd0bca015`, `ccfbb6a9a0`, `f46602f863`, `ae8a26afd4`, `5738ad27d6`, `842441f52b`, `43d013d370`, `8c6155e852`, `8728ce1559`, `2ab41efd19`, `108e98b6d2`, `20218bc19a`, `0935ba39f3` |
| Q6 | `1d8032bdc5`, `00a55689cf`, `b6933bb2dc`, `b4a8a8a118`, `8f2eceb956`, `d14954e09e`, `f41df52bd0`, `df2124b2b9`, `61a039cc2d`, `068081422d`, `6a6f43e7d5`, `0cea3ea345`, `7673b8f07d`, `7e57038cd6`, `b31682b43b`, `407b14871b`, `c804b482f6`, `d26a2eb154`, `db8cf3039e`, `fc54d74338`, `64508f0a2e`, `ef4c6b7714`, `a70e94966b`, `4de1638622`, `fe7ee13277`, `5e3ed873dd`, `500aff37cb`, `ccf07e8a2f`, `8caa1a22cf`, `644164e117`, `5b93680788`, `9bdcaca35b`, `1805d5b8db`, `ce4edb3fb8`, `75f6b54a49` |
| Q7 | `cf61e9ca55`, `1bd2cd4b8f`, `d26a2eb154`, `64dffb1067`, `8e1708ce4e`, `7b66c4885d`, `387ddaf64a`, `0a1b60431e`, `1ac07ab245`, `4b4e433235`, `71d0ddb67b`, `e4592a32bc`, `058afa776c`, `bb6dbcb429` |
| Q8 | `14ab2cec9e`, `6998d3a3e6`, `463308e7a4`, `3dc95b8418` |
| V8 | `fcbd1ea8f8` |
| V9 | `876af18f58`, `dff3d36ee3`, `950e0e1af8` |
| I5 | `76ed56ce27` |
| I6 | `48de82a06c` |
| I7 | `50b2da8bde`, `6e988120b4`, `b21f7289ea`, `14f9307998`, `4fb2b54d91` |
| I8 | `af09d9bbbe`, `4fe5bd04ba`, `076ae93581`, `9169e382e1`, `47c7388f28`, `1f2a0171ac`, `74cfb4a653`, `d2e2c00e44` |
| I9 | `a36eed8d84`, `65cab7ea13`, `647d052d9e`, `c8932c5ab5`, `14eedc0e44`, `3b03023292`, `07771790fc`, `46d0e887b5` |
| R4 | `0c758ab34b`, `f72886937d`, `16831cfaa4`, `1356852006` |
| R5 | `3043570f1b`, `46d0e887b5` |
| X | `4ba2dacaea`, `4930a08cc8`, `24b882ceae`, `2ffc17428e`, `953472e767`, `a0a75e8c06`, `18a8eb4cbd`, `af0a42ee2f`, `c34a3557dc`, `cdce5e97e0`, `6396f05b03`, `95b3a99875`, `015352cff4`, `b2bf10a455`, `b97231eef0`, `dd52d8dedb`, `5415e2b2f3`, `88b0aed5ce`, `7ba701e445`, `111141f3a4`, `5c96c75787`, `5cc49e1c8c`, `2f6e15b096`, `8e6dc61b5d`, `0f942a1d92`, `a37f531864`, `76db971841`, `8dfa8fb285`, `c149d8e52f`, `c8080cc0fe`, `7793e240fb`, `8bbe7144b7`, `534115e590`, `e8a4c99533`, `08efe01a97`, `f309791f49`, `29d7ce2702`, `02487f3e99`, `7fee082545`, `e482e6f033`, `49e3cd63a4`, `c8db0c29d2`, `2b9bc2a5eb`, `26bf729460`, `3d8b16b60c`, `af73d90e03`, `0e42e31660`, `262b65aa6f`, `236dc1e3c8`, `f96d6dd83c`, `2c37139d50`, `1807962738`, `42131a3371`, `6da1574f6f`, `b9efe5ed4c`, `7b442a3f70`, `060f851229`, `7d4279b44a`, `9e48198108` |
