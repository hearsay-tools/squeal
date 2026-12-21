# R6 early challenge: stop evidence and history delivery

Source examined: `69fb3ccce3161ca672cd9d8de797b1f2a03d10c4`.
Early challenge only. No verdict, approval or candidate verification.

## Scope and evidence

The parent reported human decision 20370 during this pass: option B only.
A clone process may serve history delivery and cleanup while stopped, with
no validation, and should exit at the last history idle target of 60 seconds
when there are no siblings. This report does not propose option A or a
waiver for JS delivery.

Read 011 C9, 032 D3/D15/D16, `011-core/reviews/0.1.357.md` B1, and R6
reports 366 (`stop-launch`), 368 (`stop-authority`), 374 (`stop-cost`),
377 (`stopped-js`) and 379 (`stop-warning`). Source traces below are at
the examined commit unless explicitly attributed to `squeal--v0.1.812`.
The earlier reports' experiments were not repeated or promoted to evidence
at this commit.

Commands and actual results:

```text
GIT_NO_REPLACE_OBJECTS=1 git rev-parse HEAD
69fb3ccce3161ca672cd9d8de797b1f2a03d10c4
GIT_NO_REPLACE_OBJECTS=1 git status --short
[empty before this report]
GIT_NO_REPLACE_OBJECTS=1 git show squeal--v0.1.812:src/core/presence/views.ts
[read withToldStart and its callers]
GIT_NO_REPLACE_OBJECTS=1 git show squeal--v0.1.812:src/core/delivery/stopped.ts
[read stopHolds and fileOutcome]
```

No dependency installation, build, tests, Squeal status, settings, live
state, provider or CI operation was run. All proposed regression cases below
are **unverified** tests to write, not successful runs. Findings labelled
**proven** establish source ordering or reachability, not an observed race.
Recommendations about new mechanisms are **inferred**.

## 1. Registration and a stop timestamp do not prove completed startup

**Proven, source ordering.** `squeal-daemon/src/journal/mod.rs:88-97`
commits `ledger::register` before loading the ledger/shared/result snapshot
and before `WorktreeEngine::start` (`:98-116`). `sync_shared` can also fail
before `Journal::start` returns. `ledger/mod.rs:25-26` updates
`worktrees.registered_at` on conflict. It records the caller's startup time,
not the time a live observation was published. The row survives an error
after the register transaction.

Smallest counterexample to using `registered_at` as `Down.since`:

1. A consumer is told a start at S.
2. At R >= S the ledger register commits.
3. Snapshot loading or engine construction fails before any loop observation.
4. Stop writes its mark at T >= R, inside the ten-second grace.
5. A history hook reads the row and mark. Treating R as a heartbeat removes
   grace even though the told start never produced a heartbeat.

A successful start and this failed start can leave the same registration
and stop times. Adding `S <= R <= T` cannot distinguish them.

**Proven, source contract.** An Active inventory entry is insufficient too.
`service/registry.rs:287-317` publishes the returned handle as Active.
`service/hooks/lifecycle.rs:12-23` explicitly permits a handle with no
published observation and reports it as starting. Clone Ready, an accepted
D16 intent, a history epoch, a consumer registration, and an Active root
therefore do not independently establish a completed validation-engine
start. D16 expressly separates handoff from watch readiness.

**Proven, source data loss.** `squeal-cli/src/lifecycle/stop.rs:12-18,62-64`
installs the mark after `native::stop` returns, including its `false` Absent
outcome. `lifecycle/marks.rs:84-99` `leave` stores only `at`, `tree` and the
optional `untilStart`. It does not record which registration stopped,
whether there was an Active root, or whether that root ever published an
observation. `lifecycle/native.rs` `stop` also stops following a replaced clone
rather than retiring the successor. A timestamp written on that return
cannot be attributed to the successor.

Consequences:

- A mark newer than S can accompany a failed start. This is precisely why
  0.1.357 B1 cannot be replaced with “any stop ends grace”.
- A prior successful root, its ledger row or a stale stop cannot settle a
  later told start. Worktree identity survives engine replacement.
- Equal millisecond timestamps and clock rollback cannot prove causal
  order. `>=` is the established rule for a real heartbeat; it does not turn
  an unrelated registration or mark into one.
- A sibling's Ready state or heartbeat proves nothing about this root.
  A history-only clone must not end grace just because its listener serves.

