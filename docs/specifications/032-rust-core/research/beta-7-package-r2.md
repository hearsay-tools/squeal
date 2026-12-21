# Beta.7 433 r2: candidate 2 package on mixed remote runners

2026-12-21. Brief: `tasks/beta-7.md`, row 433, "Candidate 2 checks".
Worker run; no product change. Target: staged release
`112085c2a870a22ad3c0cdd3cd7d6e85aae6c92b` (`cand/0.2.0-beta.7-r2`), not the
brief checkout. The first report, [beta-7-package.md](beta-7-package.md),
is left unchanged. Early results went to the coordinator as each run
finished. One run per cell unless noted.

## Verdict

**The upgrade and rollback package passes. The candidate is not
acceptable as installed: two idle-wake misses remain.**

Passed:
- Package verification and the 446 guard.
- Stable-served upgrade, mixed edits, the automatic failure and its repair.
- Lint, complexity, the independent new test and provenance on both
  worktrees.
- Shell rollback after removing a linked root without Git prune, with a
  fresh stable remote verdict once stable had settled.
- Guest drop, first-connect failure, and restoring a bound guest.

Blocker candidates for the coordinator:
1. **Idle wake A (native only).** A gated failure that becomes ready while
   the session is idle can be lost. The Stop waiter exited 0 with empty
   output 0.30 s after the gate released, while the turn record still
   matched the result. This missed in 2 of 3 native-only runs (r11n,
   r11n2) and passed in r11n3. This is a missing verdict, so operator
   decision 40230 does not cover it.
2. **Idle wake B (stable-served, overlap).** When the native SessionStart
   waiter is still alive at Stop, the Stop waiter declines to arm and
   exits. Then the SessionStart waiter exits 0, empty, at turn end. No
   waiter is left, and the failure waits for the next tool batch (63 s
   later in r11s). Seen in 2 of 2 runs (r11s, r12s). Stable-only delivers
   in the same shape (r11st).
3. **An edit made while the daemon is stopped is handled inconsistently.**
   This is the stopped-edit baseline, not a live-edit miss. No false pass
   was seen: the edit stays stale or unknown, and `--wait` exits 3. But in
   4 of 6 runs nothing ran it, and the next hook said only "lint config
   changed".
4. **A killed bound guest is not replaced (p2-kill).** This matches 026
   D20 (bind for life) and is pending 457. While the guest is down there
   is about 1 wake per second, and `--wait` exits 3 "unexpected end of
   file". Once the same guest's sshd returns, the native daemon recovers
   on its own in about 2 s.

## Package

| Check | Result |
| --- | --- |
| Workflow 50888608426 | `Rust release bundles`, push on `cand/0.2.0-beta.7-r2`, head `112085c2a870…`, 4 of 4 jobs successful |
| Artifact | The `squeal-linux-x64` zip was downloaded again; it matches GitHub's digest `38835eec…3a7059`, and its contents equal the staged copies |
| Assets | Linux x64 archive `f7fa2721…e463`, descriptor `e370eb0e…edf7` (`commit` `112085c2…`, binary `b6ab91b6…990d`). All 8 files match the checksum list |
| Installer | `staged-install.sh` `634db65e…dcb3` equals `git show 112085c2:install.sh`, `SQUEAL_VERSION=0.2.0-beta.7` |
| Stable control | `stable-0.1.812-claude-code.tar` `a2e84a22…6d26` equals `git archive squeal--v0.1.812 plugins/claude-code` |
| Driver in | `driver-433-final.tgz` `e9bc969c…eb72eb` |
| Driver out | `driver-433-r2.tgz` `d54058d55b5f75999d499f71b58d150b399e61435efd09f4ad9cd94d40494aee` (`scenario-433.py` `90f9154b…afcd`), kept for the R3 archive |

Every file was hashed again on the sandbox before use (MANIFEST check: 0
mismatches). Neither the installer nor the archive was modified.

## Setup

- One disposable `--no-env` large Boat (8 vCPU, BogoMIPS 7099.99). It was
  deleted after the evidence was saved, with no TTL extension.
- Node 26.13.0, checked against `SHASUMS256.txt`.
- Each run had its own HOME, XDG directories and `TMPDIR`. No live pool,
  account, daemon or installation was touched.
