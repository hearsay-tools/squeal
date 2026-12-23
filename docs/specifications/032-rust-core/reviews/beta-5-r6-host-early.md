# Beta.5 R6: host pool early challenge

2026-12-21. **Non-verdict analysis of planned 032-359/360 and the future
host-agent bridge.** This does not approve a candidate. Final review must
remain independent of this challenge and the implementation.

## Evidence and limits

Read-only source baseline:

```text
$ GIT_NO_REPLACE_OBJECTS=1 git -c gc.auto=0 rev-parse HEAD
9629254e214de1e0da61ab47a16cb0f42e4160c6
$ GIT_NO_REPLACE_OBJECTS=1 git -c gc.auto=0 status --short
(no output before writing this note)
$ GIT_NO_REPLACE_OBJECTS=1 git -c gc.auto=0 diff squeal--v0.1.812 -- src/core/capacity src/core/slow/slot.ts src/core/scheduler/local-permits.ts
(no output)
```

The TypeScript oracle tag resolves to `ace84ed8f3eb094a23aca0bf28fb20aa36366dfe`.
Read AGENTS, process, vision, styleguide, board, 032 D15/D16 and status,
011 C10, 021 D18, 030 D5, the R6 common/host briefs and
`research/beta-5-r6-host.md`. Rust paths below are relative to `rust/crates/`.
Line numbers name this baseline. The new host policy and file modules are
not present here; their implementation and integration are **unverified**.

No experiments, installs, builds, tests, CI, benchmark, product changes or
live-state operations were performed. Suggested checks below have not run.
Squeal reported no dependencies installed and no test results at revision 0;
no validation command was requested. Source inspection establishes the
named mechanisms, not execution evidence for a future implementation.

Actionable cases were sent promptly to parent `@1825` in progress messages
`305b1bef-af43-4ffd-b108-b755accc8b8b`,
`d5ab285a-cbc6-4201-a433-e9d67a527aea`,
`d41e80c8-79c2-4298-a029-aeec6eb9d391`,
`acf87e7a-203a-4bbd-838c-a334436de571`,
`ce1bb6a5-3658-456a-beb2-732c7a6dd490` and
`d478d8a8-1c49-420e-be6e-4e8d08446d1b`.

## Bridge cases to settle before wiring

### H1. Interest, unclaimed staging and a claimed reservation need distinct lifetimes

**Proven source constraints; proposed bridge outcome unverified.**
`capacity/mod.rs:13-14,73-90` gives a clone waiter 250 ms of interest, renewed
only by an offer. The design input D2 proposes a refusal retry as late as
the agent's next look, up to 2 s, and expiring staged permits with interest.
`capacity/NOTES.md`, Rules and bounds, expressly forbids expiring an offer's
reservation while its owner stalls. TS remote admission similarly removes
the hold timer when `claim` transfers a grant (`remote/admission.ts:94-99,138`).

**Small checks:** deny A at monotonic time 0, let B offer at 251, and deliver
A's host result at 2000. It must not resurrect expired interest without a
fresh eligible demand. Separately, claim A's stage in `Turn::offer`, block
launch for over 250 ms, and have a foreign process attempt the same permit.
It must stay held. Cancel an unclaimed stage, then deliver its delayed result:
close that result, never install it into the replacement demand.

**Bounded requirement:** distinguish demand interest, unclaimed stage,
claimed reservation and acknowledged lease. Atomically claim against demand
generation and incarnation. Stop stage expiry at claim. Do not repair this
by renewing interest on timer-only reconciliation or expiring live leases.

### H2. A staged grant must have a claimant eligible in the clone queue

**Plausible future deadlock/starvation.** The host agent serves roots by host
seniority (design C), while `State::first` uses clone FIFO with Edit/Batch
urgency. Suppose clone FIFO is A then B, but host policy selects B first.
With one host permit, B holds the only stage and cannot pass clone FIFO;
A is first but has no host permit. Repeating expiry and restaging B need
not make progress. This is possible even with one process and no foreign
holder. Host fast/slow rank is not the clone's urgent/nonurgent rank.

**Small check:** reverse host and clone rank with one permit, repeat looks,
then add an urgent Batch. Require progress by a valid claimant and preserve
FIFO within the existing class. A wide head with `least=2` and a junior
one-worker stage is a second discriminating case.

**Bounded requirement:** expose clone eligibility to staging or reconcile
unclaimable stages before allocation. Do not let a junior stage become
an indefinite reservation. Edit remains unleased; do not make an edit wait
for the host agent. Batch may select the existing unleased fallback when
its leased pick is refused or too narrow (`width.rs:87-104`); retire unused
stages and count that execution's CPU rather than treating it as a grant.

### H3. A root-only stage can cross a policy boundary

