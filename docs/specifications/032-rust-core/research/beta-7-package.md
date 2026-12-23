# Beta.7 433: the installed package on mixed remote runners

2026-12-21. Brief: `tasks/beta-7.md`, row 433.
Worker, no product change. Target: staged release `f5d84456cf` on
`cand/0.2.0-beta.7`, not the brief checkout. The early reports went to the
coordinator as they were found. This file records them.

## Verdict

**Not acceptable as installed.** Three correctness failures reproduced on the
exact staged package. Each is assigned to its own repair row:

1. **A worktree stable served before the switch never lists again (448).**
   After the native switch, every edit in that worktree leaves its revision
   unlisted. Named waits return 3 at their deadline. The failure from the
   edit tier is stored, but the session gets no notification. 6 of 6 runs
   with a stable session before the switch failed. Every worktree stable
   never served passed: wt-b in those 6 clones, and both worktrees of every
   native-only run.
2. **The shell rollback refuses an unpruned removed worktree (449).** If a
   linked worktree is deleted while Git still registers it and a native
   daemon serves it, `install.sh --rollback --yes` exits 1. Its message is
   `cannot verify daemon root for PID <n>`, and it changes nothing. Native
   `squeal update --rollback` succeeds in the same state.
3. **The shell rollback does not release remote leases (450).** A normal
   rollback restores stable byte for byte. But the native daemon stops
   without releasing its guests, so stable acquires none and gives no
   verdict.

One more (451): **an idle session was not woken after an explicit
daemon stop and restart while its waiter was pending** (r12, below). The test was recorded
as pending at a silent Stop, and the delivery came only at the session's
next tool call.

Everything else required by the row passed on native-only installs. That
covers automatic listing, real remote runs, lint and complexity verdicts,
and one notification per transition. It also covers source waits returning
1 and then 0 on repair, and recovery after a killed or blackholed guest. A
permanent outage gave a bounded, explicit no-verdict. Delivery across a
daemon re-launch and across a harness crash was exactly once. An idle
session with a pending test was woken once (r11).

## Package

| Check | Result |
| --- | --- |
| Workflow 50858533931 | `Rust release bundles`, push on `cand/0.2.0-beta.7`, head `f5d84456cf…`, 4 of 4 jobs successful |
| Assets | 8 files match the verified checksums. The Linux x64 archive is `5c7d131c…4828c`, its descriptor `25837a12…221d` |
| Installer | `install.sh` at that commit, `c37154c3…6c086`, pins `SQUEAL_VERSION=0.2.0-beta.7` |
| Stable control | `git archive` of tag `squeal--v0.1.812`, `plugins/claude-code`, not a stamped mirror |
| Install | `install.sh --prerelease --version 0.2.0-beta.7 --release-source <local assets> --yes` over a stable Claude Code HOME, exit 0 in 0.6 to 0.8 s. `squeal --version` then printed `0.2.0-beta.7` |

The installer stopped a running stable daemon and its store process before
it switched. It replaced `hooks.json` and `hooks/run` in the plugin cache in
the same step.

## Setup

- One disposable `--no-env` Boat, 8 vCPU, BogoMIPS 7099.99, Node 26.13.0
  checked against `SHASUMS256.txt`. Every command ran with an isolated HOME,
  XDG directories and `TMPDIR`. No live pool, account or installation was
  touched.
- Guests: 425's three loopback OpenSSH guests (`sqg1..3`, keys only, pinned
  host keys). A `command` pool provider frees a guest only when it is
  released. `whenLost: not-run`, `planning: remote`, `lanes` and `runners`
  set to all. Every guest's remote cache was wiped at the start of each run.
- Fixture: 425's mixed clone, with Vitest 5.0.3, a `node:test` project and
  ESLint 9.39.1 (`lint.enabled`). It has two linked worktrees, `wt-a` and
  `wt-b`, and a fast Vitest config (no injected delay).
  - wt-a breaks the empty-title test, adds a passing `test/new.test.ts`, and
    adds a file with an unused variable.
  - wt-b breaks the `node:test` helper.
