# Beta.7: cold SessionStart without registration (032-482)

**Require positive readiness for A before treating a 433 edit as a delivery test.**
On `af03e530a81309ec097472d2398f80ad228f7e0d` the same exit 0 with empty
output covered both a successful late handoff and a start with no observed
launch. The latter is a real missing registration in this fixture, not a
reproduction of work lost *after* a timely intent. Do not count it as a pass.

## Questions (2026-12-22, installed Linux x64, same commit throughout)

| Question | Finding | Evidence |
|---|---|---|
| Does tracing change the path? | Both untraced controls returned output. Of five traced starts with the original filter and matched dependencies, two registered directly, two handed off and one missed before any observed scope probe. | verified by experiment |
| Did a timely handoff lose A? | No observed loss. All four accepted intents, including two extra-filter controls, led to an active A, a positive listing and an exact-key first failure on the same daemon. | verified by experiment |
| Can `listed()` admit an invalid gate? | Yes, even with no A registration, or while the clone still says Starting. | verified by experiment |
| Why the three original long silent exits? | Not determined. No per-call greeting, intent acknowledgement or dispatch outcome from those runs. Elapsed time cannot select a branch. | inferred |

## Startup cuts (verified by experiment)

Fresh clone and install each time. Milliseconds. **Host** is the driver's
shell duration; all other times except the final column are relative to A's
SessionStart dispatch, including host scheduling. **Ready** is the first
observed Ready greeting, not the flip instant. **A+** is the first positive
sample. The last column is run end minus write start, not notification time.

| Node / A trace | Host | Socket mtime | Ready | A hook receipt | A+ | First edit to fail |
|---|---:|---:|---:|---|---:|---:|
| 26 off | 140 | 55 | not traced | output | 4652 | 517 |
| 26 original | 1690 | 135 | 1313 | Register 1653 | 5694 | 834 |
| 26 original | 1666 | 216 | 1840 | accepted 1679 | 11206 | 1727 |
| 26 original | 1746 | 331 | 2163 | accepted 1821 | 14550 | 5625 |
| 26 original | 279 | 421 | B only by 784 | none | absent through 12 s | no edit |
| 26 plus `openat` | 1749 | 555 | 2173 | accepted 1826 | 15574 | 7024 |
| 26 plus `openat,newfstatat` | 1665 | 533 | 2569 | accepted 1691 | 7313 | 1412 |
| 22 off | 175 | 86 | not traced | output | 6414 | 831 |
| 22 original | 1294 | 406 | 654 | Register 1014 | 7395 | 1256 |

- **Ready path.** In the 1690 ms run the hook still read Starting at 1301,
  then Ready, Stats at 1315, Preflight 1343, Open 1518 and Register 1641
  with 186 ms left in the request. No Intend. Registration preceded exit.
- **Starting path.** The four tag 16 sends had 142, 134, 121 and 146 ms left
  respectively in table order. The hook received `intent: accepted` 2, 3,
  11 and 3 ms later, then exited silently. In the last case `listed()` was
  true at 1962, the greeting still Starting at 1964, A active by 2573 but
  not positively listed until 7313. Only A was active at that gate.
- **Missing A.** The 279 ms run showed A hook exec at 21–22, exit 0 at
  295, no observed scope probe, daemon exec, greeting, Intend or Register
  under A. B was dispatched at 296. The socket postdated A. `listed()`
  returned true at 782 and again around 12157. Stats from 784 showed B
  only, no outstanding intent or owner failure. B reached ten files by
  6290. A had zero file keys. No edit, retry or manual start to hide this.

## What the evidence distinguishes

