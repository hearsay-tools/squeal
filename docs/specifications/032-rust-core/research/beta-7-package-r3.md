# Beta.7 installed package, candidate 3 (032-433)

2026-12-21. **FAIL.** Without a restart, a silent Stop lost the idle wake
in one of two untraced `r11n` runs and in the stable-served overlap trace.
The right session received the failure once at its next batch, not while
idle. Separately, neither stopped edit ran after restart, even though the
ledger identified the change. Decision 40230 covers neither. Guest recovery
and fresh rollback verdicts worked. Permanent outage ended with a cleanup
error. The [earlier report](beta-7-package.md) and R2 observations describe
other builds.

## What ran

- Staging set `50903736497`, commit `529546820ab91b362ce43aed4ea965ea0bfafab0`,
  Linux x64 musl `0.2.0-beta.7`. Used the coordinator's local workflow
  handoff, not this report's checkout, another stamp or a rebuilt binary.
  No independent network or CI query. Both the descriptor and `bundle.json`
  name that full commit. `sha256sum -c` passed against the supplied sums.
  Compared the manifest (commit checked separately), all 46 paths, modes,
  lengths and hashes, including the 38,499,800 byte binary. `cmp` with
  `git show <commit>:install.sh` and `sh -n` succeeded.
- Stable tar equal by SHA-256 to `git archive squeal--v0.1.812 plugins/claude-code`
  (`ace84ed8f3`). Unmodified releases and installer. Checked all four
  transferred files and all 24 original driver files on the sandbox.

```text
3538395c7e6c1ea567fc0a86ab52a0858f9257e2133072e6934fa4dcf7b043f9  squeal-linux-x64.tar.gz
59461e8068278e42ac2d08bbcda686170e75de74ef081ab2699c9f3ab6392315  squeal-linux-x64.sha256.json
7b18f04e0bce112919cf42c022ea25ad69beba0911a77ead1fa37e860d115e84  bin/squeal
634db65e3cf934e4519d6046d8ed0237603683975855341dcee6a36c7d7dfcb3  staged-install.sh
a2e84a22727f425d65dfdd474a54d816007b5dd936c7400fe5ec40f27d7b6d26  stable-0.1.812-claude-code.tar
d54058d55b5f75999d499f71b58d150b399e61435efd09f4ad9cd94d40494aee  driver-433-r2.tgz
```

One disposable `--no-env` large Boat. `boat-setup.sh` verified Node 26.13.0
against SHASUMS256 and checked all three loopback OpenSSH guests. Each run
used a fresh HOME, XDG, temp tree and synthetic clone with linked A and B,
wiped guest caches, Vitest 5.0.3, node:test and ESLint 9.39.1. The command
pool used remote planning for all runners and `whenLost: not-run`. In fresh mode a guest
stays taken until released. Wake succeeds with no change of destination.
The lease log records machine, worktree and provider parent PID. Evidence
also includes 250 ms process samples, read-only store queries and the
installed commands' output. No live harness, managed provider or host
installation. These are fixture observations, not the full suite.

## Idle, no replacement

Original `run433.sh` selectors, in order, on separate clones:

```sh
export GIT_NO_REPLACE_OBJECTS=1
G='--no-stable-session --gated --attended --idle --own-edits --observe 10'
bash scripts/chain433.sh "r11n:$G" "r11np:$G --gated-prior-pass" "r11n2:$G"
```

Both simulated Claude sessions were attended (`1`, `cli`). The installed
`hooks.json` has separate SessionStart entries for session-start and
asyncRewake waiter. Stop has stop, stop-slow and asyncRewake waiter, in
that order. The driver sends all entries in order before waiting for stop.
Each host runs them on independent threads. Submission order is not
execution order. No claim about scheduling by a real Claude client.

A's lookup-only baseline returned 3 with all ten tests unknown. `r11np`
alone established an earlier pass by editing and waiting (0). The gate held
`test/title.test.ts` running in Vitest after a source edit and tool batch.
`stop` and `stop-slow` exited 0 empty. The turn for A's main consumer
was idle with that exact file and key. The gate opened three seconds later.

| Run | One sampled daemon / store holder | A registration waiter exit 0 | Turn revision / key prefix | Stop waiter | Turn after 60 s |
| --- | ---: | ---: | --- | --- | --- |
| r11n | 7569 | 17 ms | 1 / b0da25fd | 2, first FAIL +292 ms from release | empty |
| r11np | 9664 | 19 ms | 2 / f3ddffe8 | 2, PASS -> FAIL +281 ms | empty |
| r11n2 | 11800 | 24 ms | 1 / b0da25fd | 0, silent in 8 ms | unchanged |

