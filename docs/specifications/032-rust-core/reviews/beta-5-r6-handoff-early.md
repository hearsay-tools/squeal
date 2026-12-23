# Beta.5 R6: early challenge of startup handoff (032-356)

Non-verdict analysis, 2026-12-21. Source snapshot:
`4098dbc88a0c08ef1e02dd2960869d2c3aa55ce8`. This is design input under
032 D16, not a candidate review, landing approval or independent verdict.

The bound Starting socket is the useful shared boundary: it already names
one clone incarnation and is reachable by launchers and joiners. Keep its
new authority limited to accepting bounded validation intent. Neither that
acceptance nor subsequent Register establishes a live root watch. A private
inherited channel to the launching child alone cannot serve concurrent
joiners. No implemented handoff or proposed repair note was present in this
snapshot, so the interleavings below challenge alternatives, not a diff.

## Evidence and limits

- `GIT_NO_REPLACE_OBJECTS=1 git rev-parse HEAD` returned the snapshot above.
  `GIT_NO_REPLACE_OBJECTS=1 git status --short` returned no entries before
  writing this file. Source and stable-tag reads used replacement-disabled
  Git after the initial orientation read.
- Read the R6 common rules and startup-handoff brief, 032 D3/D14/D15/D16,
  the cold-registration research and earlier first-registration challenge,
  relevant 011 C8/C9 and 012 CC2 contracts, and source cited below.
- `research/beta-5-r6-start-repair.md` was absent. The cold-start
  research's experiments and stable control are reported evidence, not
  independently reproduced here. Stable's control did not delay its watch.
- No experiments, installs, builds, tests, CI or benchmarks were run or
  requested. All tests below are proposals. Product and live state were
  untouched. There is no executed verification or performance verdict.

## C1. Separate bind, Starting acceptance and Ready

**Proven source constraints; proposed transfer outcome unverified.**

The actual order in `service/mod.rs:356-383` is lifetime adoption,
allocator checks, **Server::bind at 366**, temp setup at 367,
**Writers::open at 368**, Service construction at 369, then Ready at 383.
Bind is before writer opening, not after it. This corrects the contrary
statement in my first progress message; the correction was sent separately.
The reproduced late-Ready problem must be tested in this after-bind window.

`socket/client.rs:83-93` refuses a non-Ready greeting before sending a
request. `socket/desk.rs:182-203` independently refuses non-Ready dispatch.
Service itself does not exist throughout Starting. Reusing an ordinary
Register therefore needs more than relaxing the client gate, and relaxing
the general gate would expose operations before their owner exists.

**Smallest test:** bind and expose a validated Starting greeting, block
writer initialization, then run eligible SessionStart for roots A and B
in the same clone. Both hooks must finish within their original budgets.
Accepted intents remain with that incarnation after both hooks exit and
can start both eligible roots after release. Ordinary Register, Native,
HookOpen and lifecycle calls retain their non-Ready behavior. Assert no
consumer, output receipt or watch-ready claim from accepting the intents.

**Action:** use a narrowly scoped internal admission owner that exists
before Service. Keep the existing identity, scratch and lifetime checks.
Do not advertise Ready early to make existing calls work.

## C2. Close the Ready transition and distinct-root join cases

**Proven ownership constraint; transition races plausible, unexecuted.**

Only the launch claimant obtains a child in `launch/mod.rs:48-60`.
Joiners keep probing. `launch/spawn.rs:77-95` currently sends the lifetime
file on stdin; `launch/NOTES.md` requires adoption before stdin reuse.
That descriptor is authority, not a settings stream. An inherited-channel
design must preserve its ownership and still explain how root B joins.

The sharper socket race is B receiving Starting, A draining the queue,
the daemon becoming Ready, then B completing its transfer. Starting-only
admission can drop B. An independent enqueue can acknowledge B after the
only drain and strand it forever. This is not solved by a larger timeout.

