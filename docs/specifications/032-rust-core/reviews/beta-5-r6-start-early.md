# Beta.5 R6: early challenge of first registration (032-356)

Non-verdict analysis, 2026-12-21. This is not a candidate review or permission
to land. Read at `33725b546bd8940b17fbb67c13fb3419440ef60c`.

Two source-proven constraints need resolving before implementation: Before
does not authorize a root launch under the current contract, and Register
does not prove that the root watch exists. The proposed preflight recovery
does not by itself establish the row's first-edit guarantee.

## Verification and limits

- `GIT_NO_REPLACE_OBJECTS=1 git rev-parse HEAD` returned the commit above.
- `GIT_NO_REPLACE_OBJECTS=1 git status --short` returned no entries before
  this note was written.
- Read the task brief, cold-start research, 032 D15, 011 C8/C9, 012 CC2,
  the hook contracts and the source paths below. Read stable source using
  `git show squeal--v0.1.812:<path>`, with replace objects disabled.
- No experiments, installs, builds, tests, CI or benchmarks were run or
  requested, as instructed. Proposed tests below are unexecuted. No result
  or timing claim from the research was independently reproduced here.
- The research's stable control used the same hook sequence without a
  deliberately delayed daemon. It proves that sequence delivered in that
  control, not that stable always catches writes before its watch exists.

## C1. Before is not a launch boundary

**Proven contract constraint; proposed repair conflict.**

`research/wave-7-down.md:52` explicitly says Before has **no launch**.
`rust/crates/squeal-daemon/src/service/hooks/drive/before/NOTES.md:28-42`
requires no launch or Git for commands without an engine, and skipped
ensure for an edit's history peek. With no consumer, the driver allows
without opening one (`drive/before.rs:49-51`).

Stable `src/harness/shared/before-tool.ts:29-58` reads policy, recognizes
the command, opens the existing context, then resumes/peeks or checks a
test-command denial. `withContext` in `shared/hook.ts:102-145` supplies no
ensure step. `shared/deny.ts:45-60` resumes or peeks, without launch.
Current native planning agrees: `invocation/plan.rs:94` is Direct.

Changing this to CheckLaunch is observably different: the provider performs
Preflight and potentially Register (`hook/provider.rs:198-205`), and an
inactive preflight runs Git (`service/preflight.rs:129`). Root validation
can start on a standalone Before that stable would leave inactive. The
fact that preflight accepts this event in its protocol is not event-policy
authorization. 032 D15 preserves lifecycle and side effects and requires
exact parity when the contract is in doubt.

**Smallest check:** Ready clone, absent root engine, retained valid location,
no consumer, unchanged tree. Invoke only PreToolUse(Edit). Compare stable
and native: consumer stays absent, no validation root/run, silent allow.
Repeat with Read and Bash to catch a blanket Before change. Include an
existing consumer with a retired engine and an untold historical regression:
Before must still be able to deny once without relaunching validation.

**Action:** resolve this contract with the parent before implementing a
new Before launch. If the repair needs another owner or changed behavior,
report it rather than treating reuse of Preflight as sufficient permission.

## C2. Register is identity, not watch readiness

**Proven source property; missed-write interleaving is plausible, unexecuted.**

`service/registry.rs:289-313` starts the owner, publishes the active slot and
returns its registration id. `registration/mod.rs:87-88` explicitly calls
this asynchronous bootstrap and says a handle is not proof of readiness.
The spawned thread reaches `Owner::start` and `Journal::start` later
(`registration/mod.rs:180-193`). Journal startup fences and registers through
SQL before constructing the engine (`journal/mod.rs:64-99`). Only engine
construction subscribes the watch (`squeal-engine/src/assembly/mod.rs:233-240`).

The CLI validates only the returned id (`hook/provider.rs:110-133`). A
subsequent ordinary Before admission is not a readiness barrier either:
`service/hooks.rs:116-120` permits `Handle::last()` returning WouldBlock,
and `drive/before.rs:49-51` allows a missing consumer immediately.
`service/NOTES.md:229-234` expressly derives presence from a published loop
observation, not registration success.

**Smallest distinguishing test:** hold the real owner before watch creation
with an existing deterministic test barrier or controlled writer exclusion.
Let the shipping CLI reach the proposed recovery and return from Before,
then immediately write the failing test before releasing bootstrap. Require
an actual run at the edited bytes and exactly one delivery at later batches.
Assert the ordering with barriers, not sleep or Stats root count. Request
ownership if a deterministic seam outside 356's files is necessary.