`r11n2` seconds from scenario start: dispatch Stop 7.808, waiter done
7.816, stop-slow done 7.817, stop done 7.854, pending turn 7.855, release
10.867. Still pending at 70.867. Source wait 1 at 70.895. A's next batch
at 70.925 carried the first observed failure from g1. The repair batch at
71.957 carried FAIL -> PASS, wait 0 at 71.974. No deliberate stop or
restart until teardown. No other A waiter known to be running at Stop.
This was **before** gate release, unlike R2's silent exit shortly **after**
release. No wire or lock capture in these untraced runs. In all three,
only A received the title failure and recovery, each once, waits 1 then 0.

### Disposition controls

On fresh no-prior runs, observed A's fixture host children at Stop. Reduced
socket traffic in memory to operation, outcome and per-run incarnation
aliases. No raw frames retained. Normal dispatch and delaying only the
stop launch 60 ms both woke. Each Stop waiter took its lock, got Admit
Pending, polled 13 and 14 times respectively, then got Answer Wake and
Verdict, exit 2. One server incarnation per run. Starting the waiter before
stop was not enough to cause the miss. Delaying the waiter launch 3 or 7 ms
instead also gave a wake (seven seconds of post-release observation for
these last two controls). These timings do not establish the reason for
the untraced exit.

## Upgrade and rollback

`--attended --stable-stop --rollback --settle-stable`, 30 s before manual
checks. The stable session used A first. After its Stop, the stable idle
waiter held the store. `sh staged-install.sh --prerelease --version
0.2.0-beta.7 --release-source <assets> --yes` refused in 5.516 s (exit 1,
0.1 processes still running). Hooks unchanged, version 0.1.812. Normal
SessionEnd left no waiter. The same install succeeded in 629 ms. No guard
bypass. In the bound-loss control, keeping the old session unattended
instead let its cached prompt and batch commands run over native (exit 0,
only native observed holding the store).

A broke the empty-title reader, added an independent passing test, an
unused variable and a CC 25 function. B broke a helper read by three
node:test files. After edits at 18.53 s, A's failure arrived at 29.590 s
(g1) and B's three at 29.628 s (g2). The store links A's failed title
and passing new test to completed run `f312d88a` at revision 1. Before
manual requests, status already counted 11 tests, one failure, one lint
file and one function over 20. `lint` identified `no-unused-vars` at 2:9,
`code` identified `grade` at CC 25. `run lint --wait 20000` returned 1/0
(A/B). The title and helper waits each returned 1, new test alone 0.
After repair each session got one recovery before its source wait 0.

B's checkout was deleted while its Git worktree record remained. No prune,
manual stop or store edits. `sh staged-install.sh --rollback --yes` returned
0 in 208 ms. B released g2 (`worktree-removed`), A released g1 (`daemon-exit`).
Version 0.1.812 and both original hook hashes returned. Cached native batch,
Stop, waiter and end commands returned 127, consistent with the installer's
restart instruction. No store holder at the cached-hook snapshot.

A new stable session acquired g1. **Not counting the baseline 0**: after
settling, returning `t + "-r2"` gave two current failures including the new
suffix on g1. A distinct repair with a new comment gave two passes. Three
completed runs started after rollback, two at revision 3 and one at 4.
Stored results for keys `fa565df3` and `e2d37343` point to runs `618b614f`
and `da66933a` respectively. Each transition arrived once, source waits
1 then 0. Neither verdict was the native result at the old inputs.

## Overlapping waiters without restart (`r11s`)

`--gated --attended --stable-unattended --idle --own-edits --observe 10`.
Stable served A first. Cached stable hooks ran over native before the old
session ended. Native baseline 3, no prior result. Traced only the children
of A's stand-in host, starting before SessionStart. Numbers below are
seconds relative to scenario start. Lock, engine, generation and service
incarnation are local aliases from the sanitized trace.

| Time | Observation |
| ---: | --- |
| 12.89019 | SessionStart waiter 43548 took lock 1. |
| 13.01850 | Wait Admit with engine 1 **present**, generation 1, turn 0. Pending, then four Pending polls. |
| 13.173 | Closed the gate and broke the title source. |
| 14.22280 | PostToolBatch Admit, same engine, generation and turn. Answer silent at 14.25799. |
| 14.269 | Running title confirmed. Dispatched Stop with the first waiter alive. |
| 14.30697 | Stop waiter 43816 found lock 1 busy. Exit 0 at 14.30768. |
| 14.30781 | Original waiter polled. Refusal 4 (Conflict) at 14.30929. Cancel also Conflict. Exit 0 at 14.31606. |
| 14.31826 | Stop sent preflight, then Admit at 14.32994 with engine 1, generation 1, **turn 1**. Only stop-slow got refusal 0 (Busy). |
| 14.38571 | Stop answered silent. At 14.390 the idle turn owed title, revision 1, key `b0da25fd`. |