- Remote setup: 425's three loopback OpenSSH guests `sqg1..3` and the
  `command` pool provider.
  - The provider frees a guest only on release.
  - `planning: remote`, `whenLost: not-run`, runners `all`.
  - Each guest's remote cache was wiped at the start of every run.
- Fixture: the first report's mixed clone (Vitest, `node:test`, ESLint)
  with linked worktrees `wt-a` and `wt-b`. The mixed edit adds
  `lib/complex.mjs`, which holds `grade(n)` with cyclomatic complexity
  (CC) 25.
- Driver additions. These are scenario-only; no product bytes change.

  | Flag | What it does |
  | --- | --- |
  | `--stable-stop` | The attended stable session ends its turn before the switch. On a 446 refusal the driver records it, ends that session normally, waits for its waiter to exit, and retries with no stable session open. |
  | `--stable-unattended` | The stable session that stays open across the switch is unattended, so its cached command lines run after the switch. Native sessions stay attended. |
  | `--settle-stable` | After rollback, a stable `status --wait` and 5 s settle come before the failing edit. |
  | `--lose kill\|drop\|outage` | Breaks the guest bound to `wt-a`. |
  | `--lose-after-edits` | Applies the loss after the edits instead of before. |
  | `--restore-kill` | Restarts the same guest's sshd without a daemon stop. |
  | `--first-connect-dead` | Takes g1 down before any handshake and records which root received it. |
  | `--stable-only`, `--no-stable-session` | Controls: stable with no install; native with no stable session. |
  | `--gated-prior-pass` | A passing gated result comes before the failing one. |

  After rollback, the stable edits use new inputs (`-r2`) so they cannot
  reuse a native result key. The driver reads `failures`, `status --full`
  and the runs whose start and end both fall after the rollback. A waiter
  that is already running is recorded as a `waiter-overlap` event; the
  driver no longer skips it.

## Results

Times are seconds from the start of each run.

### 446: an attended stable session blocks the switch

Both refusal cases are kept on purpose.

- **p1** (`--attended --stable-stop --rollback`):
  - The switch exited 1 after 5.6 s: "Squeal 0.1 processes are still
    running and could write after the switch: PID …: Squeal 0.1 idle
    waiter … End those sessions or let them finish, then retry. Squeal
    does not stop them. Nothing changed."
  - The version stayed 0.1.812.
  - When the session ended normally (SessionEnd), the waiter exited at
    once.
  - The retry came from a *new* attended stable session and was refused
    again: stable 0.1.812 arms its waiter at SessionStart and
    UserPromptSubmit as well as at Stop.
  - Driver defect: the retry should have had no stable session open.
    Fixed for p1b.
- **p1b** (same flags, fixed retry):
  - The first switch was refused in the same way (exit 1, 5.6 s, the
    waiter PID named).
  - s0 ended normally, and no waiter was left (0.0 s).
  - The retry exited 0 in 0.75 s. It stopped the TS daemon and the store
    process. Stable released g1 with reason daemon-exit.
- p1d repeated the same pattern: refusal, normal end, retry exit 0.

Release-note consequence, which the coordinator has accepted: close
attended stable sessions before upgrading. The guard was never bypassed.

### Stable-served upgrade, mixed edit, failure, repair (p1b)

| Check | Result |
| --- | --- |
| 448 listing | The failure in `wt-a` was delivered once, at the first PostToolBatch (25.7 s), "ran as sqg1". `wt-b`'s 3 `node:test` failures were each delivered once, "ran as sqg2" |
| Waits | `status --wait` 1 on the failures, 0 after the repair (FAIL -> PASS once at rev 2) |
| Lint | `squeal lint`: `lib/lintbad.mjs 2:9 error no-unused-vars 'unused' is assigned a value but never used.` `squeal run lint --wait` exit 1 in `wt-a` ("lint findings in 1 of 6 files"), exit 0 in `wt-b` ("no lint findings in 5 files") |
| Complexity | p1b had no complex file: `Complexity: 0 functions over 20`. After the mixed edit added `lib/complex.mjs`: p2-kill's hook reported "1 complexity change" and `grade … is 25, over 20`. p1c and p1d `code <files>` judged `lintbad` and `title` CC 1 and listed `complex.mjs` as "not measured: no test Squeal runs loads this file" |
| Independent new test | `test/new.test.ts` PASS, current, own, rev 1, run `bdd31f38…-1`, the same run that reports "ran as sqg1". p1c and p1d: `status --wait test/new.test.ts` exit 0, "no known failures; 1 test file, each with a current result" |
| Provenance | `status --full`: `wt-a` "remote command (linux/x64, Node v26.13.0); results keyed to remote environment; proven (blob ids equal)" on `cmd:g1`; `wt-b` the same on `cmd:g2` |
| Relaunch | Harness crash and new session: the failure was delivered once, PASS -> FAIL once. Stopped-edit baseline: see below |
| Local tests | None. Only the idle local `runner-host` process existed; `max_local_runner` 0 in every run |