**Action:** identify the existing operation, if any, that proves observation
is armed before the hook returns. Register, clone Ready, a registration id
and a consumer generation each prove different facts. A full baseline or a
synthetic edit would change policy rather than close this proof gap. Waiting
for all discovery is not automatically necessary or within the hook budget.

## C3. Recover the half-open state without opening again

**Proven control-flow gap in the current plan; repair outcome unverified.**

`hook/provider.rs:172` opens the consumer before Register at line 205. A
kill in between can leave a consumer and no engine. A later interactive
prompt with that consumer is Direct (`invocation/plan.rs:65-66`), so it
does not attempt Register. The cold-start research observed this on R5;
its absence in three R6 samples does not rule it out under a shorter budget.

**Smallest check:** complete Open, terminate that CLI before Register,
then send a prompt with the same session and agent. Test interactive and
noninteractive forms separately, followed by Before, an immediate write
and PostToolBatch. Keep the original generation, owed header and primer
semantics; do not make a paid prompt an unconditional launch boundary.
Repeat with compact/reload and two concurrent recovery calls. Both callers
must keep one engine identity and one consumer view. A noninteractive
prompt with no consumer remains silent and creates none (plan lines 67-68).

**Action:** distinguish the half-open case from fully absent registration.
If the intended mechanism cannot recover both, report the remaining case.

## C4. Stop policy must be checked before the real mutation

**Proven policy constraint; recovery scenarios unverified.**

011 C9 says an ordinary stop holds until an actual tree change or explicit
start. `--until-start` survives edits. An intention to Edit is neither.
Existing inactive preflight verifies the stop evidence before eligibility
(`service/preflight.rs:78-95`). Bypassing that check for first registration
would start unrequested work.

**Smallest controls:** absent engine and no prior results, ordinary stopped
mark with an unchanged tree: Before must not clear it or start validation.
Then perform the real write and batch. Separately hold `--until-start`
through prompt, Before, write and batch: no validation may start. Repeat
when stop is installed between preflight and Register. A cold ordinary-stop
case with no earlier results matters: the research's successful ordinary-stop
control had prior results, which can hide the first-registration gap.

**Action:** retain the actual stop facts and distinguish permitted restart
after a write from a claim that the root was already watching before it.

## C5. No pre-hook, or Ready still later, remains a separate limit

**Proven mechanism limit; exact resulting output unverified.**

Recovery that occurs only in Before cannot help a missing pre-hook. It
also cannot help if the clone remains unavailable throughout that hook's
existing budget. After the write, the first registration can seed its
initial inventory with the edited bytes and never observe a change. The
research already identifies the fresh/no-results case under lookup-only.
Stable starts a daemon with the root at SessionStart; native launches with
only the common directory and gets settings later through Register
(`research/beta-5-r6-start.md:131-143`). This is the structural difference.

**Smallest controls:** omit Before entirely; separately keep Ready blocked
through SessionStart and Before, write, then release Ready and send only
PostToolBatch. Require honest current/unknown state and record whether a
real run/delivery occurs. Do not warm the worktree, add a prompt, or seed
prior results in these controls. Do not claim stable promises capture of
arbitrarily early writes: its delayed-watch control was not performed.

**Action:** report these limits explicitly. If 356 requires catching those
writes, request a bounded ownership/contract decision. No blanket replay,
default baseline change or longer hook budget is authorized.

## C6. Preserve authority and owed news across recovery

**Plausible counterexamples; no current defect asserted.**

`service/hooks/native.rs:165-195` compares the original prior under the
bound owner; `hook/provider.rs:169-170` compares the preflight stamp before
opening. Neither a stale stamp nor a lost reply permits selecting a new
owner. `service/registry.rs:245-269` enforces engine identity and exact
settings. `squeal-hooks/NOTES.md:20-35` preserves owed registration text and
rejects replay after uncertain results.

**Smallest cuts:** end/reopen the consumer after observing the prior; change
settings or install a conflicting root between preflight and Register; lose
the Register reply after acceptance. Refuse rather than rebind, replace or
replay. At an actual regression denial, submit a negative vote, then a later
batch: the regression remains owed exactly once. Repeat a lost vote reply
without treating it as rejection. First-seen failure must allow the edit
and deliver later; it must not become a regression denial. Cover paid
registration separately so recovery does not reset its view or primer.

## Inputs for implementation and final review

Resolve C1 and the watch-ready proof in C2 before selecting the repair.
Send the deterministic shipping regression and stable control to the fresh
candidate reviewer, together with the half-open and stop controls. State
the no-pre-hook and later-Ready outcome explicitly. This note contains no
PASS/FAIL verdict, executed regression result or assessment of a final SHA.