Both waiters were gone before Stop preflight, not lost on release. This is
consistent with a turn change across the batch. It is not a Busy reply to
the old waiter. The trace does not show which internal read caused Conflict.
One socket incarnation and service PID 43211. A and B worktree registrations,
serving stamps and consumer registrations were unchanged at baseline, after
Stop, before release (17.404) and 60 s later. The same turn still held the
key. Source wait 1 at 77.455, A's batch FAIL once at 77.555, recovery once
at 78.667, wait 0. No other session got the result.

## Explicit A engine replacement (`r12`)

`$G --restart-pending`. Unlike the no-stop trials, `squeal stop` then
`squeal start` targeted **A within a continuing clone service**. Both
returned 0. B remained served. A released and reacquired g1 and started
new remote hosts. This is not a clone process crash.

- Untraced, PID 34654: Stop recorded idle title `b0da25fd` at 7.641.
  CLI stop returned at 7.787, waiter exited 0 empty at 7.857, start
  returned at 7.898. Same consumer and key after start, release at 10.908,
  still owed at 70.909. Wait 1, A alone received FAIL at 70.962 and
  repair at 71.990, wait 0. Only the idle delivery was delayed.
- Read-only registration repeat, PID 55238: across restart A's
  `worktrees.registered_at` advanced 5,229 ms, its ledger serving stamp
  5,228 ms. A's consumer registration and both B stamps stayed fixed.
  Same idle key at 9.059, 9.457 and 72.487. Wait 1, sole FAIL at 72.620,
  repair at 73.672, wait 0. Here the waiter exited in 13 ms at 8.995,
  **before** Stop finished at 9.057. Not evidence of losing a live waiter
  to the restart.
- Separate traced control: engine 1 before and engine 2 after, same
  service incarnation and consumer generation. A registration advanced
  7,335 ms. Fast Stop got Busy, turn stayed `in-turn` with no pending
  key. Excluded from idle-wake counts.

## Edits while A was stopped

`--attended --stable-unattended --nowait-for 20 --observe 0` with read-only
ledger probes. After normal mixed failure and repair (source waits 1/0),
stop A, edit `src/title.ts`, wait one second, send PostToolBatch. B kept
the clone service alive. This tests automatic validation, not idle delivery.

In both trials, immediately after stop the saved `file_hashes` entry and
`git hash-object` agreed at `8fb5c761`. Revision 2 was an own current pass
at `5a6a7539`. Before the hook, disk alone had changed. At the first batch
A's registration had changed. Revision **3**, trigger `start`, explicitly
recorded the source and both hashes. The title key was null, the exact
ledger marker absent and the prior pass stale. A reacquired g1. Seconds
below are relative to each run. Hashes and keys are prefixes.

| Edit / service | Exact before → later | New disk and revision hash | Vitest / node:test hosts | Revision 3 title key | Source wait |
| --- | --- | --- | --- | --- | --- |
| Return `t` / 48067 | `85427ed5` → `9429f25a` | `af98fc50` | 71.966 / 72.733 | `80f55de4` (same as revision 1) | 3 in 15 ms |
| Append `-fresh` / 52312 | `6e55e740` → `8e1031b1` | `87bf423c` | 69.640 / 70.409 | `254fcef6` (never seen) | 3 in 13 ms |

After 60 s of tool batches, 11 inventory keys, title pending null, own
stale pass, nothing queued, no title notification. Only completed title
runs and results were revision 1 FAIL and 2 PASS, before and after the
wait. No false pass or adoption of the old failure. The distinct key also
missed. In that run the prior static closure included `src/title.ts`, the
snapshot and the test, `complete=0`, updated by A. Final `test_files`
update was by A 1,538 ms after revision 3 creation. The snapshots bracket
relisting but cannot place the first revision 3 key or exact marker relative
to binding. In the first trial status explicitly called the baseline
lookup-only. The batch at 81.239 reported lint, not a title verdict.

Separate B harness loss in the first trial: after a new helper regression,
wait 1 without a session. The replacement session got three failures once
at SessionStart, then three recoveries once at the repair batch. Both
source waits returned 0 after repair.

## OpenSSH loss matrix

`--attended --nowait-for 330` plus selectors below. Stable served A with
`--stable-unattended` except first and post (`--no-stable-session`). The
external driver's compact mode skipped subsequent relaunch and rollback.
It sent the initial PostToolBatch after 1 s, then read batches roughly
every 10 s, with plain status snapshots. No named wait, manual run or
service restart before the 330 s window closed. Times are seconds from
scenario start. Counted provider operations, not status lines.