### Shell rollback after removing a linked root without Git prune

| Run | Flags | Rollback | Stable after rollback |
| --- | --- | --- | --- |
| p1b | `--attended --stable-stop --rollback` | exit 0, 280 ms, lists "wt-b (checkout missing)". Releases: g2 worktree-removed, g1 daemon-exit. Hooks byte-equal to stable. Cached native hook lines exit 127 | **Reused** native result: run `e4a3f3bb…`, rev 3, same inputs. Not a fresh verdict |
| p1c | `--attended --stable-unattended --rollback` | exit 0, same releases | The startup edit, 0.2 s after SessionStart, was folded into stable's lookup-only baseline: `--wait` exit 3, "last passed at other inputs, nothing queued it". Repair rev 6 was a **fresh** stable remote run `6f6c173d…` on sqg1, pass |
| p1d | `--attended --stable-stop --rollback` | exit 0, same releases | Same as p1c: the startup edit was not run. Repair rev 6 was a fresh run `0bdb8279…`, pass |
| p1e | `--attended --stable-unattended --rollback --settle-stable` | exit 0. Releases: g2 worktree-removed, g1 daemon-exit | Baseline wait 0. Failing edit `-r2`: PASS -> FAIL delivered once at 399.1 s. **Fresh** runs `2a8d1389…` and `60d352a7…` at rev 5, started and finished after the rollback, with Vitest running on sqg1 at 398.3 s. "ran as sqg1: expected '-r2' to be 'Untitled'"; "expected 'a-r2' to be 'a'". Wait 1. Repair: fresh run `39ecd5af…` rev 6, FAIL -> PASS once, wait 0 |

Reading: stable's post-rollback remote verdict is correct and fresh once
stable has settled (p1e). The p1c and p1d misses were edits made in the
first fraction of a second after stable started. Stable's lookup-only
start baseline folded them in. That is stable 0.1.812 behaviour, separate
from the native stopped-edit case below.

### Edit while the native daemon is stopped

The driver runs `squeal stop` in `wt-a`, then edits `src/title.ts` to fail.
The same native process keeps serving the clone's other worktree. A
PostToolBatch hook follows every 10 s, then `status --wait`.

| Run | Hook after the edit | Runner hosts | Wait at about 60 s |
| --- | --- | --- | --- |
| p1b | "1 check changed … Revision 3 (changed src/title.ts) FAIL" | sqg1 at +2.0 s | exit 1, FAIL, ran as sqg1 |
| p1d | same as p1b | sqg1 at +2.0 s | exit 1, FAIL |
| p1c | "lint config changed at revision 3 … Revision 3 (changed src/title.ts)" | sqg1 at +1.9 s | exit 3, "Stale (1): 1 pass … `squeal retry` runs it once" |
| p1e | same as p1c | sqg1 at +2.2 s | exit 3, Stale |
| p3-drop | same as p1c | sqg1 at +2.1 s | exit 3, Stale |
| p2-kill | "1 complexity change; lint config changed … Revision 3" | sqg3 (after the release) | exit 3, "never run at this key: the baseline is lookup-only, so nothing queued it" |

Evidence comes from the revision ledger and the watcher. The restarted
daemon recorded revision 3 and attributed it to `src/title.ts` in every
run; the edit was seen. Runner hosts started on the bound guest about 2 s
after the edit. In 4 of 6 runs the test was then not queued. No hook told
the agent about the stale test; `status` and `--wait` were honest.

Native writes no daemon text log, so these runs cannot show why it did or
did not queue the test. The stopped-edit baseline is kept apart from every
live-edit result in this report.

### Idle wake (r11, r12)