**Plausible future bypass.** D2 records kind/lane/minimum, but its available
term refers only to permits staged for the root. A checkpoint stage taken
while the host exceeds the background ceiling cannot silently become a
Backlog grant after selection changes. A different minimum or incarnation
can make the same width unsuitable too. `Ask` currently lacks pool kind
(`squeal-scheduler/src/lib.rs:133-138`); Kind alone cannot identify requested
files that make a tier checkpoint work.

**Small check:** stage checkpoint width 2 above the ceiling, replace demand
with Backlog width 2 before claim, and require a fresh applicable decision.
Reverse it, change slow/fast priority, change minimum, and replace the same
root's incarnation. Alternative asks in one turn still reserve their maximum,
not their sum. Settling no launch, Remote or Unleased releases the unused stage.

**Bounded requirement:** validate policy and demand generation at claim;
preserve the existing maximum-reservation rule. Keep scheduler calls free
of file, CPU-source and thread-wait operations.

### H4. Permanent host/project limits below a minimum need planner handling

**Proven interface mismatch for the proposed simple minimum; bridge unverified.**
TS `pool.ts:339,493-496` clamps the minimum to the pool/project maximum;
`test/capacity/least-floor.test.ts:103-126` expects least 4 to get 3 on a
3-slot host, or 2 under a 2-slot project cap. Clone `Turn::offer` adjusts a
Backlog/Turn minimum only above its own `pool.limit`, and returns that clone
limit as `Grant.full_width`. `width.rs:144-146` uses this field to select a
single file when the whole-tier minimum is permanently impossible.

**Small check:** clone limit 7, host or repository cap 3, Backlog ask
`want=least=4`. The host port can stage 3, but `min(clone free, staged)`
remains below the clone's unchanged least 4 forever. Distinguish this from
temporary contention leaving only 3 of a possible 7 free. Also cover Slow,
whose allocation checks its per-file minimum (`groups.rs:239-268`).

**Bounded requirement:** communicate the effective permanent maximum to
minimum/selection handling. Preserve runner correctness: a file that needs
multiple workers cannot run on fewer permits merely because a minimum was
clamped. Do not change the pure policy's TS vectors to hide the seam.

### H5. Raising retry_at does not itself stop the 25 ms owner loop

**Proven source correction to design D2's performance claim.**
`registration/drive.rs:174-180` caps receive timeout at 25 ms; line 95 calls
the engine step on each such timeout. Returning a later capacity retry does
not remove those turns. A denied offer that signals a fresh host look each
turn could still cause about forty I/O looks per second per waiting owner.

**Small check:** hold host capacity for two seconds and count owner turns,
agent wakes, mark reads/writes and CPU samples separately. Repeated identical
demand must not bypass the host recheck cadence. Real release/new-policy
signals must still cause a useful prompt look. Keep earlier engine, runner
and acknowledgement deadlines. 359/360 need no daemon edit for this note.

### H6. Remote return must retain original policy and dispatch identity

**Proven pre-existing state loss; future repair unverified.**
`capacity/handoff.rs:42-71` implements away through `move_to(0)`, replacing
the slot with empty Usage. A later back cannot reconstruct prior Unleased
from that empty slot. Back without away also removes/reacquires its charge.
These are not findings against the unimplemented 359/360. Design D5 already
calls for the TS distinction; the bridge must implement it, not just add
host counters to the current move operation.

**Small checks:** direct-local back retains the same lease without a host
round trip; Edit away/back remains unleased; remote-only Backlog dispatches
while local permits are saturated, then waits for both host and clone
admission if it returns. Preserve original least and width, and treat a
promoted Batch return as checkpoint. `whenLost:not-run` takes no local
permit. Repeat back and away idempotently; cancel while waiting or after
grant but before local launch. Test an old flight after a newer generation.
`routed.rs:23-35` polls back outside the owner loop, so fallback demand needs
its own valid lifetime rather than depending on idle scheduler offers.

**Bounded requirement:** retain original exemption/kind/least plus actual
away state and flight generation. A failed pool is distinct from Busy:
TS `TierCapacity.take` logs failure and returns ungranted, while refusal
waits (`scheduler/capacity.ts:96-112`). Preserve that distinction explicitly.
Do not silently spin forever or invent successful validation.

## 359: calculation and commit bookkeeping controls

**Proven TS source contracts; port results unverified.** Keep plan and actual
take distinct. `pool.ts:348-392,515-530` reserves seniors' unmet shares,
then derives grant from retained SQLite connections. A short take below
fewest closes every newly acquired permit. Only actual retained grant
updates served/since/pending; publication failure restores prior state.