**Recommendation, inferred.** Do not reuse `registered_at`, mark time,
`max(registered_at, stop.at)`, or a synthesized “now” as a heartbeat. No
universally sufficient persisted completion fact was found among the
proposed fields. Existing real TS heartbeat evidence remains usable as
it is. Do not remove that path while fixing native evidence.

There is an existing *live* fact worth preserving at its source:
`service/hooks/lifecycle.rs:11-46` calls a published loop observation a
heartbeat, converts its actual observation time, and keeps `obs.ready`
separate. It is not durable after the engine retires. If a repair needs a
new durable fact, record the observed root/registration and actual
publication evidence while the owner still knows them, then bind any
stop-completion use to that exact retirement. That requires an explicit
implementation brief and review. A successful Unregister fence alone proves
retirement, not that an observation ever existed. Do not require a completed
test or full discovery merely to prove this liveness fact.

## 2. Publishing TS heartbeat columns has more effects than ending grace

**Proven, source consumers.** `hook_presence/legacy.rs:33-61` reads the
stored beat; a non-null socket and interval can make it Fresh.
`hook_presence/mod.rs:95-110` gives Fresh precedence and otherwise lets a
beat newer than an ordinary mark make that mark Open. A held stop is not
voided by a beat, but a fresh live projection can still change its display.
`hook_presence/history.rs:119-136` refuses a Fresh history read and passes
the beat into `Down.since` once down.

The stable `worktrees` repository and presence readers consume these same
columns. Its test-file repository also uses heartbeat recency to identify
active worktree observations (`src/core/store/repos/test-files.ts:162`).
These are shared stored facts, not private header hints.

**Recommendation, inferred.** A real heartbeat publisher is a separate
lifecycle change. It must publish actual engine observations, keep the
correct root, owner and time, and retire socket/interval state without
losing the final actual beat. A history-only process has no such beat to
publish. Never refresh it from a history read, bind, Ping, stopped notice
or idle cleanup. That could hide a held stop, reopen an ordinary one or
cause mixed readers to treat a root as live. Writing only a late beat after
the stop can reopen an ordinary mark even with no socket.

The narrower alternative is a private completion fact consumed only to end
told grace, with raw stop policy and public `since` semantics unchanged.
That is a recommendation for design, not approval of a stored encoding or
proof that a new fact is required in every possible implementation.

## 3. Option B must reach JS history and recover after exit

**Proven, source reachability.** The current stopped bind bypass remains in
`hook/provider.rs:45-50`: it registers whenever no engine is present.
Replacing it with null or a registration-free answer alone loses delivery:

- `rust/shims/client/index.mjs` `prepare` calls `engine(pins)` before I/O;
  `protocol.mjs` requires a 32-digit engine registration.
- Tag 9 enters `service/hooks.rs:233` `event_encoded`, which resolves
  `Registry::active` and refuses a History slot.
- Tag 10 Open supplies no Settings; inactive Open needs those Settings
  (`service/hooks/lifecycle.rs:159`).
- Checked Open and native admission have Settings but their decoders admit
  only the three shell harnesses (`socket/open.rs:74-83` and
  `socket/native/mod.rs` `valid_for`).
- The installed OpenCode entry resolves bind only at plugin load
  (`squeal-cli/src/update/harness.rs` `entry`). A null result returns `{}`.
  `opencode/session.mjs` caches a client built from that binding. A stopped
  or replaced registration cannot recover merely because the clone restarts.

Thus an allowed history process, without a JS route, still suppresses owed
JS news. Decision 20370 does not authorize that result.

**Recommendation, inferred.** Give JS a real history admission path with
explicit validated Settings, literal root and matching clone/server/history
epoch. Keep consumer generation distinct from engine registration. Reuse
the existing history authority and lifecycle exclusion rather than an
unchecked fallback from arbitrary stale tag-9 requests. The change is to
private clone control, not D3's frozen runner-host framing/methods. D15's
observable acceptance, lifecycle and delivery contracts still apply.

Acceptance and recovery constraints:

1. **Binding is not delivery.** `hook bind` exits before the host accepts an
   answer. Never clear registration debt, liveness or owed news there.
   Pi votes after its synchronous acceptance callback; OpenCode's accepted
   answer semantics are in `opencode/session.mjs` `ask`. Preserve each
   host's existing acceptance boundary, including timely rejection.
2. **No ambiguous replay.** Reports, votes and continuations belong to one
   exact server/history epoch and generation. After timeout or EOF do not
   resend the old request or vote to a new clone. At a later legitimate
   event, reacquire current binding, resolve the durable consumer under
   exclusion, and project outstanding debt afresh. A lost vote after display
   can repeat unconfirmed text; it cannot justify silently paying the debt.
