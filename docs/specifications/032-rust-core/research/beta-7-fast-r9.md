# Beta.7 R9: Fast launched without an observed idle turn (032-510)

**Hold 433.** The attended session missed idle delivery without a restart.
The delay also missed the intended ordering. Neither proves why Fast
returned silently. Do not assign a fourth repair or retry for a pass.

2026-12-22. Static analysis only. Observations: **verified by experiment**
by 433, not new runs: [R9](beta-7-package-r9.md#fast-end-463)
(`4a498cfb2f`), retained `510/timeline.md` and `driver.patch` against
458's `driver-433-r2.tgz` (`d54058d55b`). Seconds from scenario start.
Source references are to Linux x64 `590d00a501afe8b07e31dfb26066639193de36ab`;
`C`, `D`, `H` mean `rust/crates/squeal-{cli,daemon,hooks}/src` respectively.

## What survived the reduction?

| Question | R9 `fast` observation |
|---|---|
| Fast entry? | A's batch vote completed at 19.082. Revision 1 title running, key `ece79eca`, no result. Unguarded main Stop dispatched 19.126. Fast took L1 at 20.12024 and reached socket traffic. Last retained Fast traffic: unnamed I1 send 20.81915, I1 non-refusal with eight `pending` tokens 20.82296. No parsed Fast Preflight, Admit, pin, Busy or Answer. Unfinished `exit_group(0)` 21.50724, host 0 with empty streams 21.525. |
| Slow or waiter first? | Slow Admit `stopSlow` 21.70579, silent Answer 21.71395. SessionStart waiter already gone. Stop waiter won L2 at 20.31282 but sent Wait Admit only at 21.88297, Pending 21.89116. Both observed admissions **after** Fast exit. No ordering barrier in `fast`. No Pending-before-Fast-Admit proof. |
| End or wake? | Same owner and registrations. A `in-turn`, no idle key at 21.531, 21.601, 24.615 and 84.627. Release 24.619, automatic same-key FAIL about 24.947. Pending polls either side, 178 Pending in all, no Wake. Final poll and cancel refused 4 after SessionEnd; waiter streams unknown. Named wait returned 1, next Read delivered once to A, then one recovery, no replay or sibling verdict. |

**Read in source code, R9.** `driver.patch:13–53` assigns roles by quoted
`execve` arguments, not executable identity or return. It looks for `[1,`
in one quoted syscall buffer. It keeps six-field sends and four-field
receives, aliases the incarnation and scans **keys and values** for words.
It discards the preceding length and command byte, expiry, socket identity
and transfer result. It cannot reassemble split, truncated or resumed calls.
The five-field Ready greetings, including ping, are not requests
(`D/socket/{transport.rs:14–29,85–114,client.rs:11–48,127–163}`).

**Inferred, R9.** Stats is the first command by construction and the strong
match for all three unnamed pairs, not a decoded tag in the trace.
`C/hook/provider.rs:98–105,136–154,297–333` joins Ready then requests Stats
(tag 7, null; `D/socket/message.rs:79–84,266–272`). Two populated roots
supply four `pending` keys each: observation, coverage, code and lint,
even when false (`D/service/{mod.rs:109–125,registry.rs:280–296,output.rs:13–23,229}`).
These are not Wait tokens. A complete Fast Preflight or Admit (tag 12)
would include its literal name, `prepare` and `stop`; its successful reply
also names the operation. Only on `admit` does the reducer extract engine
and prior (`D/socket/message/settings.rs:53–61`,
`D/socket/native/{mod.rs:77–79,205–215,response.rs:142–172}`,
`H/codec/{request.rs:117–136,event.rs:111–115}`). There is no proof Fast accepted
Stats, validated registration or stopped at that point. Missing lines
cannot exclude later traffic. Refusal 4 is Conflict, not Busy (0), per
`D/socket/mod.rs:267–275` and `D/socket/message/response.rs:20–42`.

## Clocks and effects

**Read in source code, R9.** `install.sh:2094–2121` installs wrapper execs
for Fast, Slow and waiter (2/3600/3600 s, only waiter asyncRewake).
`scenario-433.py:301–333,615` (original), patched `:367` and `host.py:14–33`
dispatch separate `/bin/sh -c` calls, awaiting only Fast (30/3700/3700 s).
Only Fast sleeps 350 ms **before** timing and launch. The 2,044 ms includes
shell, exec and teardown. It exceeded the installed limit, but the simulated
host did not kill Fast. Native Fast gets 1,800 ms from `main`, not dispatch.
Slow and waiter get 3,600 s, waiter default 3,540 s.
Connect and native steps cap at 2 s within the original deadline
(`C/main.rs:68–85`, `C/hook/mod.rs:51–83,99–116`,
`H/lib.rs:14`, `D/invocation/native/mod.rs:58,193–217`).

**Inferred, R9.** Assuming aligned monotonic driver and wall trace clocks,
earliest native expiry is about 21.276 (19.126 + 0.350 + 1.800).
The receive timestamp is at least about 453 ms earlier. The next 684 ms
to exit are not measured daemon latency. After Stats, CheckLaunch needs
Preflight, Register only if eligible, then Admit (`D/invocation/plan.rs:82–87`,
`C/hook/provider.rs:156–177,276–289`). Before sending, the client validates
the same root twice (anchor and settings) and reads another greeting
(`D/scratch/mod.rs:63–65`). Local work, tracing cost,
transport loss, refusal and expiry are not separated. Faults without debug
and normal silence both exit 0. The separate watchdog can also exit 0;
the reducer does not track its thread (`H/shell/mod.rs:179–215,224–233`,
`D/invocation/watchdog.rs:16–25,47–52`).

**Read in source code, R9.** No required groups. `stop.waitMs` defaults to 0
(`make-fixture.sh:16–21`, `squeal-policy/src/defaults.rs:17–25`). Slow
reads a local stamp before connecting, then goes straight to Admit
(`C/hook/provider/handoff.rs:111–139`). Its serialized stamp check
can lead to silence without RecordWait (`D/stop_facts/policy.rs:105–127`,
`H/stop/slow.rs:62–70`). Slow cannot substitute for Fast.
A null contact is separate from guarded
`Write::End`, which stores idle scope. Wait can stay Pending in-turn
without selecting anything (`D/service/hooks/drive/slow/admission.rs:28–47,70–93`,
`slow.rs:51–57`, `fast/decide.rs:50–67,112–145`, `idle.rs:161–175,258–268`,
`D/settlement/turn.rs:333–344`). Samples show no durable End, not a commit
history. There is no demonstrated loss **after** saving a key.

## Controls and decision (inferred, R9)

Undelayed R9 `r11n` (same first failure, untraced) saved the key and woke.
Traced `r11np` (prior pass) took **2,198 ms** yet Fast sent/answered at
24.667/24.791, idle 24.803, Pending 24.904, exit 2. Late admission alone
does not prevent wake. Neither isolates observer cost. External edit and
[R7 delayed Fast](beta-7-package-r7.md#fast-end-463-and-worktree-restart)
(Pending 10.671 before send 11.004) woke in the opposite order. No matched
TypeScript control. [012 CC2–3](../../012-claude-code-adapter/spec.md#cc2-hook-events)
require the idle transition; [D15](../spec.md#d15-which-differences-matter-2026-12-13)
40230/48304 cover replacements only.

[463](beta-7-silent-end.md) saw Busy at Preflight or stamped Admit. R9 has no such evidence.
[263 bind, 311 prior, 464 Slow stamp](../tasks/beta-7.md#464-concurrent-slow-and-fast-admission)
exhaust three requester repairs. So do Stop, [PostToolBatch](../tasks/beta-5-r5.md)
and [349](beta-5-validation.md#032-349-hook-budget-repair-3-and-cold-registration)
for watchdog budgets. Either fourth needs a human decision. Separate first
repairs 460 (wake observation), 461 (Wait during settlement) and 466
(lock handoff) do not explain this trace (see [repair evidence](../tasks/beta-7.md#460-first-repair-and-463-handoff)).

Hold costs no new run but leaves nine cases open. If authorized, prefer
one diagnostic first-failure cell without descendant tracing. Budget about
90 s of scenario time from 433, plus setup and instrumentation. Record
monotonic shell launch, native entry/deadline and exit cause, validated
Stats, Preflight and Admit outcomes and daemon End commit/key, not payloads.
Gate Fast launch on same-turn Wait Pending, not a sleep. Require idle before
release and one voted wake, no batch replay. A miss here can distinguish entry loss
from a post-End miss, not observer cost; isolating that needs an otherwise
matched traced control (another cell). Neither can erase the original miss.