**Smallest tests:** barriers before complete-frame admission, after an empty
drain and around Ready. Reverse A/B ordering. Every accepted entry must
reach one execution attempt or explicit invalidation/expiry, including an
arrival crossing Ready. Equal requests for one root must not create two
engines; distinct roots must not overwrite one shared slot. Conflicting
settings for one root must not become last-writer-wins. Test a normal
post-Ready registration racing the final pending entry too.

**Action:** serialize queue admission, handover/draining and closure under
one owner. Define duplicate and conflict behavior before implementation.
Do not hold its mutex across Git, writer waits or engine bootstrap.

## C3. Deferred execution needs fresh authority

**Proven contract constraints; stale-intent examples plausible.**

D16 retains eligibility, settings and stop checks. Existing inactive
preflight verifies live evidence under the selected authority
(`service/preflight.rs:73-92,104-136`). Register validates again after slow
retirement and refuses an unrequested settings replacement
(`service/registry.rs:229-314`). Literal path spellings and the complete
environment participate in Settings equality (`socket/mod.rs:74-84`).

**Smallest cuts:** accept settings S0, then install a held stop before
drain; no validation starts. Repeat with an ordinary stopped unchanged
tree; intent to edit cannot clear it. Test the actual subsequent write
separately. Accept S0, register S1 before drain, and require no replacement
by S0. Repeat after root retirement/replacement and after policy or root
identity changes during an external check. Reuse an old intent against a
new incarnation at the same socket path: reject before sending settings
to that successor. A PID, matching clone or stale address is insufficient.

An in-memory settings snapshot is not inherently obsolete because its hook
exited. Obsolescence needs authoritative contradictory evidence, conflict
or expiry. Do not fetch a different caller's environment to make it fit.
For conflicting pending inputs without an established owner, document the
bounded refusal/coalescing rule rather than claiming arrival order proves
which is current.

**Action:** re-evaluate permission when consuming the intent and fence the
actual registration effect. A queued boolean from preflight is not a
durable authorization. Preserve the existing runtime/settings comparison
rules; no implicit replacement, ambient defaults or process-global env.

## C4. Separate transfer completion, call expiry and intent expiry

**Proven D16 requirements; proposed failure cases unverified.**

An intent must outlive a timely accepted IPC call for late Ready recovery.
Using the original hook deadline as its execution expiry would discard
exactly that case. Conversely, a new full allowance per retry or duplicate
would keep abandoned work alive. The synchronous hook budget stays fixed
(`squeal-cli/src/hook/mod.rs:86-102`); intent retention is a separate,
explicitly bounded daemon responsibility authorized by D16.

**Smallest tests:** terminate the sender before the last frame byte, after
complete admission but before its acknowledgement, and after the ack. A
partial transfer creates no intent or effects. A lost acknowledgement is
unknown to the caller, not permission to replay. Duplicate arrivals do not
renew the original retention clock or perform lifecycle effects twice.
Test just before/at/after expiry, expiry during a slow permission check and
expiry while another root drains. Retire the entry before making one
bounded attempt; do not loop on ambiguous acceptance or writer completion.

**Action:** specify acceptance, acknowledgement meaning, retention origin,
maximum age, execution cutoff and terminal cleanup. An acknowledgement
means only that the bounded intent was accepted, never validation success,
registration success, a consumer open or a delivery vote. Preserve existing
uncertain-mutation behavior even if a writer can finish after a timeout.

## C5. Bound retained input and drain work, including shutdown

**Proven existing limits; queue exhaustion/teardown cases plausible.**

Current socket limits include 256 KiB requests, depth 32, 64 partial peers,
8 KiB per receive turn, a two-second receive budget and finite worker lanes
(`socket/transport.rs:7,53`; `socket/desk.rs:15-40,155-180`). These bound
individual transfers, not a new backlog of complete settings. D16 requires
bounded pending data and work. Retaining full Hook or Admission objects
also risks retaining consumer authority the intent does not need.