The waiter states below are **inferred from process start and exit times
and hook output**. No trace of the waiter's own RPC or lock state proves
them.

| Run | Flags | Result |
| --- | --- | --- |
| r11 | `--gated --attended --stable-unattended --idle --own-edits --observe 10` | MISS. Reported first as a driver skip; it is mechanism B (overlap) |
| r12 | as r11 plus `--restart-pending` | The Stop waiter exited 0 at the explicit stop. Delivered once at the next batch. Delayed wake on daemon replacement, deferred by 40230 |
| r11n | `--no-stable-session --gated --attended --idle --own-edits --observe 10` | **MISS (A).** The Stop waiter exited 0 at release+0.31 s with empty output. Turn key `b0da25fd…` equalled the result key; transition first-seen-fail; no other waiter in `wt-a`. Delivered at the next batch (71.4 s) |
| r11n2 | as r11n | **MISS (A)**, exit 0 at release+0.30 s |
| r11n3 | as r11n | PASS: exit 2 at release+0.30 s with the failure, turn cleared, no duplicate |
| r11np | as r11n plus `--gated-prior-pass` | PASS (PASS -> FAIL): exit 2 at release+0.32 s |
| r12n | r11n plus `--restart-pending` | Same as r12 (40230) |
| r11st | `--stable-only --gated --attended --stable-unattended --idle --own-edits --observe 10` | Stable delivers. Its Stop waiter exited in 39 ms (overlap), but the older SessionStart waiter exited 2 at release+0.39 s with the failure |
| r11s | `--gated --attended --stable-unattended --idle --own-edits --observe 10` | **MISS (B).** See the timeline below |
| r12s | r11s plus `--restart-pending` | The same overlap, then the stop |

In r11n, the s1-b SessionStart waiter belonged to another worktree and ran
throughout. It is not the `wt-a` lock holder; that is inferred because the
waiter is keyed by worktree. The full sanitized r11n timeline went to the
coordinator (`r11n-timeline.jsonl` `e3d4df38…03ab`, store extract
`c34e6480…26a2`).

r11s timeline, `wt-a` (all scenario runs go through `run433.sh`, which
sets `GATE=1` for the fixture):

| s | Event |
| --- | --- |
| 12.853 | s1-a SessionStart. The session-start hook runs 12.854 to 12.935: "registered at revision 0". The SessionStart waiter starts at 12.854 |
| 13.102 | Native listing done |
| 13.116 to 13.139 | Baseline wait exit 3 |
| 13.14 | Gate closed; edit `src/title.ts` to `return t;` |
| 14.14 to 14.183 | PostToolBatch, empty output (result held by the gate) |
| 14.191 | Stop. The Stop waiter runs 14.191 to 14.196 and exits 0 (`waiter-overlap` with the live SessionStart waiter). stop-slow 14.191 to 14.209; stop 14.191 to 14.264 |
| 14.260 | The SessionStart waiter exits 0, empty |
| 14.265 | Turn probe: the turn record still holds the title failure as pending |
| 17.28 | Gate released. No waiter is alive |
| 77.3 | Delivered at the next batch |

**Active waiter, not a wait for registration (inferred from timing).**
- Registration had finished by 12.935, and listing by 13.102.
- The SessionStart waiter stayed alive until 14.260, 1.3 s after
  registration. It ended at turn end, not when registration finished.
- At Stop it was therefore an armed, active waiter, and that is why the
  new arm was refused.
- In native-only runs the SessionStart waiter exits within 18 to 37 ms.
- Its exit at Stop removed the only armed waiter. On stable (r11st) the
  same overlap ends with the older waiter delivering.

To exercise this on R3, use the r11s flags above. Expect either a waiter
exit 2 with the failure, or one live waiter in `wt-a` after Stop.

### Connection loss, outage, first connect, restore

Unless noted, each loss run is stable-served: an unattended stable session
stays open across the switch, and native is attended.