| Cell | Wakes before manual checks | First batch with failures A / B | First named wait ended | Completed A run prefix |
| --- | --- | --- | ---: | --- |
| Bound kill | 3 on g1 | 150.409 g1 / 19.920 g2 | 355.606 | `88ade0b9` |
| First connect dead | 1 on g1 | 69.399 g3 / 69.423 g2 | 406.086 | `1fa7eea8` |
| Drop | 1 per root on g1 | 110.359 g1 / 120.548 g1 | 356.430 | `66a77127` |
| Post-edit kill | 1 on g1 | 75.587 g3 / 15.296 g2 | 342.136 | `f9f3f14e` |
| Permanent outage | 3 on g1, 1 on g2 | neither | 408.640 | none |

- **Bound:** `--lose kill --restore-kill --recover-after 75`. For this and
  drop, `--bound-before` required both roots to list ten unknown tests
  with remote environments via `status --full`. Targeted A by worktree
  mapping rather than the first visible process. Killed g1 at 18.585,
  edited at 18.886. SSH 255, connection refused. First wake about 30 s
  later, then gaps 60.959 and 31.524 s. Restored g1 at 93.597. Vitest
  back at 111.332, then node:test at 142.831 after the old channel failed.
  No release, reacquisition or spare use before teardown. Same PID 17431.
- **First:** `--first-connect-dead`. A took g1 with SSH already down.
  No g1 runner. Wake at +23 ms, release at +28 ms (`daemon-exit`, same
  service 22894). B got g2. A acquired g3 after 60.014 s of rest and
  listed before editing at 68.369. This is replacement, not restoration.
- **Drop:** `--lose drop --recover-after 75`. Blackholed traffic from
  18.579 to 93.617. The sticky fixture returned A's previous g1 without
  reserving its taken marker, so B also got g1. Wakes 4.999 s apart,
  no switch. Both recovered on g1. Not an independent healthy sibling
  control. Some guest host processes persisted into the next setup. They
  were not counted as new hosts. Guests were reset before stopped edits.
- **Post:** `--lose kill --lose-after-edits --restore-kill --recover-after 75`.
  Edited at 4.220. Sampled g1 Vitest startup at 5.329, killed at 5.537.
  Released 7 ms after wake. Status dormant, tests not listed. Acquired g3
  after 62.197 s under PID 57353. Verdict before g1 returned at 80.550.
  Startup proves a remote process existed, not a completed first protocol
  connection. Cannot establish the binding boundary from this trial.

All four recovered cells: one A failure, three B failures, each delivered
once to its own session. A's revision 1 run stored `empty title` FAIL
(`80f55de4`) and `new` PASS (`7826ed73`). Status reported remote keys and
matching blobs. Source waits 1, new test alone 0, `no-unused-vars` at 2:9,
`grade` CC 25, lint waits A/B 1/0. Each recovery delivered once before
source waits 0. No local test result observed. Local runner-host processes
were sampled during setup in some trials. Their presence alone does not
establish test execution.

### Permanent outage and teardown

`--lose outage`. All guests down by 10.848, edit at 12.848. A retained g1.
Three wakes before manual checks, first 30.491 s after the reported outage
start, gaps 60.990 and 120.040 s. One more during manual checks. Same
unreachable-since timestamp across both full snapshots. A: SSH refused,
revision 1 not listed, ten unknown, new tests excluded. B: g2 released
77 ms after acquire, dormant. Five pairs of unsuccessful acquire calls at
about 65 s intervals before manual checks. No replacement for bound A.

Both `status --wait 60000` requests returned 3 in 60.008 s. New test alone
3 in 60.004 s. Lint waits 3: A deadline in 20.001 s, B unreachable in
42 ms. No stored verdict or false pass. **Cleanup failed:** after session
end, A's `squeal stop` at 490.777 returned 1 in 57 ms, `daemon cleanup
failed`. Last provider call was g1 release (`daemon-exit`, parent 61983).
The fixture release removes the taken marker. Neither marker remained,
so the intended provider effect occurred. Exit status not independently
logged. `pools list` at 490.834 reported g1 detached and g2 awake, one
leased. At 493.345 service 61983 still held the store. After harness cleanup
the registry still had both statuses, provider log unchanged. No later CLI
check. The reason for the stop error remains unknown.

One run per loss cell. This is installed Linux x64 evidence on Node 26,
not Node 22, real provider coverage or CI. The sole disposable Boat and
its fixture data were deleted. `boat deletion status` reported completed.