| Small control | Required distinction |
| --- | --- |
| Target 2, fewest 2, senior reserve 1, two physical permits free | Retain one then release it; final grant 0, pending want preserved, waiter not served. With three free, retain 2. |
| Mark publication fails after a successful take | Return all newly held files, expose failure, restore prior since/slow/least/pending. A retry is not a second lease. |
| Ceiling 0, lone backlog want 10, least 2, slots 3 | Fair-share total rises to 2 and floor may grant 2; after service it rotates behind other waiters. |
| Same-project peer already holds the repository cap | Target 0 even if fair entitlement or floor is positive; no preemption and no project overflow. |
| Equal since and ids in reversed input order | Fair shares use fast/slow, since, then id. `servedBefore` uses strict older since, not the share comparator's id tie-break (`pool.ts:832-835`). |
| A partially granted tier then shrinks/releases beside another lane | Preserve unsatisfied demand and age; update actual grant/background. Reset the CPU window when workers return. |
| Quiet pending demand before either clone starts | Include it in sharing with grant 0; actual acquire replaces quiet demand, it does not add it again. Unchanged quiet writes have a 5 s bound. |

Keep three CPU-source cases, not a single optional sample: no tree means
no CPU gate, no Edit mark and absent cores, but still background-sized fair
shares. Tree with no host means marks-only gating, including floor, without
a host-ceiling log. Tree and host use
`max(foreign marked cores + clone cores, host beyond clone + clone cores)`.
A checkpoint retains the grants-below-half escape; Backlog does not.
Missing peer cores means grant; missing background means all grant.
A positive partial grant has no refusal; classify zero as share before
ceiling before queue (`pool.ts:192-195,686-704`).

For multiple roots, exclude all own on-disk marks, add every sibling's
in-memory demand/grant/background/project, and avoid counting sibling CPU
again if the gate's own term is the clone total. Two roots using a measured
4 cores must publish a total of 4 and gate at 4, not 6 or 8. Separate staged
permits from executing-worker weights. Include Edit/beside/analysis CPU
once; lint backlog needs an attributable root, not an anonymous second pool.
Roots in one repository share its cap; different repositories do not.

## 360: files, mixed holders and readers

**Proven existing ownership shape; new operations unverified.**
`hold/permit/mod.rs:35-55` and TS `slow/slot.ts:243-271` keep the committed
EXCLUSIVE-mode connection open. BUSY/LOCKED is refusal, not an I/O failure.
Do not substitute pid records for lock ownership, or drop the connection
after writing its row. Lowest-index order and releasing excess acquisitions
must match the policy's senior reserve calculation.

The useful controls are both directions: Rust takes while TS holds, TS takes
while Rust holds, then orderly release and process death. Repeat with an
exec mark and a `runner-host:<root>` mark in the same private directory.
Reader fixtures alone do not prove mixed-process locking. Holder rows use
the clone pid, stored real-path worktree id and epoch milliseconds, not a
root hash recomputed from its spelling or a monotonic timestamp.

`host/permits.rs:103-154` already probes/reads via SQLite. Run the existing
immutable record reader and normal SQLite probe repeatedly in the holder's
process while an independent child tries acquisition; the child must remain
refused until release. Include concurrent reader threads, multiple held
indices, and unusual URI path characters. A same-process-only successful
read is insufficient evidence about OS lock survival. Avoid ordinary raw
opens of permit inodes, including diagnostic helpers. No such experiment
was performed by this challenge.

Keep private-directory checks on each acquisition, owner/mode/link handling,
malformed database versus Busy, and safe temporary publication. Test failed
rename and cancellation cleanup without deleting another demand's files.
Atomic marks must preserve absent optional fields and legacy fallback values;
read TS, Rust, exec and runner-host records, skip `.tmp`, skip every own id,
and ignore malformed peers. Check fresh at 29,999 ms, stale at 30,000 ms,
plus future mtime/backward wall-clock movement against TS's age calculation.
Do not apply monotonic waiter expiry to epoch mark timestamps.

## Shutdown, acknowledgement and scope of completion

**Proven lifecycle constraint; bridge outcome unverified.** A cancelled run,
completed execution, submitted writer batch and successful ack are different
events. `capacity/NOTES.md` holds local charge through exact ack.
`registration/mod.rs:181-242` additionally quarantines Admission on failed
fence/unwind. Claimed host permits need the same charge lifetime. Otherwise
a foreign TS process can start work while Rust still owns an ambiguous flight.
Ordinary unclaimed stages should retire promptly on cancellation/shutdown.

Check stale ack, failed ack, cancellation with pending write, normal retire,
failed fence, and a delayed host result after root replacement. Aggregate
same-id incarnations into one mark; retiring one must not clear the survivor's
mark or close its permits. File cleanup and late-result rejection need an
incarnation/flight token, not just a path or root id.

The pure policy/file split fits the brief and avoids I/O in scheduler steps.
359/360 alone do not enable D16 admission. Tail shrink, quiet-demand wiring,
lint ownership and refusal publication are listed as later slices in the
design input. Their omission remains visible when judging the integrated
355 restoration. Parent owns exact-candidate CI, mixed-version and remote
execution evidence, and paired scheduler/hooks gates. Nothing here changes
their requirements or supplies a landing verdict.