- Sessions: each simulated Claude Code session runs its hooks as children of
  its own long-lived process. The native hook names its harness by the first
  ancestor that is not a shell. A session keeps the hook commands it loaded
  at its start, which models cached command lines across the switch and
  rollback.
  - A busy session sends a tool batch (`PostToolBatch`) every 10 s.
  - An idle session ends its turn (`Stop`), which arms the waiter.
- Evidence: 250 ms process samples (guest and local), every hook's output,
  store holders by open file, the provider log, and read-only store
  queries.

## Results

Times are seconds from the start of each run, one run per cell.

### Switch and cached stable commands

The stable session's cached command lines ran after the switch (r1, c2, c3).
The plugin's `hooks/run` now calls the native hook, so they registered with
the native daemon. The native binary was the only process holding the store.
No TypeScript daemon started. A loaded stable hook that was already running
during the switch is out of scope here (row 446).

### Listing after a stable-served worktree (448)

| Run | Stable session before the switch | wt-a edit | wt-a after the edit |
| --- | --- | --- | --- |
| r1 | yes, its commands cached after the switch | mixed | not listed for 4+ min, including after a daemon re-launch; 0 notifications |
| c1 | no | mixed | listed; failure delivered once at the first tool batch, wait 1 in 18 ms |
| c3 | yes | mixed | red, as r1 |
| c2 | yes, guests wiped right after the install | mixed | red |
| c5 | yes, ended before the install | mixed | red |
| c4 | yes | source only | red |
| c6 | yes | new test only | red |

The red runs (r1 and c2 to c6) behaved the same in wt-a:
- `status --full` said `Vitest and node:test have not yet listed the test
  files of revision 1`, with every other test file queued behind the listing.
- `status --wait 60000` exited 3 after 60.0 s with `revision 1 is not
  listed yet`.
- `squeal failures` showed the current remote failure (`ran as sqg1`, the
  current revision).
- No hook carried the failure, through 45 to 90 s of tool batches.
- `run lint --wait 20000` still returned 1 with the finding.

wt-b in the same clones passed every time: one notification, wait 1, one
recovery, wait 0.

Read-only store comparison:
- Every red store had `meta refined.<wt-a> = '0'`, together with stable-era
  keys for that worktree only (daemon token, rekeyed moves, daemon exit,
  feed delivered).
- Green c1 had no `refined.*` key and no 0.1.812 keys. wt-b never had the
  marker.