**Read in source code.** `squeal-cli/src/hook/{mod.rs,provider.rs}` and
`squeal-daemon/src/launch/mod.rs` give SessionStart 1800 ms from native
entry, not shell spawn. Only a validated Starting greeting in the last
150 ms offers an intent. Ready goes through the normal registration path,
even near expiry. The watchdog can exit 0. `socket/{client,intake}.rs` and
`service/intake.rs` distinguish acceptance from registration: a 30 s
lifetime and one attempt bounded to 2 s after dequeue, subject to fresh
eligibility. There is no replay on unknown outcome.

**Read in source code.** There is an earlier, independent contention limit.
`squeal-hooks/src/shell/{mod,roots}.rs` resolves a startup root and saves
its session route before calling the provider. A failed locate can return 0
immediately. `squeal-daemon/src/session_roots/files.rs:103` gives the
session-directory lock 250 ms of retries. A failed set records an error
(`session_roots/mod.rs`, `attempt`); `live.rs:33` returns it at lookup.
The provider maps that to a miss before `Session::start`. Settings errors
or non-absence probe errors can also fail before `launch/spawn.rs` runs
`systemd-run`. With debug off, the shell returns 0 silently on a fault.

**Inferred.** The 279 ms case fits an early refusal, not exhaustion of the
1800 ms hook deadline. Lock contention is possible, not established. The
attended waiter also resolves routes. Two route snapshots remained across
the two sessions, not evidence of which process wrote either. The reducer
kept neither lock outcomes nor internal errors. The three original A times
(1839/2143/1981 ms, no shell timeout; B only / neither / neither) do not
match this short miss. Tracing descendants can leave little time for normal
registration or move Ready past handoff. Neither a watchdog expiry nor a
dropped timely intent is established for those runs. No budget or eligibility
change follows from this sample.

## Method and limits (verified by experiment)

One disposable 8-vCPU Boat, no account environment, three new loopback
SSH fixtures, isolated HOME/XDG/temp. Verified `install.sh` byte-for-byte
against the commit and the [candidate 5 inputs](../tasks/beta-7.md#candidate-5-installed-inputs)
from workflow `50940606851`: descriptor commit, archive SHA-256 `c9b5c029…`,
installed binary `edd26f0f…`, runner host `ac1fd469…`. Used 433 r2
`d54058d5…` and supplement `a5b53f50…`, `extra/REPEAT.md` 1 and 3,
`--no-stable-session --gated --attended --idle --own-edits --observe 10`.
Kept the installed hook table, status watcher, A then B sessions. Attached
strace 6.8 to A's host before dispatch (`-f -ttt -yy -s 8192`, execve,
flock, sendto, recvfrom, exit_group). Reduced in memory, including daemon
traffic. No raw traces retained. Sandbox deleted.

Replaced the negative text test as a gate, not as a control. Sampled Stats
and read-only SQLite about every 200 ms after both calls. Required active A
with registration, `observation.ready`, ten files and ten A file keys
including `test/title.test.ts`. Changed `src/title.ts` to return the trimmed
string without the empty fallback, gate file absent. No prompt, named wait,
manual startup or follow-up tool hook. All eight edits produced revision 1
`empty title` fail in a new A run matching the file key. One PID/start-time
and daemon incarnation per run, one A registration through the result.
This does not test a write before readiness, Before semantics or delivery.

Matched Node 26.13.0 and 22.19.0 used npm 11.20.0. Separate setup failures:
22 host / 26 guests refused Node identity in both controls. Native npm
10.9.3 failed fixture creation (`edgesOut`). Both 22 controls with the
26-created fixture and guest npm 10 refused differing dependencies. In all
four refused listings A registered but never reached A+; no edit. These are
not successful first-edit checks.

Sources: [D16](../spec.md#d16-cold-hook-startup-and-execution-host-capacity-2026-12-21),
[356](beta-5-r6-start-repair.md), [370](beta-5-r6-loaded-start.md),
[455](../tasks/beta-7.md#455-late-ready-in-the-process-fixture),
[482](../tasks/beta-7.md#482-cold-sessionstart-without-registration).
Source paths above are under `rust/crates/` at the staged commit.
