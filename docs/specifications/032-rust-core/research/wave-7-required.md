# 032-135: Stop during an outage

**Recommendation [inferred]:** Decide Stop from the last recorded validation
state, not from a header rendered without live proof. Keep present-tense
claims behind Fresh. This recovers both decisions in [123](wave-7-down.md)
without treating an outage as a new edit or a completed validation.

All tags refer to [TS 0.1.811 and Rust development at 21757b2](https://github.com/hearsay-tools/squeal/tree/21757b25097d3ced0b8084ff776dd4ccf453b73b).
C = `src/core`, S = `src/harness/shared` (both `.ts`), T = `test/harness/*.test.ts`,
D/H = `rust/crates/squeal-{daemon,hooks}/src` respectively. Tests cited below
were read, not run. Only the synthetic probe at the end ran.

**Two acceptance cases [inferred].** Start with one hold left and no other
reason. (1) After silent fast end, an untold required failure lands at K
and the daemon stops by request. Slow takes one hold, even beside another
open file. D history now misses it. (2) Down without request, already told,
only a recorded pass at K: fast without a waiter should end silently, slow
with a handoff should not wait. D history now supplies a spurious open file.
These are input contrasts, not service results: D `service/hooks/drive/{fast,slow}.rs`
return `Unavailable` at this commit.

## Which decisions survive loss of the engine? [read in source code]

Assume an edited main session with budget and, for slow, a recent idle
handoff. Resolve the first owning group before filtering for Stop (default
`slow` under `requireSlowSuite`, configured groups at `stop`, enabled lint
tools). S `stop-{decide,required,slow}` read **stored** validity, not a
freshness test. H `stop/{fast,required,slow}.rs` can apply the same order.

| Question | TS decision and controls |
|---|---|
| Is the file open? | C `state/{derive:classify,required:requiredNotCurrent,slow:90-113}`. A listed required file closes only with nonempty states **all** stored current, including setup. Matching non-null result and inventory key K wins even over a forced retry at K. No states, pending, stale or unknown keep it open. Delisted: no open file. Runner refinement alone opens only required tests and requests no group. |
| Does a failure count? | Per **check**, even in a mixed file. C `state/header:toKnownFailure`, S `stop-required:untoldFailures`. Stored-current FAIL counts regardless of observation revision. Fast required never holds for it alone (news, not a hold). Slow holds for an absent, nonfail or different normalized fingerprint in this consumer's view. Same check and fingerprint at new key L stays told. Compare the actual view, not idle keys or the displayed prefix. TS defaults a missing failure fingerprint to `""`; H `stop::untold` compares options. Test null versus empty. |
| What if K was superseded? | With L queued, K is pending; with key withdrawn, stale. Neither failure blocks as current. Keep the historical event and last failed revision. On a new L result decide again, even if idle owed K: pass silent, changed FAIL holds until told. T `stop:52,68,151`, `stop-slow-untold:89-225`, `stop-slow-boundary:63-120`. |
| Which side can hold? | C `state/required:requiredLintOpen`, S `stop-lint`. Pending or stale required lint opens, unknown alone does not. Once open work no longer takes priority, slow includes all untold failing findings, even the sixth. Either entry also holds for required `lint.blocking` failures, even if told or open work delegated: went to fail in own revisions since adjusted registration, excluding gaps, still failing at recorded key. Not stale, not part of test counts. T `stop-stopped-daemon:110-190`, D `../tests/stop_facts/sides.rs`. |
| Which other gates? | Fast order when not active: `blockOnKnownFailures` (all stored-current failures, even told; pending/stale named separately), `requireFullSuite`, required, complexity, other blocking lint. Active fast retains only required. Only required spends a hold. S `stop-decide:decide`, T `stop-holds`, `hooks:273`. |
| What satisfies full suite? | Latest completed non-lane checkpoint by `completed_at DESC,rowid DESC`, revision equals latest R (including 0), **not awaiting install**. Completion, not pass. Later lane does not erase it. No qualifying completion, older only, running only or awaiting install: block with last revision or none and `squeal run --all`. C `store/repos/runs:lastCompletedFull`, `state/header:109-140`, `rust/crates/squeal-states/src/{reads,header}.rs`. |

**Probe [verified by experiment].** Both Nodes gave the same 36 decisions
per version at R=3, observed at 2. Stopped, down and running start: K pass
or told K fail gave neither step. Untold K fail, with or without a queued
retry, gave no fast step and a slow `failing` step. K fail with L queued or
null inventory key gave neither step when stopped, otherwise `open` on
both entries (`squeal run --slow --wait`, slow `after 0.4 s` with supplied
400 ms). `withToldStart` replaced `stopped:true` with `startingSince:1`.

## Which clock and which warning? [read in source code]

- S `no-edit`, C `delivery/registered`, T `stop-no-edit`: exempt **required**
  only at registration revision with the same scanned daemon **record**
  (not a heartbeat check), or matching registered HEAD and clean Git including
  untracked, ignoring submodules. Read once outside SQL, status at most 1 s.
  Missing proof is no exemption. Not the ordinary stop's edit-sensitive tree
  print. Ordinary stop can clear on edit; `--until-start` requires explicit
  start (D `hook_presence/NOTES.md`).
- Raw `readLiveHeader` down + stopped excuses **open only**, not a found
  failure. Skip ensure. Name open subjects and `squeal start` only beside
  other fast speech, never as a standalone reminder or a slow line. Otherwise
  open precedes failure. T `stop-stopped-daemon:65-110`: stale unrequested
  outage tells down first; next silent handoff yields slow block after 0.4 s
  with `squeal run lint --wait`. Keep test then lint order, paths, waited
  time, predecessor counts in `after` order unless running, `lint --changed`
  and last-hold commands with group texts (`run --slow --wait` or
  `run <name> --wait`). S `stop-{text,required,lint}`.
- C `presence/views`, `delivery/{liveness,stop-news,header-daemon}`, T
  `stop-liveness-news`: preserve header age, death/restart advice, late,
  slow or stopped start and rest. Only actionable changes alone speak at
  Stop (including overdue/short handoff and merge start), not recovery alone.
  No paid edited-tool `Not validated` warning at Stop. D `service/hooks/lifecycle.rs`:
  before publication can be starting; overdue refuses. A quiet engine can
  have a heartbeat. Neither quiet nor `Unavailable` proves down or stopped.
  Keep `results are as of revision R`, since time and `start` advice where
  due. Real start wins over told grace; grace is not a running process.
- S `stop`, `stop-decide`, H `stop/fast.rs`, T `stop-retry-bound`: 2 s fast,
  after stale ensure wait at most 1500 ms for fast pending/refinement, not
  lanes or while held. First hold allows overlapping 500 ms for Claude/Codex
  registration/harness/version record before news for open work. With record
  delegate open, otherwise hold now. Antigravity delegates sequentially.
  Active Codex/Antigravity quiet skips ensure, pending wait and news, **not**
  required holds or record grace. Missing quiet skips; ordinary missing main
  registers in turn, speaks registration only for known failures. Active
  Claude can speak. Child never spends main holds or reblocks when active.
- Speaking keeps main turn. Silent end saves pending checks, keyed queued
  retries and undelivered files with keys, R and refinement, handoff iff
  required. Interrupt/guarded end has no handoff. Nudge pending lanes only
  after success with endpoint (100 ms). Three **confirmed** guarded revision misses
  block; charge only if fast owns the required decision. One main hold per
  required block, shared across continuations up to `max(1,maxHolds)`, reset
  on prompt. H `stop/idle.rs`, `../tests/stop/fast.rs`, T `stop-holds`.
- S `stop-slow`, C `slow/stop-wait`, T `stop-required`, H `../tests/stop/slow.rs`:
  no launch. Record first even at cap. Require idle handoff since process
  start minus 2 s, wait up to 3 s. After Git poll every 250 ms, ask each open
  group once in parallel, shared 2 s or remaining budget, no endpoint or no
  time means no send. Cap `slowWaitMs` including sends at 59 min, host 1 h.
  End after 10 s continuously down except live running start (not spawn grace
  or stopped process). Requested stop decides immediately. **Timing gaps:**
  H anchors fast pending and handoff deadlines at entry, TS after ensure and
  setup respectively. TS asks before testing stopped/down and starting the
  down clock; H skips stopped and starts the clock before requests. Compare
  delayed setup, stale socket record and slow replies, not just equal constants.

## Minimal integration and tests [inferred from cited source]

1. D `hook_read/{mod,project}.rs`: opt in only at `Request::observe` with
   `Mode::History(env)` and Stop `Plan::Facts`/`Both`. Use the pinned owner's
   environment for a deliberately historical quiet read, otherwise 114's
   before-engine environment under authorized admission. Add private
   `test_news::Read::recorded_stop() -> Result<RecordedStop<'_>>` alongside
   the snapshot. Retain bounded stored classifications by state index in
   `rows::collect` before phase overrides. In `proof::verify` cross-check
   claimed matches against non-null inventory key and `results::load` local
   whole-file run/outcome witness **before** pending/demotion. D
   `results/{history,inventory,mod}.rs`: digest excludes derived validity;
   withdrawal nulls keys and stales states together. Never substitute a
   shared row. Distinguish genuine stale from conflicting or missing proof
   for a claimed match (including setup/legacy): refuse that decision, not
   a guessed open or pass. Keep `test_news/NOTES.md` limits.
2. Feed `stop_facts::{read,files}` that explicit basis. Today `context/proof`
   demotes history, `files` loses failures and opens every required file,
   `mod` gates full on fresh. Preserve the inspection negative control in D
   `../tests/stop_facts/live.rs:123`. Project recorded open groups, failure
   indices and checkpoint from raw `fullSuite`, plus raw daemon **before**
   `context::status` applies told grace. Compute fast pending from TS
   `state/header:isFastPending`, not `files.fast_pending`'s extra queued bit
   on a same-key retry. Keep queue state for idle. Reuse H `poll` and `Required::hold`
   with a typed recorded alternative to `CurrentFailures` and recorded counts
   before demotion. D `stop_text/{words,required}.rs` needs recorded subjects,
   not a fake Current. No schema or public API change.
3. Reobserve each poll. D `stop_facts/{side,guard}`, `hook_read/guard`,
   `settlement/NOTES.md`: probe sides separately; `Step::recheck` plus
   presence/owner check outside SQL, `step.guard.revalidate(tx)` in immediate
   writer including silent end. Race withdrawal without revision, checkpoint,
   prior view, lint, generation and 133 same-ms turn replacement. No lease
   across sleep or Git. Fast count with delta rides acceptance, otherwise
   immediate. Slow recheck idle, handoff, holds and revision, atomic `TakeHold`
   before output, same-revision news else `stop_text::Decided` fallback.
   Vote only against prior consumer evidence. On lost output expect old
   views and no fast delta charge, but retain an immediate fast or slow charge. Never replay
   an ambiguous mutation. Test the next boundary too.

## Open D15 decisions [inferred]

At identical R, key K and completed checkpoint, change an input while nobody
watches. A stale scanned record or ignored edit can even pass no-edit. The
same ledger now fits two different trees. Preserve the recorded gate, but
only pinned, reconciled, nonquiet Fresh with matching keys, outcomes and
peer/withdrawal checks can assert current files, failures, coverage or justify
current-test denial (D `hook_view/NOTES.md`). Never downgrade failed Fresh
or promote Pending.

C `delivery/header:currentFilesText` still says `current (run on the files as
they are now)` down, omitting only `all`. The probe's S `stop-text` says
`the slow tier ran at revision 3` despite observation at 2. Conversely D
`delivery/render:status` via H `header/registration:known_lines` counts
demoted failures as earlier and can say `Known failures: 0`. Neither is an
honest substitute. Propose explicitly scoped recorded counts, observation revisions
and unverified workspace, distinct from known stale, across registration,
news and fallback. Test install wait with a full completion at R too:
S `text:fullSuiteReason` can both deny and report completion at R.
Compare both streams, exits, remedies, slots and next turn against TS for the matrix above. **Human contract decision needed**
where truthful scope changes meaning or machine bytes. Also unresolved:
unreadable lint (TS open list empty, D recheck refuses), missing witnesses,
ambiguous authority and timing differences affecting actions. No [D15](../spec.md)
waiver, cross-store atomicity or end-to-end parity claim.

## Reproduction [verified by experiment]

Synthetic TS policy probe. From the repository root pipe this block to
`pnpm exec node --import tsx --input-type=module` on Node 22.19.0 and 26.13.0.
No store, engine, waits or harness. Absent registration evidence disables
the no-edit exemption. `fast` here means only the required part, before delegation.

```js
import assert from 'node:assert/strict';
import { DEFAULT_POLICY as p } from './src/core/types/policy.ts';
import { classify } from './src/core/state/derive.ts';
import { stopRequired } from './src/core/state/required.ts';
import { requiredStep, stepReason } from './src/harness/shared/stop-required.ts';
import { withToldStart } from './src/core/presence/views.ts';
const r = stopRequired({...p, slow:{...p.slow,include:['a.ts']},
  stop:{...p.stop,requireSlowSuite:true}});
const c = {consumer:{worktreeId:'w',sessionId:'s',agentId:'main'},
  store:{meta:{get:()=>null}},lint:{policy:()=>null,open:()=>null}};
const testFile = {project:'',path:'a.ts'};
const stop = {state:'down',since:null,stopped:true};
const shown = withToldStart(stop,{startingSince:1},2);
assert.deepEqual(shown,{state:'down',since:null,startingSince:1});
console.log(process.version, shown);
for (const [outcome,key,pending,told] of [['pass','K'],['fail','K'],
  ['fail','K',null,true],['fail','K','queued'],['fail','L','queued'],['fail',null]]) {
  const row = {testFile,key,pending:pending??null};
  const s = {check:{kind:'file',project:'',testPath:'a.ts'},outcome,observedAt:2,
    fingerprint:'A',...classify(outcome,'K',row)};
  const current = outcome==='fail' && s.validity==='current' ? [s] : [];
  for (const daemon of [stop,{state:'down'},{state:'down',startMark:'start'}]) {
    const read = {states:[s],keys:[row],current,header:{revision:3,daemon}};
    for (const untold of [null,()=>told?[s]:[]]) {
      const a = requiredStep(c,r,read,{untold,at:4});
      const expected = key !== 'K' ? (daemon.stopped ? null : 'open')
        : (untold && outcome==='fail' && !told ? 'failing' : null);
      assert.equal(a?.kind??null, expected);
      console.log(outcome,key,pending,told,daemon,untold?'slow':'fast',a?.kind??'-',
        a ? stepReason(a,r,read,{last:false,waitedMs:untold?400:undefined}) : '');
    }
  }
}
```