| Run | Flags | Result |
| --- | --- | --- |
| p2-kill | `--attended --stable-unattended --lose kill` (before the edits) | g1, bound to `wt-a`, was killed. 317 wakes, about 1/s, 20:37:20.689 to 20:42:45.625 (wake hook returns success, no output). No release or acquire; g3 stayed free. Status: "cmd:g1: unreachable (… Connection refused)", "unreachable since 20:38:50.447 … whenLost not-run". `--wait` and `lint --wait` exited 3, "unexpected end of file". Nothing was delivered for `wt-a`. 327 s with no stop. Recovery came only after `squeal stop`: release g1, acquire g3, then complexity "grade … is 25, over 20" |
| p3-drop | `--attended --stable-unattended --lose drop --nowait-for 200` | PASS. Recovered at 85.5 s. The failure, complexity and lint were each delivered once at 92.0 s. Waits 1/0, new test 0, lint 1. Status notes one "routed invalidate timed out after 30000 ms" |
| p4-outage | `--attended --stable-unattended --lose outage` | Bounded. All waits and `lint --wait` exited 3; no false pass, no local run. `wt-a` bound to g1: 318 wakes at 58 to 59 per minute until the stop. `wt-b`: g2 died at its first connect and was released at once. Re-acquire ran every 60 to 65 s (2 acquire calls per attempt; the interval did not grow). `pools` showed "awake" during the outage |
| fc-stable | `--stable-only --attended --stable-unattended --first-connect-dead --nowait-for 300 --quick` | g1 went to `wt-a`, as intended, and was released 37 ms later. After a 60 s rest, g2 was acquired; listed at 63 s. PASS |
| fc-native | `--no-stable-session --attended --first-connect-dead --nowait-for 300 --quick` | g1 went to `wt-a`, as intended. 1 wake, then release 23 ms later (daemon-exit). `wt-b` got g2. After a 60 s rest, `wt-a` freshly acquired g3 (listed at 68.5 s). The failure was delivered once at 69.5 s, "ran as sqg3". No sqg1 process ever existed, so the first connect never succeeded. PASS |
| k-stable | `--stable-only --attended --stable-unattended --lose kill --restore-kill --recover-after 120 --nowait-for 330 --quick` | 0 wakes while down (1 at the stop). No spill. After the restore at 132.4 s there was no automatic recovery: "no stored failures" until a named wait at 354 s started a runner host on sqg1 and returned 1 |
| k-native | `--attended --stable-unattended --lose kill --restore-kill --recover-after 120 --nowait-for 330 --quick` | Killed at 9.7 s. Wakes at 59 to 60 per minute while down. No spill. Restored at 129.7 s with no daemon stop. The runner host started on sqg1 at 131.5 s, and the failure was delivered once at the next batch (141.35 s). Waits 1; lint and provenance as in p1b. PASS |

Reading against 026 D20.3 to D20.6:
- First-connect failures are replaced after a rest with a fresh acquire.
- A guest bound after a successful connect is never spilled.
- When the same guest returns, native recovers on its own; stable 0.1.812
  does not.
- The open points for 457 are the unbounded about 1 wake per second while
  a bound guest is down, where stable makes none, and `--wait` exiting 3
  with "unexpected end of file" instead of a clear unreachable verdict.

## Limits

- One run per cell. Idle wake A is 2 of 3; B is 2 of 2; the stopped edit
  is 4 of 6 not run. None of these is a rate.
- Waiter, lock and turn-record states are inferred from process times,
  hook output and store reads, not traced inside the binary. Native
  writes no daemon text log.
- One sandbox (8 vCPU), loopback guests: no network latency. Node 26.13.0
  only; the 22.19 floor was not run.
- The p1 and early chain A driver defects are fixed. The reported
  results come from the fixed driver, except r11 and r12. Those two are
  read again, as mechanism B, in light of r11s.
- The 451 local daemon-kill control belongs to the reviewer and was not
  run here.

## Reproduce

1. `driver-433-r2.tgz` (sha256 above): `scripts/boat-setup.sh` brings up
   Node, the three guests and the provider.
2. Run each cell with `bash scripts/run433.sh <label> <flags>`, using the
   flags in the tables.
3. `scripts/chain433.sh` runs a list of `label:flags` pairs one after
   another and bundles each run's evidence.
4. Assets: the verified staged installer and archive listed under
   Package, plus `stable-0.1.812-claude-code.tar`.

Raw evidence for all 22 runs (events, command outputs, store reads,
provider logs) is kept outside the repository as
`433r2-evidence-all.tgz`, sha256
`8d1d6b2f6e821ce4fa581a7a1d0d10433e5fc8b2f8439c808cc2f6d8529ab29b`.