**Smallest tests:** exceed per-entry and aggregate byte/count bounds; send
bounded duplicates and distinct roots; hold one partial peer while another
finishes; use malformed identity, wrong clone/version, a foreign root and
invalid settings. Check bounded admission work and memory before any ack,
no silent eviction of already accepted entries, and service responsiveness
while one intent's Git or bootstrap is slow. Duplicate checking must itself
stay bounded. Treat this as defensive input validation, not a new trust model.

Stop between enqueue and drain, between dequeue and registration, and
after a permission check. Also fail temp/writer/Service initialization
before Ready. No pending entry may start work after shutdown wins, survive
into a new incarnation, hold teardown waiting for an expired sender, or
leave an extra inherited descriptor holding lifetime. Clear retained
settings on success, refusal, expiry and bootstrap failure. Preserve exact
socket-inode cleanup; never unlink a successor's endpoint. Exercise old
clients against new servers and new clients against unsupported peers:
unsupported is unavailable, not a helper or protocol fallback.

**Action:** share the stopping fence with intent admission and consumption.
Bound concurrency and external work independently of queue size. Keep
settings/environment out of disk, args, logs, stats, errors and Debug.
The private scratch assumes trusted same-user paths; this is not protection
against a same-user process deliberately bypassing that trust model.

## C6. Prove the first edit, and state the remaining time window

**Proven source property; earlier-than-watch edit loss plausible here.**

Register publishes an asynchronous handle (`registration/mod.rs:87-88`);
the root owner subsequently starts its Journal (`181-196`), and engine
construction subscribes the watch (`squeal-engine/src/assembly/mod.rs:234-240`).
Moving Register before Ready alone does not close that gap. Even a first
observation may already contain the edited bytes as initial inventory.

**Required positive regression:** a fresh worktree, lookup-only, no prior
results, Starting bound but Ready later than SessionStart's budget. No
prompt. Preserve the earlier deterministic red regression's startup-release
and edit schedule: PreToolUse(Edit), an immediate failing write and only
PostToolBatch. Require a real run at those bytes and exactly one delivered
failure. Record the watch/observation ordering separately; do not make the
test green by adding a wait for root readiness before the edit. Repeat
with no pre-hook, repeated batches and two roots joining the same startup.
Compare the actual shipping chain to stable.

**Separate limit controls:** write while the accepted intent is pending,
write after Register but before watch creation, and delay actual bind
beyond SessionStart. The last is a pre-bind limit, distinct from the
reproduced after-bind startup window. A socket-only handoff cannot transfer
before an endpoint exists. Report the resulting unknown/run/delivery
behavior without claiming stable captures arbitrarily early edits: its
reported control did not delay the watch. No longer hook deadline, synthetic
edit, blanket replay or full baseline may substitute for this evidence.

Keep Before's no-engine no-launch contract and the noninteractive prompt
control. The deferred path must not Open a consumer, change generations,
reset primer/debt, pay a negative or unknown delivery vote, or acknowledge
news. End/reload while pending must not resurrect consumer state; assess
validation permission separately, since absence of a consumer alone is not
a stop. Include the half-open Open-before-Register state and prior-results
controls so either cannot hide the cold case.

## Inputs for implementation and independent review

Send the proposed sequence, bounded retention/drain rules and exact file
ownership to the parent before implementation, as the R6 brief requires.
The natural proof layers are socket/launch barrier tests for C1-C5 and the
shipping CLI daemon chain for C6. Keep frozen stores, key formats and
runner-host protocol untouched; this authorization is internal startup IPC.
Do not copy stable's root argv/environment launch to recover its liveness.
Stable `ensure.ts:269-277,320-340` launches a root daemon without waiting;
native must retain its clone ownership and privacy contracts.

Resolve or explicitly report the pre-bind and before-watch limits. Supply
the fresh final reviewer with the red/green shipping regression, race cuts,
negative controls, actual bounded-input values and verification results.
This note supplies no PASS/FAIL verdict and cannot accept its own repair.