- `test_file_keys.pending` was empty in every row of every store, red and
  green. The keys for the title and new test files were identical between
  red and green. This rules out a stuck queued mark (442's mechanism).

### Delivery, waits, lint and complexity (native-only)

| Requirement | r2 kill | r3 drop | c1, plain |
| --- | --- | --- | --- |
| Automatic listing | yes | yes, after recovery | yes |
| Failure delivered before any named wait or manual run | once, at 75.8 s (next tool batch after the replacement guest) | not before the wait (see below) | once, at the first tool batch |
| Source wait on the failure | 1 | 1 after 28.1 s, at the re-list | 1 |
| Source wait after repair | 0 | 0 | not run |
| Recovery notification | once | none (see below) | not run |
| `run lint --wait 20000` | 1 in wt-a, 0 in wt-b | same | same |
| `squeal code` | answers | answers | answers |
| Local test runs | none | none | none |

In r3 the blackholed guest was released only after the keepalive and the
60 s pool rest, so wt-a re-listed at about 126 s. The failure was stored
0.4 s before the scripted repair edit, and the next tool batch reported
`first results in this worktree`. That is a driver timing artifact, not a
lost notification.

### Re-launch and harness restart (442 at user level)

- **Daemon re-launch.** `squeal stop` in wt-a, then an edit, then the next
  tool batch relaunched the daemon. `PASS -> FAIL` was delivered once, about
  11 s later, in r2 and r3. Then the wait returned 1, and repair gave a
  single `FAIL -> PASS` and wait 0.
- **Harness crash.** The wt-b session was killed, the helper broke while no
  session was open, and a new session started. Its `SessionStart` reported
  the open failure once (r1, r2, r3), and repair delivered once.

No notification was missed or duplicated in these runs. They cover busy
sessions only; the idle waiter is next.

### Waiter and idle sessions (012 CC3)

The waiter acts only in an interactive session: it needs
`CLAUDE_CODE_SESSION_ATTENDED=1` and an entrypoint other than `sdk-cli`.
r1 to r5 ran without them, so every waiter exited 0 in 3 to 5 ms and those
sessions learned of changes only at their next hook. That covers
unattended sessions only. r6 to r12 set both.

| Run | Shape | Pending at the silent Stop | Result |
| --- | --- | --- | --- |
| r7 | attended, busy | n/a | every transition delivered once, at the next tool batch |
| r6, r8, r9 | attended, idle | nothing: Stop came while the daemon was still finding a pool and listing, so the turn record had no test file | not exercised |
| r11 | attended, idle, gated test | `test/title.test.ts` | **pass** |
| r12 | as r11, then `squeal stop` and a restart while the waiter was pending | `test/title.test.ts` | **missed wake** |

For r11 and r12 the fixture's `test/title.test.ts` blocks on a gate file.
The session broke `src/title.ts` and sent a tool batch. `status --full`
then showed `running in the vitest lane: test/title.test.ts`, and the
session ended its turn. Both Stop hooks printed nothing, so the Stop was
silent. A read-only read of the turn record straight after it held the test
file (not the source file), keyed to that session, at revision 1.

- **r11.** The gate was released 3 s after the Stop. The waiter exited 2
  0.3 s later, with `SQUEAL · 1 check changed (1 test) at revision 1` and
  the failing test on stderr. The driver then ended the turn again, as
  Claude Code does after a rewake. The new waiter stayed silent for 58 s.
  The next tool batch carried only the repair (`FAIL -> PASS`). The
  failure was delivered exactly once, and the turn record was cleared.
- **r12.** `squeal stop` in wt-a, 0.1 s after the silent Stop, made the
  pending waiter exit 0 with no output. `squeal status` started the daemon
  again with the title test queued, and the turn record still held it.
  After the gate was released, the remote failure was stored, but nothing
  woke the idle session. An asyncRewake hook that exits 0 is finished, and
  nothing arms another until the next Stop. The turn record still held the
  test 60 s later. The failure reached the session only when it resumed,
  at its next tool batch: once, with no duplicate. The named wait returned
  1, and the repair wait 0.

r12 is one run, and its trigger is an explicit stop and start. A daemon
crash or a hook re-launch under a pending waiter was not measured
separately. Its evidence and driver went to the coordinator for a separate
row.

### Connection loss and permanent outage

- **Kill (r2).** g1 was SIGKILLed 1.3 s after the edits. The pool rested
  60 s, then the fresh guest g3 listed at 69 s. Nothing ran locally.
- **Drop (r3).** g1 was blackholed and restored at 75 s. Sticky re-acquire,
  then a re-list at about 126 s, the same as in 425.
- **Outage (r4).** Every guest went down after the first listing.
  - Each named wait exited 3 at its 30 s or 60 s deadline with `remote
    dormant, waiting for a lease (guests unreachable)`.
  - `run lint --wait` exited 3 in 42 ms with `No verdict: run failed ...
    guests unreachable`.
  - Hooks answered quickly and said tests were not listed. A new session
    said the same.
  - No local runner, no hang and no pass. `squeal stop` took 92 ms.
  - Over two heartbeat periods, `status` kept saying `the daemon is still
    listing this worktree's test files` while the stack was dormant. That
    is wording, not a verdict.

### Rollback

| Case (clean fixture, local runners) | `squeal update --rollback --check` | `install.sh --rollback --yes` |
| --- | --- | --- |
| wt-b kept | 0 | 0, stable restored |
| wt-b deleted, still registered in Git | 0, lists wt-b as a plain root | **1**, `cannot verify daemon root for PID <n>`, nothing changed |
| deleted, then `git worktree prune` | 0, `(removed from Git)` | 0 |
| deleted, then `squeal stop` in wt-a | 0 | **1**, same |
| both roots stopped, then deleted | 0 (0 daemons) | 0 |
| deleted; native `squeal update --rollback --yes` instead | n/a | n/a: native exit 0, `Activated TypeScript` |

r1 hit this in the full scenario. The clone daemon's working directory was
`/` and its parent was PID 1, so it was not started from the removed
checkout. Its arguments name the clone's common Git directory, and it
served both linked roots. `squeal stop` in one worktree left it serving
the other, and r1's daemon was still serving the removed root 19 min
later.

**After a normal rollback (r2, wt-b kept):**
- `install.sh --rollback --yes` exited 0. `squeal --version` printed
  0.1.812, and `hooks.json` and `hooks/run` were byte-equal to the stable
  originals.
- A session's cached native command lines then exited 127 (`not found`) for
  the tool-batch, Stop, waiter and SessionEnd hooks. That is the
  documented "restart sessions" case. No process wrote the store.
- **Stable did not work.** The provider log shows no release for the two
  native guests at the rollback. A plain `squeal stop` earlier in the same
  run did release (`reason=daemon-exit`). The new stable daemon's acquire
  got no guest. `status --wait` exited 3 in 0.4 s with `remote dormant,
  waiting for a lease (guests unreachable)`, and 11 of 11 test files were
  unknown.
- This provider frees a guest only on release. A managed pool with a lease
  expiry may recover later; that was not measured.

## Other observations

- After a hook re-launched the daemon, and after cached stable commands ran,
  a local `runner-host <wt-a> --runner vitest` host process appeared
  (r1, r2, r3, c2, c3). No local test run was seen with it, and c5 stalled
  without it.
- The `command` provider's leases for a removed worktree stay `awake` in
  `pools list` until `squeal pools prune`, which the output names.

## Limits

- Loopback guests on one machine and a scripted `command` provider. No
  Proxmox or real network.
- One run per cell. Node 26.13.0 only. Claude Code hooks only, not Codex.
- The listing stall was not reduced below "a worktree stable served"; its
  repair and root cause belong to 448.
- The waiter results depend on the simulated idle turn: a `Stop` hook with
  no further tool calls, and a rewake modelled as another Stop 2 s later.
- The gated test holds one test file open. It does not model a slow suite
  with several pending files.

## Reproduce

The driver extends 425's harness. It is kept as task artifact `driver-433.tgz`
(final), with `README-433.md` inside. Evidence from the runs (`r1` to `r9`,
`r11`, `r12`, `c1` to `c6`, the rollback probes) is kept in task storage and
selected artifacts, not in the repository. Raw logs carry sandbox paths.

1. Create a fresh `boat new --no-env --type large` sandbox. Push the
   scripts and the four assets (the Linux x64 archive and descriptor, the
   staged `install.sh`, and the stable plugin tar).
2. Run `bash scripts/boat-setup.sh` to set up Node and the three guests.
3. Run `bash scripts/run433.sh <label> [args]`. Each run gets a fresh
   stable HOME and fixture, and the guests are wiped. Flags:
   - `--no-stable-session`
   - `--edits mixed|source|newtest|newsrc`
   - `--quick`
   - `--lose none|kill|drop|outage`
   - `--rollback` and `--keep-root`
   - `--idle`, `--attended`, `--own-edits`
   - `--gated` and `--restart-pending` for the idle-wake contract
   - `--wipe-after-install` and `--no-cached`
4. Run `bash scripts/rollback-probe.sh <label> <case> [native]` for the
   rollback table.
5. Summarize with `python3 -I scripts/summarize433.py <events.jsonl>`.