3. **Stop with an active client.** Retiring an engine invalidates its report
   authority, not the consumer's right to later history. The same Pi or
   OpenCode instance must deliver the stopped notice and saved failure on
   its next event without Register or validation. After explicit start,
   recover to the new engine without adopting another instance's generation.
4. **End and unbind.** End only a verified exact generation. A null or stale
   generation must not end a successor. An already-open consumer must still
   end while stopped, including after history-process expiry. Closing a
   binding or plugin is not proof its saved news was heard.
5. **Explicit settings.** History does not bypass opt-in, changed policy,
   root/environment validation or settings conflict. Do not manufacture an
   engine solely to obtain settings or a receipt route.

## 4. The 60-second exit must preserve debt and siblings

**Proven, source timing.** Two existing idle periods compose:
`service/registry/history.rs:137-160` reaps a History slot after `EMPTY`,
then `service/supervise.rs:48-51` starts another `EMPTY` period when the map
is empty. That explains why “both constants are 60” is insufficient for the
new last-history-idle target. Report 374 independently measured about
120 seconds on its earlier tree; that measurement was not repeated here.

**Recommendation, inferred.** End the rootless clone after the last history
idle deadline and its retirement fences, without buying a second minute.
Keep sibling roots and newly admitted history slots alive. Serialize the
empty decision with admission. `Book::retire` then `fence`, outside map
locks, is the existing shutdown pattern. Accepted writes must settle before
writer/lifetime release; a failed fence is not successful cleanup.

An unaccepted report must leave durable debt. Persisted delivery marks from
a committed positive vote must survive restart. Do not carry in-memory
ReportIds into the next process or “flush” them as accepted at idle exit.
A durable owed failure alone must not keep an otherwise idle clone alive
forever: the next hook can start an allowed history owner and deliver it.
History alone must produce no revision, listing, run, engine observation or
heartbeat for the stopped root. A live sibling may continue its own work.

## Smallest distinguishing tests for the repair briefs

These are **unverified** proposed cases. Use deterministic cuts or clocks;
keep the actual ten-second grace, hook deadline and 60-second idle target.

| Case | Required distinction |
| --- | --- |
| Ledger register committed, fail before first observation, then either stop | Told-start grace remains; no fabricated beat. |
| Healthy engine publishes after told start, then ordinary/held stop inside grace | Next hook names the stop and remedy once; owed failure header does too. |
| Active handle with no observation, then stop | Same negative as failed start, despite Active inventory. |
| Old root success, replacement fails; old/new stops share a millisecond | Old evidence cannot settle the replacement; preserve real-heartbeat equality behavior separately. |
| Stop on Absent, stale stop before new spawn, and mark replaced during read | No stop timestamp alone ends current start; stop policy and inode comparison remain intact. |
| Live sibling, target only History | Target stays down/stopped, sibling remains validating; no target heartbeat or validation. |
| TS heartbeat columns with socket cleared versus live; ordinary and held marks | Mixed TS/Rust readers preserve actual beat semantics; history operations change no beat. |
| Installed Pi/OpenCode entry while held, existing consumer and new consumer | Registration/stopped header and owed failure available, no engine registration or run. |
| Host rejects answer; host accepts but vote is lost; vote commits but reply is lost | Rejected/unconfirmed debt survives; committed debt is not repeated after restart. |
| Client open at stop, idle exit, next event in same instance, then explicit start | History delivery and engine recovery both work, especially OpenCode. |
| History binding replaced between prepare and vote; second generation ends/unbinds | Old vote/end cannot clear successor debt; no takeover on retry. |
| Last history idle, positive vote writing at the cut, sibling/new slot races | Fence accepted work; exit at target without second idle period; keep sibling/new work. |
| Restart with never-voted owed failure, and with already-committed notice | First remains owed; second stays paid; old receipt tokens are refused. |
| No opt-in, changed Settings, missing/unsafe stop mark | Preserve existing validation and refusal rules; history route is no shortcut. |

## Dispatch recommendation

Separate the startup-evidence repair from history-only routing/exit.
The former needs a fact recorded where engine publication is known, or a
narrower justified use of existing evidence, while retaining failed-start
grace. The latter must include installed JS resolvers and their private
client/daemon path, lifecycle pins, settlement and OpenCode recovery.
Neither can be closed by a shell-only stopped-header test. Final review
must independently check the eventual implementation and its exact commit.
