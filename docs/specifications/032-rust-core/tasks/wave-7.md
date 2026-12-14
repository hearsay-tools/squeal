# Wave 7: native hooks and in-process adapters

Use /worker for your numbered slice unless specified. Read 032 D1–3, D8–9,
D11–15, ADR 0006, board carry, `quality/2026-12-4.md`, surveys
`research/wave-7-{shell,delivery,shims}.md` relevant to your slice and
`reviews/wave-6-r3.md`. E = `rust/crates/squeal-engine`, D =
`rust/crates/squeal-daemon`, H = new `rust/crates/squeal-hooks`. Read D
`src/{scratch,socket,service}/NOTES.md`. Treat paths in the surveys and quality
scan as pointers for your seam. 79–85 start together. Keep ownership disjoint.

## Checks for all implementation rows

- `export GIT_NO_REPLACE_OBJECTS=1`. Test first. Small focused checks only:
  from `rust/`, pinned `~/.cargo/bin/cargo`, fmt, relevant test and clippy
  targets `-- -D warnings`, `--locked -j 2` for builds/tests. Squeal skill and
  affected status on changed paths before finish. Rust is not in the TS test
  suite. For JS/TS changes use `pnpm install --frozen-lockfile`, lint,
  typecheck and targeted tests. Real Node checks on 22.19.0 and 26.13.0,
  set `SQUEAL_NODE` and `SQUEAL_PEER_NODE` in both orders where applicable.
  Long jobs via Squawk. Heavy work only on boat.dev. No local full suite,
  pushes, delegation, plugin builds or board edits. Commit and report exact
  evidence, failures, limits, decisions, changed types and next calls.
- Only explicitly initialized, disposable scratch clones, synthetic inputs.
  No live TS databases, release, migration, installer, public launch or
  changes in `src/` or `plugins/`. Follow scratch rules including child-only
  git umask. No fallback to a live path. No unbounded git argv, global cwd,
  env or version assumptions. Keep u32 path ids and metadata digests. No
  transaction or map lock over external waits. No logs of raw input. Record
  D15 differences with both observations, reason and invariant tests. No
  masking, new KNOWN or loosened tests. Launcher comparisons (`@hooks`,
  `@worktrees`, `@scheduler`, `@ff`) need Wave 10. The shipping benchmark
  would test only TypeScript. Here prove the private paths directly.

## Plan under challenge

One native `squeal` hook entry, not a Node bridge. Explicit private fixture
context binds the anchor clone, registered root and supplied session inputs.
The configured `squeal-dev` ensure and registration seam precedes consumer
writes where no writer exists. An existing engine need not be ready to owe
registration text. Do not equate ensure or registration with validation.
Retain separate session roots through cwd changes. No public `start` (032-57).
Treat harness command/skill paths as explicit installation facts, not an
invitation to install. Pi and OpenCode speak the same private protocol on
the clone socket. No DB or graph in JS. They own callback sequencing and
cancellation. Long waits use bounded polls, not one socket lane per session.

H owns event decoding, decisions and formatters. D owns scratch reads,
consumer storage, prepared effects, wait dispatch and the socket. Native
clients may read short read-only scratch snapshots for fast paths. No client
writes. D alone commits. Session identity includes worktree, session, agent,
and a new consumer generation on replacement, not just millisecond time.
Pin server and engine registration through every wait and recheck after
projection. Prepare under a bounded consumer reservation. Commit registration
and prior immediate effects separately from held news. A successful stream
write or host acceptance votes for that exact prepared report; expiry,
disconnect before verdict or a negative vote leaves held news owed. Never
replay a mutation after ambiguous reply. Fence acknowledgments against
successors and changed prior views, never swallow newer news. A crash after
output may repeat news as in TS. No new schema or key input. Use existing
encodings. Distinguish stale evidence from current with a fresh engine view,
verified keys, outcomes and withdrawals, even without a numbered revision.

## 032-79 Bounded projection

Q1. Start D `src/registration/drive.rs`. Own D registration projection and
response types (not `handle.rs` request limits), `src/service/output.rs`,
E `src/assembly/status.rs` and currentness helpers in `src/keying/index.rs`,
related tests. Project borrowed rows to bounded counts without copying known
states or listing proofs. Keep full engine status for callers that need it.
Prove Q1 limits, bytes, mixed failures, quiet, compact fast path, final peer
check and registration race. No hook logic. Coordinate shared exports separately.

## 032-80 Settings and request limits

Q4–5. Start with D `tests/socket.rs`. Own D `src/socket/`,
`src/service/inputs.rs`, its equality callers, `src/registration/handle.rs`
request limits and focused tests. One literal `Settings` equality, one
selection limit check, separate wire and deadline caps. Preserve rejection
of malformed paths, exact setting joins and spelling mismatch. Prove 0,
limit and +1 through both paths. No new protocol or hook routing yet.

## 032-81 Cold discovery under peer growth

Q2. Start E `tests/peer/admission.rs`. Own E `tests/peer/`,
`src/assembly/{scan,learn,drive}.rs`, `src/keying/observed.rs` and directly
necessary cold discovery internals (not Q1 files). Deterministic regression
first: compare no growth with distinct unrelated growth between closure
calls. Count discarded scans, first publish, ack, asks and grants separately.
Only on reproduced loss, fix using a proven complete selected project set.
Preserve the full observation union, unknown, mixed and relevant growth
fences, later config switches and 032-74 FIFO. No timing claims. Record
counts and whether reproduced in E notes. No broad scheduler rewrite.

## 032-82 Idle journal

Q7. Start D `tests/journal/recovery.rs`. Own D journal, writer and their
tests only. Identify no-op versus changed passes in a controlled test, not
by assuming which jobs the smoke ran. Avoid an immediate SQLite write lock
for proven `!revoke` passes using a deferred read transaction on the ordered
writer if safe. Never skip cursor validation, peer refresh, exact ack, FIFO
or a required withdrawal. Prove with a separate reserved writer on scratch,
stale cursor, unnumbered change and relevant peer growth. Document what the
commit counter still counts. If unsafe, keep the tests and explain why.

## 032-83 Hook exchange

Start H at `src/lib.rs` with typed requests, normalized events/traits and
answers documented against the three surveys. Own H manifest, exchange,
codec and tests plus `rust/Cargo.lock` and D manifest (add H dependency,
Q6 remove unused direct wire edge if verified). Use `squeal-json` D9 and
existing crates. No transport, shell parser, decision code or SQL. Design
one compact versioned payload for D `Request::Hook {root, registration,
...}` with session/agent id, harness, explicit process, command/skill facts,
entry and inputs, prepare, exact verdict, bounded wait progression and
cancellation. Include optional opaque tokens for pinned continuations, distinguish
silence from miss, preserve UTF-16. Never accept arbitrary database paths,
SQL, caller claims of validation or rendered decisions. Prove strict round trips,
malformed/oversize rejection, every event family and distinct host answer.
Document wire examples for JS and Rust signatures for D. Check D builds with
and without `daemon-allocator`. Subsequent modules extend H after integration.

## 032-84 Shell oracle

Start from `test/harness/{bundles,codex/turns,antigravity/output}.test.ts`
and the 032-76 map. Own `test/contracts/hooks-shell/` only. Produce an
executable TypeScript drift test and committed portable golden cases against
real 0.1.811 handler, input, output and trait functions for the three shells.
Pin deterministic shared decisions where needed; record their requested
arguments separately from stdout, stderr, exit and their receipt. Include
malformed/silent, fork, subagent, edited, deny, stop/continuation, waiter,
non-ASCII truncation and caps. Do not fake the side being compared. No
shipping launcher or live daemon. State which cases still need a native
process proof. Document the generator and exact schema for the H adapter.

## 032-85 Early challenge

Use /researcher. Own `research/wave-7-challenge.md` only. Challenge this
plan and survey assumptions against `9bc523f3db`, D14–15 and TS tests. Find
the smallest counterexamples and exact checks: interrupted verdicts, simultaneous
consumers, replaced server/registration, stop and wait races, scratch layout,
fast-path reads, pre-start owed registration and code/lint evidence. Separate
contract risks from incidental prose and launcher-only work. Read-only source
analysis, no tests or probes. No verdict. Commit that file only. The final
review will be independent.

## Wave 7b: adapter and state primitives

Use /worker. Common checks at top still apply. Read H `NOTES.md`,
`src/lib.rs`, `research/wave-7-challenge.md` and the cited TS source and
tests for your row. Start from the named seam. 86–95 run together. Each
Rust module owns only `src/<name>/`, its NOTES there and `tests/<name>*`
in its crate. Put your `pub mod <name>;` export at the end of `src/lib.rs`
in a separate commit. No manifest changes except 86. Prefer existing
`JsString`, store and policy types. If necessary use a local borrowed
input for a fact another row will supply. No generic rule engine, SQL
strings on wire or mock implementation in production. Leave exact integration
calls and unmet constraints in NOTES. No new public product surface.

### Disposition of 85

- 87, 91 and later assembly: distinct lifecycle-only calls for registration
  before ensure and end without launch. On proven absence only, a short-lived
  in-process clone writer with the same lifetime guard, private socketpair,
  no public Ready, engine or detached process. Recheck under the guard, close
  writer before release, release before ensure. Empty scratch DB is not a
  prior usable store. Only a durable consumer generation may survive, never
  a receipt. Existing daemon serves lifecycle without engine readiness.
- 87, 89 and later receipts: patch just one consumer slot in the latest
  row. Commit the exact shown snapshot, not an updated view. Match generation,
  prior mark and registration. Retire under a submission gate, fencing all
  three writers. EOF does nothing. Submitted work may complete on lost reply.
  Test same-ms replacement, independent consumers, changed keys, reverse and
  dropped votes. Never replay a mutation on ambiguous reply.
- 88, 90, 93–95 and assembly: require fresh proof for current claims.
  Enforce original budget, handoff and turn identity on waiting Stop; no
  reservation across a waiting call. A new prompt invalidates an old idle
  wait. Distinguish handoff, slow hold and waiter. Stop news, late messages,
  code and lint effects obey TS admission and ordering. Exercise seeded side
  stores now; their producers come in Wave 9. Lost denial of a current test
  differs from lost edit peek. Use challenge checks again at process proof.
- 86, 92 and later host rows: receipt follows stream callback or timely host
  acceptance, not model display. Pi suppresses a repeated handed registration
  in that worker. Disposal and cancellation affect that instance only.
  Scratch context and root routing stay outside live TS directories.

## 032-86 Native shell adapters

Start H `shell` from `test/contracts/hooks-shell/README.md`. Port C/X/A
runtime parsers, entry guards, typed event normalization, root effects via
an injected port, output, caps, skills, receipt and exit semantics. Provide
production functions for the later CLI; compare all 114 cases (actual ordered
calls, bytes, traits, receipts) via injected decisions and virtual roots.
Keep test-only tracing out of production decisions. No OS driver yet. Own
H module, H manifest and lock. Add `squeal-keys` for identity/hash if needed;
coordinate any other dependencies. Do not edit the oracle to fit the port.

## 032-87 Consumers and lifecycle

Start D `consumers` with `src/core/store/repos/consumers.ts`,
`src/core/delivery/{register,registered,registration-owed,slots,session-rows}`.
Implement the **transaction-local** consumer lifecycle, not engine launch,
root discovery or transport. Own consumer keys and generations (fresh g +
128 bits, scratch meta only), typed per-slot read/patch helpers for later
turns and news with exact conditional checks, register/seed pass and
nonpass views, registration evidence and owed primer, compact/reload,
resume, end and sweep. Preserve unrelated slots, linked worktrees and TS
stored encodings. Accept explicit facts for live registration and cleanup.
Prove 85 §1 and concurrent consumers §2 at SQL boundary, stale acknowledgments,
same-ms re-register, expiry/park and registration owed. Document exact API
for view, turn, lifecycle and expiry integration. No schema, code/lint or
writer changes. Execute in disposable scratch via D `writer`.

## 032-88 Test delivery delta and formatting

Start H `news` with `src/core/delivery/{delta,format,failure-groups,collapse,
attribution,provenance}.ts`. Port test transition selection, ordering,
peek, recovery, changed fingerprint, validity and provenance, grouping and
rendering including command advice. Use data inputs, not SQL. Preserve
D14 fingerprints and UTF-16. Return exact view updates separately from
formatted lines. Feed registration and other news as explicit facts, not
inferred from a transition id. Check 85 §2, `test/delivery/` and `test/state/`
with two consumers across pass, failure A, repeat, failure B, unknown, pass,
retirement, skips and lost peek. Add TS drift vectors using production
functions at `test/contracts/hooks-news/` with ordered bytes and effects.
No side-store or registration formatter.

## 032-89 Code and lint surfaces

Start D `surfaces` from `src/core/delivery/code-deliver.ts`,
`src/core/lint/surface/deliver.ts`, `src/harness/shared/stop-{code,lint}.ts`.
Own scratch side-store consumer evidence, seed, cleanup, delta rendering,
blocking decisions and conditional acknowledgment. Reuse D writer/snapshot,
never a transaction across another store or wait. Supply a prepared typed
patch and exact prior mark to higher layers. Keep SQL schema unchanged.
Prove challenge §3 last row, including sixth lint failure, reverse and
late votes, clean summary and changed threshold, Stop admission, sibling
isolation and failures independently on seeded scratch stores. Match TS
output using concrete fixtures. No production of complexity or lint runs.

## 032-90 Pre-tool decisions

Start H `before` with `src/harness/shared/{before-tool,deny,test-command*,traits}.ts`.
Implement tool and command recognition, resolution and decision with explicit
policy, closure and state facts. No SQL or I/O, no shell execution. Carry
complete selection, omissions and live matching including cwd. Reuse H traits.
Return separate action for immediate once-only test-denial slot vs held
regression peek; 88 owns rendering the test delta. Provide actual reason
formatting. Check grammar and controls against production TS (own
`test/contracts/hooks-before/` vectors). Cover 85 lost denial, live failure,
unrefined, stale/partial, missing check, policy and continuation rules plus
`test/harness/{pre-tool-use,test-command-deny,codex/test-command-deny}`.

## 032-91 Clone transport

Start D `src/socket/message.rs`. Own D `src/socket/`, `tests/socket*`,
exhaustive matches elsewhere only (separate commit, refuse unsupported until
assembly). Add H `NOTES.md` variants: tag 9 Hook `[root,registration,payload]`,
10 HookLifecycle `[root,payload]`, each in existing params position. Strict
codec both ways, deadline and pin checks. No waits in desk. Include a scoped
one-operation lifecycle-only socketpair helper for a caller already holding
exclusive lifetime (no advertised endpoint or Ready). Reuse framing, never
allow a claim or vote over that helper. Verify pins, exhausted lanes, bad
forms, EOF, ordinary cancellation and lifecycle rejection of engine actions.
No service business logic, no launch changes. Document bytes for 92.

## 032-92 JS socket client

Start `rust/shims/client/` from D `src/socket/{NOTES.md,message.rs}` and
H NOTES. Own ESM source, node:test and NOTES there only. Supply one thin
client to Pi and OpenCode, no dependencies, SQLite, graph, Node subprocess,
launch, ambient lookup or policy. Inject trusted scratch endpoint, root,
version, clone, pinned server, registration and explicit host facts. Use
`node:net` Unix framing (Bun-capable), 91 tags and params. Verify credentials
of endpoint by private layout/mode and greeting, bound bytes, exact replies,
absolute deadlines and polls; abort/unref background work. Never reconnect
and replay a mutation. Separate lifecycle, prepared answer and timely vote,
miss vs null, no leak between consumers. Test split/coalesced, malformed,
wrong server/version, EOF, cancellation, lost verdict and concurrent calls
with disposable sockets on both Node versions. Real daemon proof later.

## 032-93 Registration, primer and contextual lines

Start H `header` from `src/harness/shared/{primer,primer-forms,text}.ts`
and `src/core/delivery/{header,header-daemon,liveness,late,late-format,
late-timings,stop-news}.ts`. Port registration and primer choice, liveness,
holds, late/caught-up and stop news admission with explicit facts. No SQL,
filesystem, consumer mutations or test/side-store delta. Supply text and
requested marks for the assembly. Own production TS drift vectors under
`test/contracts/hooks-header/`. Check startup/resume/compact/reload,
registration down/starting, uncovered warnings, distinct skills/commands,
first late, repeat silence and caught up, blocked holds, quiet and stale
views. Preserve advice and ordering, not just headings.

## 032-94 Stop and wait policy

Start H `stop` from `src/harness/shared/{stop*,no-edit}.ts`,
`src/core/{slow/stop-wait,state/required,delivery/turn}.ts`. Own pure fast
and waiting Stop, end-turn, idle-wake eligibility and hold rules. Given
explicit clocks, policies, turn, handoff, group, failure, daemon and pending
facts, return next action, deadlines, request/hold/turn effects and remedies;
no polling thread, SQL or calling a runner. Keep quiet and subagent traits,
three retries, required vs requested stop, matching recorded or sequential
handoff, latest untold failure vs saved waiter key. Test challenge §3 races
and `test/harness/stop-*` controls with deterministic clocks. Show short
polls release service lanes and bound total by original entry budget in the
state machine. Document all required facts for D. No delivery formatter.

## 032-95 Receipt and continuation authority

Start D `receipts` at `src/writer/mod.rs:Writer::submit`. Own bounded
in-memory reservations and one-shot report and wait tokens for assembly.
Use H identity types, typed generic held effects and poll state. Pin server,
root, registration, consumer generation, harness, session, agent and turn
when applicable. No stale takeover, even same timestamp. Serialize only
short decisions and nonblocking enqueue, not polling or external waits.
Fence retirement against late submissions for **all** writers, including
when reply lost. Pending reports exclude competing preparation for that
consumer, not fast/slow Stop synchronization. Handle expiry, cancellation,
negative vote, duplicates and disconnect (ordinary EOF not cancellation).
Check 85 §2 with barriers, competing consumers and real scratch writer,
including after accepted ticket loss. No service wiring or consumer SQL.

## Wave 7c: callers and durable evidence

Use /worker. Common checks and 85 dispositions above apply throughout.
Read the relevant `NOTES.md` under D `src/{consumers,receipts,surfaces}`,
H root and `src/{shell,header,news,before,stop}`, `rust/shims/client` and
`research/wave-7-challenge.md`. Own only your named modules, their NOTES
and focused tests of the same name. Export new D modules at the end of
`src/lib.rs` in a separate commit. No manifest/lock edits. No changes in
other rows' modules. For independent seams, name exact API calls and prove
with production types and disposable inputs. Real service binding and process
proof follow in 7d. Send incompatibilities to coordinator early.

## 032-96 Continuation and Pi handover wire

Start D `src/socket/message/response.rs`. Fix the conflict between 91
(Poll requires the same Pending ID) and 95 (`defer` rotates it). Require a
fresh ID on Pending after Poll, keep exact verdict/cancel matching and
original deadline. Test a real multi-poll socket conversation with 95 and
JS consuming new IDs, rejecting reuse and cancelling the latest. Own H
exchange/codec, D socket, `rust/shims/client` and their tests. Extend private
v1 with an optional Pi-only handed generation on prepare and explicit
registration included/cleared evidence on answer (see `pi/handed.ts` and
97). No inference from text/report IDs. Use additive variants or methods
to avoid touching existing constructors and other modules. Strict arity,
harness, generation, mixed news, unchanged other host tuples. JS API:
`prepare(event,{...,handed:g|null})` and answer `.registration` = `"included"`,
`"cleared"` or null. No TS protocol changes. Document exact calls for D.

## 032-97 Pi host shim

Start `rust/shims/pi/` from Pi `extension.ts`, `handed.ts` and 78. Own
ESM host callbacks, tests and NOTES there only. Use `../client/index.mjs`;
accept an explicit trusted binding resolver per session and cwd (scratch,
not ambient discovery). Separate lifecycle open before start prepare; call
`prepare` with `handed` and consume `registration` per 96. Remember only
accepted headers on that instance, forget after confirmed clearance. Preserve
primer, boundary batching, cancellation/rearm, timely acceptance before
vote, settle/continued/miss distinctions and instance disposal. No bridge,
subprocess, SQLite, graph, launch or policy. Test actual callback order,
parallel sessions, mixed news, stalled clear, lost vote, reload, abort,
shutdown and process exit against the production TS examples using node:test
on both Nodes. Test doubles at host/client edges only. Pin the real client
integration as far as the baseline allows; real daemon later.

## 032-98 OpenCode host shim

Start `rust/shims/opencode/` from O `plugin.ts`, `turns.ts` and 78. Own
ESM callback assembly, tests and NOTES there only. Use `../client/index.mjs`
with explicit trusted bindings for this directory, bin and consumer. No
Node subprocess, SQLite, graph, launch or policy. Match current host API,
lookup budgets, identity, coalescing, held news, arrival and echo order,
primer, denial, continuation and wake deadlines, aborts, cancellation/rearm,
child end and disposal without ending another instance. Vote on timely host
acceptance, not model display. Test using actual shim callbacks and production
client against synthetic hosts/socket as appropriate, including overtaken
Stop, disposal fallback and two independent consumers. Run node:test on both
Nodes and smoke in Bun. No change to shipping imports. Document assembly.

## 032-99 Private shell root routing

Start D `session_roots` at H `shell/roots.rs`. Implement `Roots` using
an explicit private 0700 session directory separate from every store, the
entry cwd, harness, and a bounded allowlist of canonical registered roots
and their `Scratch` anchors. Prove common dir/backlinks, revalidate each
read, store and forget session and child keys durably and atomically across
invocations without lost sibling updates. No raw session filenames or link
following. Keep root selection separate from a fast gate matching 76 for
C/X/A including cwd byte cutoff and project fallback (scratch replaces
live marker), callable before routing. Test linked roots, nested projects,
changed cwd, stale identities, raced writers, unauthorized and malformed
paths and Antigravity controls. Document constructor, lookup and gate API.
No CLI, engine or socket calls.

## 032-100 Native invocation driver

Start D `invocation` at H `shell/NOTES.md`. Implement the actual shell
`Port` and invocation loop with injected `Roots`, lifecycle and connection
provider. Provider resolves validated `Location` to a `Scratch`, server
incarnation and engine registration, and handles open/end/ensure ordering;
next row provides concrete provider. This row owns real pinned D socket
prepare, polls (replace ID on every Pending), cancellation, reply family,
vote and OS stream I/O, explicit clock and process inputs, bounded stdin,
pre-tool interruption and write deadlines. Preserve waiter stderr and exit 2.
No process-wide settings changes or thread left to mutate after timeout.
Test with pipes, fake provider and D socket, silent miss vs answer, lost
reply, delayed stream, stalled peer, callback failure and changed pins. Keep
stdio/exit wrapper suitable for a short-lived CLI process, not daemon use.
No CLI files or root storage. Document exact provider calls for integration.

## 032-101 Live engine evidence and groups

Start D `src/registration/drive.rs` and E `src/assembly/status.rs`. Own D
registration, E assembly and focused tests. Add an internal bounded hook
projection from borrowed rows, not a second full history or a changed status
reply. Need ordered project/path, key/current, phase, actual check identities
and outcomes, run evidence, tier, ownership, readiness/refining, omissions
and closure/rekey facts. Preserve 79 caps before copies. Support comparing
fresh projections after a wait including unnumbered withdrawals and peer
growth. Provide actual required test group requests through E scheduling,
not file promotion, and pending lane nudge. No false acceptance of unknown
or unsupported groups (lint production W9). Check life, quiet, unready,
concurrent refresh, real keyed pass and failure, pending and slow/group
execution under both Node pin orders. Document how assembly obtains and
rechecks evidence. No hook SQL, daemon service or host protocol changes.

## 032-102 Main test snapshot

Start D `test_news` from H `news/NOTES.md`, D `consumers::View`,
`results/write.rs` and `squeal-states`. Implement one transaction-local
reader joining real ordered test states, histories, birth marks, prior view,
keys, provenance, retries and registration edits, yielding `news::Snapshot`
and mapping `news::Patch` back to exact `View` updates. Reuse shared readers
or encodings, no aggregate inference. Take an explicit slice of fresh file
and check proofs (101 comes later); reject torn, withdrawn, pending or
partial evidence for current claims. Provide transactional revalidation for
immediate operations, distinct from acknowledging an old displayed snapshot.
Bound the data and reject overflows, not partial retirements. Verify on
real scratch pass→fail A→B→unknown→pass and removal with two consumers,
peek, view compression, inherited evidence, unnumbered change and accepted
old output with newer result still owed. No receipt or side-store mutation.

## 032-103 Receipt settlement and turn writes

Start D `settlement` with `receipts::Authority`, `consumers::apply` and
`surfaces::Patch`. Own this module plus minimal 95 `receipts` extension to
admit prebuilt side jobs safely. Implement a bounded held bundle (exact
View updates, slot guards, main contact and delivery, independent code and
lint acknowledgments), positive/negative vote handling, silent standalone
commit and immediate guarded main effects for prompt, resume, leaving,
wait record, end, trim, hold and deny. Use 94 and 87 types, explicit turn
advance and pin rechecks; separate immediate actions from held effects.
Give callers APIs for additional transaction-local evidence checks. Never
retry ambiguous submissions, release a busy slot prematurely or hold a lock
over ticket waits. Prove 85 §2, wake rejection, stale prompt/idle ABA, lost
ticket and retirement between stores with actual writers and competing
reports. No service, lifecycle or report rendering.

## 032-104 Lifecycle and offline owner

Start D `lifecycle` at `consumers::open`, `socket::lifecycle_once` and
`launch::ServerGuard`. Implement lifecycle service on a validated scratch
root and ordered writers, including main open, repeat owed, at-stop,
sweep, end, expiry, generation-conditional side seeds and cleanup. Provide
lifecycle exclusion and a callback for assembly to revoke/drain affected
pins across roots before writes, bind authoritative generations after.
Accept explicit registration and policy inputs from 105, never the hook
packet as evidence. Allow live owner or on proven absence only a scoped
one-operation socketpair under exclusive lifetime, no Ready, no engine,
no launch. Zero-byte init is not prior store. Close writers before releasing
guard, release before ensure. Test 85 §1 with stalled ensure, no-launch end,
concurrent join, lost replies, same-ms replacement, linked sweeps and
expiry. No launch, socket, service or SQL module edits. Document how the
client uses this without replay and how the service fences it.

## 032-105 Registration and context facts

Start D `context` at H `header/NOTES.md` and `consumers::Facts`. Reuse
`squeal-states` and policy readers. Provide concrete main transaction reads
and typed registration seed, status/header and contextual facts, including
commit/tier/hold/edit/liveness and late marks and uncovered warnings.
Preserve tell vs contact; return held patches, not writes. Separate checked
process, Git, clock, policy and live metadata inputs from SQL. Include
worktree-aware bounded acquisition of those external facts, with no silent
ambient defaults. Give 104 and delivery assembly exact calls including a
seed-consistent registration header across a lifecycle owner change. Check
actual seeded scratch on startup, compact, reload, no current proof, owed
resume, down warning, hold and late-to-caught-up. No lifecycle, test delta,
side-store or transport edits. Name unavailable producer evidence explicitly. Own a minimal borrowed
Snapshot adapter in `squeal-store/src/read.rs` if needed to reuse the
reader in an already validated D transaction, with focused tests.

## 032-106 Command evidence

Start D `commands` at H `before/NOTES.md`. Use the real root, config,
manifest, runner facts and `WorktreeEnv` to feed recognition and resolution
before SQL. Provide complete matching facts for JS runner commands,
including JS regex and locale-specific lowercasing when needed using verified
session Node outside locks, never a generic Node hook bridge or Node on a
non-JS path. Bound matcher inputs and deadlines. Implement denial evidence
assembly from explicit live rows, outcomes and independently read scratch
states, including omission/refinement, changed configuration and verified
currentness at submission. Return guard for 103's immediate CAS; no slot
mutation. Verify TS vectors on both Nodes, unsupported selections, explicit
pytest, no command evaluation, stale failure and racing withdrawal. No engine,
service, host protocol or client edits.

## Wave 7d: native process, owner and delivery assembly

Use /worker. Common checks at top, 85 dispositions and 7c boundaries apply.
Read the actual NOTES and call sites from your prerequisites; ask early about
missing inputs. Keep the product path executable, not a second pure model.
No holding a DB or registry lock over a wait. No re-resolving a successor
when a call already has a pin. No writes from a client. No registration,
count, ready signal or stale historical snapshot as proof of currentness.

## 032-107 Guarded renewal

Start H exchange and D socket at 96. Own those modules and JS client,
focused tests only. A repeat owed header on a later prompt/tool re-registers
in-turn, preserving primer debt (87), but changes generation. Implement one
explicit success shape for that case on **shims only**, carrying the exact
prior generation and distinct new generation, held header answer and receipt.
Do not treat an unsolicited replacement as a successful Prepare. Require
known old g, eligible direct Prepare, no Pi handed suppression, allowed answer
family, no wait/continuation, no stale absorption across another binding.
Keep ordinary matching strict. Unknown before first pin resolves at entry
only. Callers must validate the result and change pin before using the vote,
never replay an ambiguous write. Test acceptance as well as wrong old g,
same g, wrong event/harness, ordinary mismatch, cross-session vote, changed
local binding and missing receipt. Document server CAS and stale response
constraints. No changes to host callbacks or TS.

## 032-108 Native CLI binding

Start `rust/crates/squeal-cli` at `src/main.rs` before normal stdio locks.
Own CLI entry, private `hook` module and targeted tests. Implement concrete
provider for 100; use 99 for fast gates and retained roots, 104/113/114 for existing
owner or offline lifecycle, 66 for private ensure and 69 for engine join.
Use `squeal hook --scratch <private-fixture-file> <harness> <basename>`.
Fail inert on invalid input. Require a bounded, owner-only, regular no-follow
file with explicit synthetic inputs: allowlisted initialized clone anchors
and worktree settings, private session dir, absolute dev binary, display,
process and environment facts. No secrets in argv, fallback live paths,
shipped launcher, auto-init or Node hook. Never echo that file. Revalidate
each location. Start opens a consumer before ensure if usable, empty scratch
ensures without saying a primer, end never launches. Distinguish resume,
compact, fork and child. No retarget/retry on lost reply. Test actual process
stdio and timeout through a disposable D endpoint; unauthorized paths and
retained roots. Document fixture and smoke calls; full daemon proof follows.

## 032-109 Live service and retirement

Start D `src/service/{mod,registry,supervise}.rs`. Own D service and service tests, implement HookLifecycle live dispatch through 104/105/113/114 and bind one
`Authority<settlement::Held, Continuation>` to each engine. Close admission
before every retirement path, drain and fence **all** submissions before
reuse, quarantine unproven fences. No registry lock over waits. No temporary
second pool. Support synchronized registration, replacement, expiry, sweep,
restored consumer enrollment and fresh lookups. Ensure overlapping lifecycle
operations and previous authorities cannot enroll or write after replacement.
Honor independent server, registration, generation and turn pins through
every wait. Add the narrow engine callback seam for next assembly under
`service/hooks.rs`, not parallel business logic. Wire 116 lock cleanup. Prove real lifecycle over
the socket, retirement after accepted hook submissions, rejection after
unregister, crash, linked-root end, lost replies and shutdown. Tests may use
a typed probe for later prepared effects only. No shell provider changes.

## 032-110 Test and side delivery

Start D `delivery` at 102's scratch test snapshot. Combine production
102/105/89, H header and news with 103's exact held bundle. Own registration
rendering including retained seeds, primer and told slots, repeated debt,
Pi handed suppression and ordinary/Stop/peek/waiter delta projection. Preserve
announcement order including code, lint, warning, commit and late lines,
status and remedies. Distinguish a missing read from silence. Support vote
on an accepted silent Pi suppression. Include actual immutable proof and
prior slots; no chargeable partial or truncated input presented as complete.
Accept explicit paired `Option<test_news::Proof>` and `Option<&context::Fresh>`
plus `&context::External` for 111, not a second adapter. Test scratch at two boundaries with pass, failure change, peer, held
recovery, reverse votes, late, down, stale and mixed news. Require fresh
proof for every current claim including old registration seeds. Document
assembly calls, independent proof cuts and what is checked at submission.
No host callback, lifecycle mutation, transport, Stop loop or engine change.

## 032-111 Pinned decision inputs

Start D `hook_view` at 101's Evidence. Bind actual handle and WorktreeEnv,
root policy and 105 external reads to SQL inputs for 102 and 106 and header. Own evidence adapters, not rendering or final action choice.
Use hook_status for pending inspection, never to claim current. Correlate
fresh engine checks and producer with durable results and verified keys.
Recheck after projection and before submit with explicit transaction-local
guards. Include history, retirement, change/withdrawal without revision,
closure and omissions, group and lane ownership, actual policy, installed
and recorded failures. 115 owns Stop-specific facts. Provide a same-transaction
callback borrowing `test_news::Proof` and `&context::Fresh` together.
Use D14 Node24_21 for new fingerprints, retaining stored evidence. Prove
with a real scratch owner and actual keyed outcomes and pending work, then
withdraw keys, move a peer and replace registration. No service edits or
freshness from an epoch alone. Provide explicit APIs to downstream delivery,
before and Stop drivers. Keep command matching outside SQL. If 101 lacks data, own minimal D registration evidence extension only,
not service, policy or consumer changes. No status JSON
roundtrip where shared typed access exists.

## 032-112 Bind host renewals

Start `rust/shims/pi/delivery.mjs` and `rust/shims/opencode/session.mjs`.
Own those host modules and focused tests, no client edits. Wire 107's
synchronous `renew` CAS, rejecting retired, superseded or unbound recipients.
Check structured `renewedFrom` replies and update local generation only
for a live prior. No loss of timely output after the CAS changes the local
pin. Ensure ordinary delayed replies cannot overwrite it. No adoption by
unknown disposal, no replay after ambiguity. Real client and disposable
socket: cover Pi run and mixed boundary, OC prompt/after, two concurrent
updates, stalled receipt, renewed end, replacement before reply, lost vote,
Pi already-handed and observed durable clear. Preserve 98 wake races and
97 receipt ordering. Both Node versions plus OpenCode on Bun. Actual daemon
binding in subsequent process proof.

## 032-113 Session settings before ensure

Before a native start, a live clone may have no engine for this root. It
cannot guess the WorktreeEnv for 105. Own D socket and lifecycle/client.rs
plus reexport, tests. Add a private outer `Request::HookOpen { settings,
hook }` tag 11 for native open only, same H Lifecycle codec and reply,
reusing exact Register settings, validation, bounds and scratch routing.
Never send settings in H or on JS calls. Keep existing open/end for callers
without settings. Add `lifecycle::open_with` like `call` taking `&Settings`
instead of root, sending once to the live owner or running existing offline
callback with root, no retry. Return live server pin as well as result to
prevent accidental transfer after ensure (offline has none). End unchanged.
Prove literal identity, wrong action, oversize, wrong root, lost reply and
both transports. Update D service/mod.rs only to refuse this new variant
alongside other hooks before 109, no business logic. No other owners.

## 032-114 Common registration adapter

Start D `hook_registration` at 104 Seed and 105 External. Own shared
production lifecycle handler used by offline 108 and live 109; test it with
real scratch. Take `&lifecycle::Owner`, `&mut impl Fence`, root, H lifecycle
and deadline. End requires no other evidence. For open use the explicit
scratch, WorktreeEnv, presence, trusted time and Process lookup. Supply
side enablement, limits and non-recording runners from actual per-root
policy. Expose same adapter for repeat and at-stop. Prove historical
registration, primer, authority switch, closure, simultaneous session roots,
exact debt and both retained lines. Use D14 VT. No service, transport or
CLI edits. Expose a helper deriving WorktreeEnv from Settings and explicit
validated registration temp; without engine use a distinct private temporary
directory per attempt outside scratch and repository (never ambient /tmp
inputs), clean it. No Node or Git subprocess in start. Document required
caller validation and presence, no fresh inference from settings.

## 032-115 Stop facts

Start D `stop_facts` at H `stop/NOTES.md`, 105 status, 89 side reads, 87
consumer slots. Own projection into H View, Required, FastRead, end_turn,
idle and slow evidence; not the decision loop, service or output. Take
explicit 101 Evidence, `&context::External`, `&context::Status`, captured
consumer and turn, required policy, file and side facts. Verify exact
waiting record, known vs untold under stored fingerprints, group ownership,
refinement, failures beyond shown five, complexity, codeSeenUpTo, checkpoint,
registration gaps, holds and no-edit including actual bounded clean Git probe
outside SQL. Preserve order and unknowns. Read side stores independently,
recheck before decision. Return transaction-local checks for immediate
updates and named caller obligations. Prove challenge §3 with scratch and
changed priors, same-ms switch, never current from pending inspection.
No policy guesses. Keep side producers and actual lint requests for Wave 9.

## 032-116 Claude waiter ownership

Start at `test/harness/waiter-lock.test.ts` and corresponding TS code. Own
D `waiter_lock`, tests and NOTES. Implement real per-consumer mutual
exclusion for competing shell processes across registration grace, wait,
process exit, startup sweep, explicit end and expiry. Use validated private
paths outside the scratch namespace, no live locks or ambient worktree
state. Avoid stale-inode split on cleanup and protect a held waiter across
registration. Expose acquisition to native caller and safe cleanup to 109
including offline end. Test races in real processes with barriers and two
roots, missing prior store, stale holder and untrusted paths. Document the
exact grace ownership (caller vs driver) and which authority enforces one
idle continuation. No service, invocation, lifecycle or CLI edits.

### 108 and 109 integration notes

- 113: `lifecycle::open_with(&scratch, &settings, hook, deadline, forget,
  offline)` returns `io::Result<(Option<socket::Pong>, Result<LifecycleReply,
  socket::Refusal>)>`. Compare live incarnation with ensure before using
  success. `Request::HookOpen { settings, hook }` uses settings.root, only
  native. Existing engine requires identical settings. No-engine open is
  not engine admission. End via `call`. No replay.
- 116: `waiter_lock::acquire(&scratch, &key)` before Claude registration
  grace in Provider::connect, None silent. Keep guard on provider until exit.
  Charge 10 s grace to original entry, resolve first durable generation
  before Prepare by short snapshots, no SQL over sleep, never rebind. Drop
  leaves free. Use `&mut waiter_lock::Offline(&scratch)` as offline fence.
  `waiter_lock::state(&scratch, &key)` only Free proves Cleanup.free_lock.
  `waiter_lock::departed(&scratch, pins)` for live end/expiry, not startup.
- 114: `hook_registration::handle(&owner, &mut fence, &root, &hook, at_ms,
  Some(Inputs { scratch: &scratch, env: &env, presence }), deadline)`;
  use None for end, `context::forget` for cleanup. Use 114's `environment`
  with settings and the actual registration temp or `before_engine` with
  its scoped worktree temp for an unregistered root. Use `Presence::down`
  only on proven absence. `hook_registration::open` takes the owner's
  Repeat or AtStop with checked harness/process and trusted inputs.

## Wave 7e: shared driver inputs and challenge

Common checks at the top. Read `research/wave-7-challenge.md`. Each row
owns only its named area, focused tests and associated NOTES. These rows
precede driver dispatch. Test the smallest failure first, request approval
before crossing into a sibling seam, report the interface early.

## 032-122 One observation for drivers

Use /worker. Start D `hook_read` at 110 `Draft` and 111
`project_with_external`. Give 117–121 one common adapter, not five copies:
project `delivery::Delta` and/or `stop_facts::Facts` from one paired main
read, including `code_seen_up_to`, original External, loaded policy and
edit probe. Outside SQL finish sides, expose recheck, and supply owned
writer guards for immediate effects, never replan at vote. Use borrowed
callbacks or a two-step policy acquisition to handle lifetimes. No unsafe,
self references, second acquisition to fix a torn read or SQL over I/O.
If needed adjust D `delivery/mod.rs` Draft ownership or D `hook_view/mod.rs`
callbacks in separate commits, preserving other callers. Expose live fresh,
explicit pending inspection and deliberate history-only (even no engine)
as distinct modes. Never downgrade a failed fresh attempt. Include trusted
per-worktree display and roots helpers. Leave Live, authority, event policy,
service, CLI and rendering to others. Prove real scratch fresh failure,
withdrawal, edited warning, side changes and conditional writer guard in
both Node orders. Document how callers get bare facts without preparing news.

## 032-123 No-engine contract challenge

Use /researcher. Own only `research/wave-7-down.md`. Compare TS observable
ordering to 108 (CLI commit `92b023b825`), 104, 109's planned live service
and 113–116. Which actions require an owner without an engine? Include
registered child leaving before ensure, existing prompt, quiet/guarded/slow
Stop, wait, before, failed ensure, requested stop vs unknown outage. Give
minimal reproductions, precise D15 classification and actionable split of
follow-up rows. Challenge a scoped socketpair owner as in 104 with history
only and a live service with root but no engine. How to preserve delayed
receipt authority through output and prevent ambiguous replay, launch races,
lifetime monopolization or spurious Ready? Include minimal alternative if
necessary. No implementation, verdict or live store access. Report urgent
constraints early. No other research or broad redesign.

## 032-124 Report budget and effects

Use /worker. Start D `delivery/{render,registration}.rs` at the final
10,000-unit refusal. Compare real TS vs H reports exactly at the boundary,
including ordinary long failures, complete remedies, overlong registration
and mixed sides. Prove which effects can safely be charged. Fix a demonstrated
ordinary suppression or unsafe clipping at source, not by accepting unseen
patches. Preserve separate wire and host limits, JS UTF-16 and TS decision
order. Own these two D files, focused tests in D `tests/report_limit*`,
H news/header renderers if needed and NOTES. No delivery/mod.rs, existing
tests, service or host edits. Test both Node versions. If no bug, commit
the boundary tests and classification. Explicitly flag non-prose mismatches.

## 032-125 Confirmation under edits

Use /worker. Start at D `registration`'s `Handle::confirm` and 111 NOTES.
Reproduce a currently authorized test denial after a same-ms edit between
acquisition and confirmation, including a not-yet-delivered watcher event
and an ignored listing. A changed input known at confirmation cannot keep a
current claim. Require reconciliation or equivalent bounded validation without
republishing unchanged ledger stamps that invalidate 102 and 106, preserving
exact withdrawal, peer growth and policy checks. No external wait inside SQL,
no weaker SQL comparisons. Own D `src/registration`, E assembly confirmation
if needed in a separate commit and focused D `tests/confirmation*`. No
hook_view, service or ledger edits without agreement. Prove stable no-change
guards and changed inputs on real scratch both Node orders. Record residual
filesystem-to-commit race, work per call, pending owner delays and the
no-extra-Node path. If redesign needed send evidence first, not a bypass.

## 032-126 Fast and slow Stop rendering

Use /worker. Slice. Own D `stop_text`, focused tests and NOTES, isolated
lib export. Start at H `stop::{Report,Reason,Hold}`, 115 `stop_facts`,
110 `delivery::status` and TS `src/harness/shared/stop-{text,required,code,lint}.ts`.
Expose shared pure rendering for 119 and 120, no driver, policy, storage,
transport or authority calls. Render from the captured facts, ordered
subjects and explicit command. Include open groups, exact pending-before,
refinement, required failures and lint, last hold, revision churn, requested
stop vs outage, code/lint evidence and runner notices. Compose news vs
status in the correct order. Slow needs to retain its decided text even if
subsequent delivery at that revision fails. Never infer facts from prose.
If 115 is missing evidence send a minimal accessor proposal early. Compare
both Node versions' TS examples with real Rust reports. Pin remedy spelling,
order, UTF-16, sixth lint failure, command quoting, no duplicate headers,
last-hold timing and missing evidence. Document D15 distinctions explicitly.
No change to the independent delivery budget, 122 adapter or 124 renderers.

## 032-127 Control and continuation owner

Use /worker. Slice at D `service/hooks/drive.rs`. Own this module, the
placeholder Continuation in `service/hooks.rs`, focused service tests and
NOTES. Keep 109's `Live` caller. Implement common clock, pinned Poll, Cancel,
Verdict and guarded submission/abandon helpers for 117–121. Offer a concrete
adapter for the five drivers as child modules, taking `&mut Live` and typed
Prepare data, plus a checked-out poll for continuations. Preserve original
entry and monotonic deadline including setup, handed Pi evidence and
process. Never keep a reservation between polls, buy a new deadline, allow
late effects after cancellation or leave a checked-out slot on error. Use
103 and advance the actual pin; quarantine on ambiguity, never replay. Keep
child end after accepted exact news, not on rejected display. Validate
whole reply budget before irreversible effects. Prove real authority and
writer races, issuance and rotation, rejection and positive vote, old token,
wrong turn, stalled writer and retired engine. Do not implement individual
event decisions, fake success or change public grammar. Until driver files
land use explicit refusal on unwired branches. Send typed interface early.
A separate minimal `settlement/{bundle,mod}.rs` commit for a trusted
end-child-after-acceptance flag from Bundle to Settled is in scope. Never
infer departure from the consumer being a child. Expose bounded state for
H Fast, Slow and IdleWait, including cached optional clean HEAD, and an
error-safe path for claim vs cancellation. Scope is live engine; avoid
mixing offline requests into this authority. Communicate clock and CAS
interfaces before drivers start. Use /worker and common checks above.

## Wave 7g: loss and history prerequisites

Read `research/wave-7-down.md` (123) with the cited TS source and common
checks above. Disposition: adopt the four loss cuts, historical wake with
actual saved-key evidence and independent stop/launch/warning inputs. No
promotion of stored validity to current. Historical-only operation must
be deliberate at entry, not a way to retry a failed fresh action. History
transport, authority lifetime, stored-current conflicts and process proofs
remain follow-ups. No CLI, service, public or live-store changes here.

## 032-128 Prompt and fast Stop loss cuts

Use /worker. Repair D `settlement/turn.rs` and submodules, new focused tests,
settlement NOTES. Prove 123's four direct TS loss cuts with real scratch
writers and votes. Add reset-only prompt (rotate the pin, preserve idle
and leaving until heard) and a typed augmentation of an existing prepared
Stop Bundle for nested hold count or leaving clear. Bind the exact prior
including idle, count and mark; guard one increment under competing same-ms
prompt, rejection, replacement, stale decision and duplicate votes. No
re-reading latest evidence at verdict. Preserve immediate effects for no
news and slow. 127 owns child departure after accepted news, bundle.rs and
mod.rs. Its separate commit makes `Bundle.turn` pub(super); you may make
that single visibility edit locally for tests, not commit it. Implement on
Bundle in turn.rs or a submodule. Do not edit 127's files otherwise. Name
how the caller constructs these patches with 122, without assuming the
snapshot stays unchanged. Report API early to coordinator.

## 032-129 Historical waiter evidence

Use /worker. Slice at D `delivery/scope.rs` Idle. For explicit history-only
mode obtain the actual saved and durable keys from that short main read,
not fabricated `Fresh`, scheduler or a second read. Distinguish missing
inventory, null and legacy. Reuse 102 and 115 helpers; own scope.rs and
focused `tests/history_wake*`, plus a separate minimal read-only accessor
in D `test_news` if necessary. No delivery/mod.rs (122), render or budget
(124) edits. Prove wakes on committed historical changes, including pending
regression, changed fingerprint, recovery, rekey suppression, unlisted birth,
rejection and accepted exact patch with concurrent movement. No blanket
advance or current claims. Retain all live pair checks and refuses on torn
or oversized input. Document safe invocation and limits in dedicated notes.
No waiter loop, route, fresh-proof fallback or general stop policy here.

## 032-130 Preflight stop and warning evidence

Use /worker. Slice at TS `delivery/stopped.ts`, `shared/ensure.ts` and
`research/wave-7-down.md`. Own new D `hook_presence`, tests and NOTES;
isolated export. Provide explicit per-root stop decision before launch,
including rowless and legacy, exact bounded Git tree print and concurrent
mark CAS. Use only a validated private scratch sibling (116 pattern) and
scratch metadata, never TS live files. Supply a writer callback for legacy
changes, no direct client SQL writes. Never hold SQL, lifetime or registry
across Git. Handle until-start, failed print, missing first print, newer
heartbeat, concurrent changed mark. Expose trusted starting/stop/down and
edit-warning mapping for 114 seed vs tool/Stop display. No death from
ambiguous connect or `unavailable`, no edit warning on deliberate stop.
Test real scratch concurrent roots, rowless cases, equal, replaced and
expired marks, wrong owner/path, no git on no mark, and `not-validated`
contrasts. No launch, lifecycle, service, routing or 105 edits. Report
writer and evidence interfaces early.

## 032-131 Real process fixture

Use /worker. Slice at D `tests/live/NOTES.md`, 108 CLI `src/hook/NOTES.md`
and 109. Own new D `tests/hook_process.rs` and `tests/hook_process/`
including NOTES. Supply one reusable Linux fixture for all five hosts with
real CLI, daemon, separate worktree settings, controlled JS producer,
explicit trusted shim connection facts, synthetic users, scratch-only and
reliable orphan/child cleanup. Use absolute `SQUEAL_BIN` for matching CLI,
`CARGO_BIN_EXE_squeal-dev`, both explicit Node orders. Mark paired tests
ignored in the unprovisioned build. Start by proving real CLI empty-store
start, durable paired/resume debt and linked end while peer survives. Inspect
exact generation, launcher count, live-path sentinels, presence, writer
and lifecycle order, not hook text. Keep proofs true as refused business
drivers become wired: induce actual output loss at a deterministic pre-vote
barrier, not a check that a placeholder still refuses. Prove retirement and
clean exit. Reuse 70 test helpers without changing that target if practical.
No production changes or plugin rebuild. Describe how later native and shim
process proofs reuse your fixture without hidden host assumptions. No
shipping launcher or benchmark. See common checks and `wave-7-challenge`.

## 032-132 Hook parity gate

Use /worker. Slice at `.github/workflows/rust-parity.yml` only plus a
small local script under `rust/` if necessary. Audit current hook tests,
including ignored daemon, CLI, fixture drift and JS adapters. Enable the
new live checks in both Node 22.19/26.13 pairings, including 122, 124–126.
Run the client and both shims' Node tests on each runtime. Preserve existing
job names, triggers, least privilege and coverage. No new dependencies,
untrusted interpolation or silent skips. Do not select unrelated ignored
tests requiring a user bus or privileged host. Document exactly where to
add later process proofs including D `--test hook_process` with SQUEAL_BIN
and `daemon-allocator` (131 is not in this base, do not name a missing
target in running commands). Validate workflow, shell and discovery without
rerunning full suites; use a small focused example. Record environment,
required cwd, CI-only risks and outstanding manual selections. Common checks
above; no pushes, workflow runs or production edits.

## Wave 7h: live event drivers

All rows use /worker. Common checks above. D only unless stated. Own the
named module under `src/service/hooks/drive/`, its own subdirectory for
helpers and NOTES, and `tests/service/<module>.rs` and its own test subdirectory.
Service test modules are children of `tests/service/driver.rs` like control.rs;
use `use super::*;` there. Do not edit the parents, other drivers, CLI, wire,
registration, shims or TS. Report shared API issues early. Test through real
`Service::event` and drive, not only decision mocks. Use `--features
daemon-allocator --lib service::` with the narrower driver module filter,
`--include-ignored --test-threads=1` in both Node orders. No need to repeat
other drivers' tests. Avoid new `allow` attributes. Refer to
`research/wave-7-down.md` and the live/absent distinction: implement real live
operations in these rows. History routing without an engine, early child
leaving before launch, expiry at retired roots and process proofs are
separate; keep live decisions reusable. No passing off history as current.
Read the actual API notes. No detached tasks, transaction over external work,
replacement on failure, stale current claims or client-side policy. Compare
both action and the next two eligible boundaries. A miss is not silence.

## 032-117 Before-tool driver

Start `before.rs` at H `before/NOTES`, 106 and 111. Implement all
harnesses' pre-tool choices with actual reservations, delivery peek (110),
engine evidence and immediate spend (103). Use 127 Step with pinned Live,
explicit roots/env and 111 command proof. Do not use ambient cwd. Check
command recognition before acquiring evidence, regression before denial,
no superseded receipt. Respect normalized tool names and shell-specific
resume. Same-harness agent in two worktrees, recovery untouched after peek,
rejection, lost denial, simultaneous commands, shell miss and key withdrawal
must prove the right durable and next action. Run both Node orders. Ensure
no Node starts on a routine tool call or a non-JS match.

## 032-118 Ordinary events

Start `boundary.rs` at 110 and H shell/decision. Wire actual lifecycle
callbacks, start and collection without reseeding, main and child prompt,
post-tool, preInvocation, Ping, Pi Run, Boundary, OpenCode Register and After.
Implement the precise missing, quiet, late, compact, resumed, paired, owed,
renewed and suppressed cases, including 107. Guard generation CAS under
lifecycle exclusion, never adopt a successor. Only after clear return a Pi
cleared flag. Serialize prompt takeover, contact and receipt choices with 103.
Test real writers, mixed news, two consumers, stale turn, missed prompt header,
repeated renewal, Pi silent suppression and recovery from lost verdict.
Use 128 ResetPrompt when paid. A paired prepare must not renew again.
Do not treat every non-null g as a paired call: shims carry existing g.
No before, Stop or wait decisions.

## 032-119 Fast Stop

Start `fast.rs` at 94 and 115. Drive fast Stop, SubagentStop and Pi
Settle once per step. No reservations across polls. Support active and
quiet rules, stale liveness, grace before news, matching waiting record,
first registration, hold count, pending flags, child distinctions and fork
cleanup. Re-read under claim; guarded end, three misses and nudge only after
success. Include actionable status, reason and command rendering and exact
held deltas for 110. Prove real scratch Stop races in challenge §3, required
pending vs current failure, explicit stop vs outage, code and lint, refusal
and lost output. Use 128 exact nested actions on spoken delta, otherwise
immediate timing. Mark a registered child leaving first if not premarked.
No group request or waiter decisions.

## 032-120 Slow Stop

Start `slow.rs` at 94 and 115. Drive waiting entry per step. Record
immediately even on Antigravity. Retain the original deadline, handoff,
no-edit probe, version, harness, revision, hold budget and turn, request
actual test groups through 101 once, supply named lint request seam until
Wave 9. Take turn and count before speech with conditional 103, then 110
news only at captured revision. Include exact status and remedy commands.
Prove same-ms turns, superseding prompt and competing wake, repeated
failure/recovery and required open with stamped handoff. No new budget on
poll, no simulated lint success or promotion.

## 032-121 Idle and end-turn driver

Start `idle.rs` at H stop and 115. Implement wait and common end-turn
operations including interrupt, guarded Stop, Pi endTurn and OpenCode
continued checkout. Capture pending-only vs undelivered files and key and
handoff identity, preserve legacy key vs null. Use 103 guarded end, trim,
seen and wake under one 95 authority; poll without reserving, re-read
under claim, explicit acceptance only. Never let a superseding prompt,
slow hold, cancellation or idle ABA consume the wake. Timeout touches once.
TS identity and retry boundaries in challenge §3. Test real scratch edit
between trim and observation, births during refinement, rekey, lost and
rejected wakes, prompt on same ms, registered remainder of grace, eight
parked waiters and unimpeded foreground. 108 owns pre-pin grace. No socket sleeps or busy polls.

### Shared driver handoff

- Use 122 for common observation. Use 111 fresh acquisition once before decision and its exact confirmation
  step after projection. A second full refresh can rewrite a ledger stamp
  and invalidate the guard. No use of mere inspection to make a current
  claim. Preserve original proof across growth and recheck all outer pins.
- 110 `delivery::read` borrows the paired proofs in that same transaction,
  plus 115 `code_seen_up_to(tx, key)` after pin.current. Call `Draft::finish`
  outside SQL, then check `missing`, `forget_rest` and `guard`. Never retire
  a view on a partial read. Explicit vote including Pi suppressed debt can
  have no text. On held receipt use exact prior patches rather than a new
  plan. On immediate writes use original guard plus necessary policy/turn
  and adjusted registration checks. Use 114 `sides`, `open` and `at_stop`.
- 115 `Policy::read` before SQL. In the main snapshot supply paired context
  status and test_news read for the same pin and turn to stop_facts::read.
  Probe sides, clean HEAD only on ReadTree, recheck sides, 111 confirmation
  and outer pins outside SQL. `guard.revalidate(tx, &ext)` in immediate jobs.
  Use `at_stop` on eligible missing main, no synthetic registration on quiet,
  child or slow calls. First registration header comes only from that call.
- 109 service::hooks::drive(ctx: &mut Live, hook: &Hook) -> Result<Reply,
  Refusal>. Live: scratch, settings, handle, env, owner, fence, book, key,
  pins: Option<(consumers::Pin, receipts::Pin)>, deadline. ctx.presence(),
  ctx.recheck(), ctx.adopt after explicit opens only. Update pins after
  turn changes and check again. Drivers should be callable in focused tests
  without exposing service state publicly. 111 project_with_external returns
  (value, guard, ext) after outside prework then same-tx projection.
- Native missing interactive prompt or first A preInvocation: 108 opens
  InTurn before ensure, paired Prepare(Some(g)) collects exact registration
  rather than repeating. Tools ensure first. Preserve registration loss and
  no-launch semantics. Check 108 NOTES for unavailable paths to address.
- 126 supplies stop_text::fast(&Report, &Facts, &Status, &Display,
  Option<&JsString>) -> rusqlite::Result<JsString>; stop_text::slow(&Hold,
  &Facts, &Status, &Display, &[news::CheckId]) -> rusqlite::Result<Decided>,
  Decided::finish(self, Option<(i64, &JsString)>) -> JsString (only captured
  same-revision news, else decided status). Use 122 Step.untold from
  original paired read, never a new one.
- 122: `hook_read::Request { pin: &consumers::Pin, turn: u64, harness,
  process: Option<&Process>, at: i64, end: Instant, command: &JsString,
  endpoint: bool }.observe(&scratch, Mode::Fresh(&owner) | Pending(&owner)
  | History(&env), presence, Plan::Facts | News(News {event: context::Event,
  edited, at_revision, handed}) | Both(News), |step| -> io::Result<T> {
  step.recheck()?; ... })`. `Step {facts: Option<stop_facts::Facts>, delta:
  Option<delivery::Delta>, status, untold, guard, policy: Option<&stop_facts::Policy>,
  display: &header::Display, ...}`. Move step.guard into immediate writer as
  `move |tx| guard.revalidate(tx)`; never at vote. Per-worktree display helper
  `hook_read::Presentation::new(&env)?`, `.display(command)`, `.roots`.
- 109 service/hooks.rs owns Live. Call ctx.advance(p) with the actual receipt
  Pin returned by committed turn changes, and ctx.adopt(c) only after an
  explicitly successful open/renewal change. ctx.end_child() needs no held
  effects outstanding. The service rechecks after reply encoding; drivers
  must also recheck before mutation. See service/NOTES.md for rules.
- 127 confirmed D `service/hooks/drive/{before,boundary,fast,slow,idle}.rs`
  mapped to 117,118,119,120,121. Own only the corresponding stub and its
  child files. `use super::*; pub(super) fn run(ctx: &mut Live, mut step: Step)
  -> Result<Reply>`. Fast includes Settle and both child forms. Idle handles
  guarded Stop, Interrupt and EndTurn. Slow handles guarded StopSlow skip.
  `step.harness()`, `.prepare()`, `.handed()`, `.clock()` (Copy; started,
  now, by(epoch_ms)), `.state_mut()` (Fast,Slow,Idle), `.clean_head()`
  (None untried, Some(None) tried), `.cache_head(Option<String>)?`. First
  `.pending(ctx,State,retry_ms)` then `.defer(ctx,retry_ms)`. `.win(ctx)?`
  beats cancellation before intermediate effect, `.finish(ctx)?` terminal,
  `.claim(ctx)?` before exact read, `reserve(ctx)?` after prior win. Drop
  abandons. `checked(&reply)?` before immediate effect with output.
  `immediate(ctx,action,check)` and `lease.immediate(ctx,action,check)` ->
  Applied::{Done,Moved} (Moved only guarded End). `lease.silent(ctx,bundle,
  check,reply)` or `lease.offer(ctx,bundle,|report| Reply::...)`. Use
  Bundle::end_child_after_acceptance only for definitive child departure.
- 128: `Action::ResetPrompt` rotates pin without activating idle before
  delivery. Fast with speaking delta must nest count or child clear in its
  existing held bundle. With 122 Plan::Both, recheck() outside SQL then
  use a short Main snapshot with `bundle.count_at_stop(tx, holds, check)`
  or `clear_at_stop(tx, leaving_at, check)`, `check` revalidates original
  `guard.revalidate(tx)` including Turn and Leaving. No check at vote.
  See 123 loss table: cases with no delta and slow takeover are immediate.

## Wave 7i: history without an engine

Read `research/wave-7-down.md` and the NOTES in D `src/{hook_presence,
lifecycle,settlement,service,invocation,hook_read,receipts}`. Rows 117–121
own live drivers. No service, CLI or exchange wiring in this slice. No
conflation of stale and current, ambiguity and absence, or boot and ensure.
Proposed design under challenge: native-only history route, peer-only clone
served by real clone owner, otherwise one-shot private lifecycle exclusion
for local writer steps. No ownership during sleep or Git. Reuse 117–121
through shared context methods, not a second decision engine. For long
waits before admission carry only immutable consumer generation and durable
turn observations. Never redirect a report, wait token or live registration.

## 032-133 Durable turn identity

Use /worker. Slice. Same-ms idle/prompt/identical idle must be distinguishable
without a surviving service. Start at D `settlement/turn.rs` returning bool
for committed rotations. Own D `src/settlement/`, new `src/consumers/epoch.rs`,
minimal consumer module and departure wiring and `tests/turn_epoch*` only.
Add scratch-only generation-bound turn stamp via existing private slot
mechanism, no schema, public slot or protocol change. Read and compare under
one Main transaction. Advance in the **same** successful transaction as
every immediate and held rotation (including silent); never on loss, conflict,
rollback, trim or nonrotating writes. Clean up on departure/replacement.
Guard missing, malformed, overflow and generation ABA. Keep existing APIs.
Prove old-stamp refusal across a real reopen, same-ms, exact rotation, silent,
negative vote, cancellation, stale writes and failed jobs; run settlement
and consumers targets too. Send API early. Do not equate this stamp with
permission to rebind a live turn. No writes on simple reads.

## 032-134 History route challenge

Use /researcher. Independent feasibility challenge, not verdict. Own only
`research/wave-7-route.md`. Starting from 123 and `service/hooks/drive.rs`,
find the smallest implementable reuse of live drivers for inactive and
absent clone owners. Check the proposal above against actual builds (CLI
has no allocator), dispatch and lifetime rules. Include before-ensure
child marking, slow RecordWait before fast launch, wait cancellation,
blocked output, prompt ABA, cross-root and engine arrival between projection
and admission. What, exactly, can survive an owner handoff? Consider
short private socketpairs, independent pre-admission observations and 133.
Give signatures, write-set split, explicit invalidation and test cases;
identify any unsolved blocker. Do not recommend replay, second daemon,
holding lifetime across waits or trusting a client's precomputed SQL.
Send actionable constraints early. No code change or broad experiments.

## 032-135 Required policy under outage

Use /researcher. Resolve the 123 hard conflict as a plan, not a waiver.
Own only `research/wave-7-required.md`. Compare TS required policy and stored
validity at stopped, starting, unavailable and quiet boundaries with D
`stop_facts` and `context` and H Stop policy. Identify what can be a
historical **decision** without a current claim, what actually needs live
proof and how to preserve the same warnings, actions, hold counts and
checkpoint bounds. Give minimal seam, exact cases for stored-current fail,
pass, superseded keys, required side and stale evidence, and counterexamples
under edits. Include silent/slow paths. Cite actual source and tests; name
any irreducible conflict under human D15. No production change.

## 032-136 Mixed flight proof

Use /worker. Slice. A full reconcile may wait behind a running JS test;
Pending demotes everything. In D `registration/drive.rs` start with the
125 confirmed stable disk pass. Provide a bounded **fresh** cut under an
active flight for the ready, settled inventory and unrelated proven history,
without waiting for flight completion, weakening currentness or installing
new truth. Require complete, nonquiet, nonrefining, same registration,
policy, disk, environment, exact ledger, withdrawals and final forced peer
check. Preserve all old guards. Never treat a running file as settled or
relabel inspection. Fail closed on uncertainty. Own D `src/registration/`,
`src/hook_view/` (new method only), `tests/mixed_flight*`. No engine edits
without agreement. 117–121 still use the old API; send the join early.
Red with a real gated long Node flight, unrelated fail and group wait; prove
successful cut while still gated, edit, withdrawal, completion and peer
movement invalidate stale proofs. Both Node orders, confirmation and hook
view tests. If not defensible, report smallest blocker before broadening.

## 032-137 Kept provenance

Use /worker. Slice. 118 needs the actual `consumers::Opened.kept` across
Open → paired Prepare. Keep versus new compact/reload differ even with debt;
InTurn paired keep must refuse a raced successor. Start at D
`hook_registration::handle`. Add a narrow **private** lifecycle reply and
paired action distinction (not a new public protocol; preserve existing
forms, source, pin and limits). Carry through native and Pi adapters.
Only permit on meaningful origins and exact g; no implication of acceptance,
no treating caller as proof for mutation. Own H codec/types/notes, D
hook_registration, invocation, socket validation, CLI hook provider, JS
client and Pi delivery, corresponding tests. Separate commits. No service
or live driver edits: send a precise patch seam for 118's paired(kept)
helper and `service/hooks.rs`/drive after integration. Check exhaustive
matches and tell me early. Test fresh and kept across unpaid and paid
compact/reload, raced InTurn, malformed, wrong harness, missing g, reply
loss and rejected votes. Both Node orders and strict exchange checks.

## Wave 7: verify real host decisions

Use /worker. Proof slices only. Read 131 D `tests/hook_process/NOTES.md`,
`src/service/hooks/drive/NOTES.md`, 85 `research/wave-7-challenge.md`, 123
`research/wave-7-down.md` and the relevant TS harness tests. Predeclared
modules in `D/tests/hook_process.rs`: own only `D/tests/hook_process/NAME.rs`
and `NAME/` beneath it. Request shared fixture changes first. Test the
actual service, scratch store, client, native binary or JS host callbacks.
No replacing the client or bypassing the exchange with API calls, no live
paths. Compare exact machine streams, exit, user actions, ordering, durable
contact/slots and the next two eligible boundaries. Prove successful and
lost delivery; no timing-only races. All cases ignored on the same Linux
setup as 131, both Node orders using its README commands with the matching
binary and your module filter. No full suite. On real product failure
send minimal reproduction early. Commit regression and report limitations,
never weaken expectations or freeze a bug as a golden. No production edits.

## 032-138 Native start through tools

Module `native`. Start with 131 lost_start and empty_start. Exercise Claude,
Codex and Antigravity from their actual entries. New, repeated and paid
starts, kept compact versus fresh, late eligible prompt incl first A, child
root from another cwd, tool failures then recovery. Include an actual paid
command denial and second ordinary resume, and rejected output on an owed
header. Verify prompt turn and actual Generation/slot changes, real test
productions and edit warning inputs. No Stop or waiter tests.

## 032-139 Native Stop and idle

Module `endings`. Start with real CLI paired registration. Prove successful
and refused Stop output and persisted effects. Include Codex quiet and
interrupt, Antigravity guarded, Claude child block, release and waiter
stderr exit 2 with loss and recovery at a saved key. Drive fast and slow
concurrently for an edited required group, one count/takeover and no
stale callback after prompt. Compare child and main consumers. Request
any producer gates you need before touching fixtures. No downtime scenarios.

## 032-140 Pi with service

Module `pi`. Start at Pair::js and rust/shims/pi/NOTES.md. Exercise
squealExtension with a synthetic Pi recorder, actual resolver and client,
session startup, reload, run, boundary, tool, end and idle wake. Verify
header handoff, rejection by sendMessage, guarded renewal and paid silence,
contact, cancellation and generation-safe shutdown. Use real producer
failure/recovery and linked cwd switch. Distinguish callback results from
queued acknowledgments. No real Pi account.

## 032-141 OpenCode with service

Module `opencode`. Start at Pair::js and rust/shims/opencode/NOTES.md.
Exercise real callbacks with a synthetic SDK, actual resolver and client,
main and child, prompt, after, tool, renewal, idle, echoed wake, cancel,
disposal and end. Real failure/recovery, switched cwd and delayed callback.
Check accepted text exactly once on same binding, no payment after rejected
output or stale generation. Flag differences from TS wake races explicitly.
No real OpenCode account.

## Wave 7j: proven history prerequisites

Read 123, 134, 135 `research/wave-7-{down,route,required}.md` and 133 in
D `src/settlement/NOTES.md`. Test 134's counterexamples before claiming
safety. Scratch only. No `squeal-dev` command, driver, native client, shim
or socket edits here. No new dependency. Make each integration helper
exercisable, no dead-code suppression. Keep live feature gates; verify
standalone default D and enabled `daemon-allocator` where applicable.
Use /worker. Announce APIs early, coordinate shared edits first.

## 032-142 Suspend private authority

Slice. Start D `launch/guard.rs`: can blocked output release ownership
without redirecting the receipt? Own D `src/launch`, `src/receipts`,
`tests/suspension*` only. Implement 134's suspended-book experiment for
one private terminal offer. Keep the *same* owned book, pin, report, deadline
and captured effects. Drain/close all writers before releasing lifetime.
No writes possible while suspended. Resume at most once only with
nonblocking exclusive reacquisition, same clone, proven no intervening
owner and healthy paths. Suggested witness: exclusive 0600 sentinel beside
validated scratch socket with retained inode, invalidated under lifetime by
all new holders including foreground, launch before spawn, inherited and
private. No truncating or unlinking permanent locks or touching foreign
paths. No mixed-build trust. Test ABA, lost/late vote, crash, failed drain,
unsafe files, busy, blocked output vs real peer launch, no resource leak.
No endpoint or new launch behavior. If infeasible send smallest blocker.
Document conservative loss, races and feature gates. No SQL changes.

## 032-143 Recorded Stop basis

Slice. Follow 135 §Minimal integration. Start D `src/test_news`, retain
verified recorded facts **before** demotion, not a second query. Own that
module, D `stop_facts`, `hook_read`, `tests/recorded_stop*`. Add explicit
Stop-only mode for facts or both with no live proof. Distinguish recorded
validity from presentation, never set fresh, relabel Pending or let ordinary
History claim currency. Use recorded checks, file classes, checkpoint,
no-edit bounds, raw daemon without told grace, verified key and local
witness. Preserve same-revision guard, held timing and exact untold indices.
Send API and reporting inputs for a separate text slice. Leave Fresh owner
method call alone (136). Test 135 matrix in scratch including same-key
retry, mixed failures, pending, superseded/withdrawn keys, missing witness,
checkpoint, install and prior-told, both Node orders. Keep inspection
negative control and prove an old proof cannot authorize a hold. Coordinate
minimal context accessor if needed; no speech changes in this row.

## 032-144 Exact child leave identity

Slice. Start D `consumers/slots.rs` and `lifecycle/departure.rs`. Own D
`src/consumers`, `src/lifecycle/departure.rs`, `tests/leave_mark*`. Make
`Change::Leaving` carry scratch-only ABA protection alongside unchanged TS
`{at}`. Bind g and exact fresh marker for **every** leave including equal
bytes. Clear on resume, replacement and departure. Expose bounded typed
stamp for prelude, positive vote and immediate guards. Compare within the
original transaction even for held clears. Provide an additional guarded
child-only end through 109's drain with exact stamp checked in final Main
job; preserve existing fork/unmarked callers. No turn rotation on leave.
Test equal-ms, resume while active, held vote vs re-mark, revocation then
replacement, post-vote stale departure, corrupt stamp, cleanup and rollback.
Run existing settlement, consumers, lifecycle. 119 owns driver and settlement
turn/fast.rs: request any necessary API changes, do not edit those.

## 032-145 Inactive-root history authority

Slice. Start D `service/registry.rs` and `service/hooks/fence.rs`. Own D
`src/service/{registry.rs,registry/,hooks.rs,hooks/fence.rs,hooks/expiry.rs,
hooks/history*}`, focused tests under `tests/service/history*`, module
wiring only. Implement 134 §Smallest shared boundary item 2 plus live
history fence. Preserve all active APIs, no change to driver files.
Native-only trusted settings, actual absent root only, bounded literal
identity and private unguessable epoch per history book. No fake Handle,
engine, registration, Stats row or validation. Same writers, lifecycle
exclusion and cross-root shutdown, expiry and sweep fences. Drain before
replacement outside locks, quarantine failure. Expose an internal admission
callback receiving history owner and fence for later driver binding. 133
read-and-bind must recheck after resolving pin, reject concurrent writing.
Test retirement versus paused offers, stale reply after transient engine,
peer shutdown and linked sweep, bounds/expiry, quarantine and isolation.
Use enabled service tests both Node orders. Send API early; coordinate any
changes outside ownership.

## 032-146 Trusted history presence

Slice. Start D `src/hook_presence` with 130. Own that module, D
`src/hook_registration/environment.rs` and `tests/history_presence*`.
Expose trusted owner-side presence using actual per-root scratch facts,
including independent edit warning reread and registration seed. Caller
must prove lifetime exclusivity with absent endpoint or validated peer
owner and inactive root. No ambient env or live files (including presence
markers). Refuse unsupported or ambiguous evidence, never turn timeout,
retirement, missing fact or peer readiness into a death. Distinguish down,
fresh stored heartbeat, stopped, active start versus handed grace where
private evidence exists. Expose scoped temp for bounded preflight and
clean HEAD Git outside lifetime/locks (114's before_engine stays childless).
Provide recheck after waits and a safe LegacyChange callback contract.
Test rowless, peer, stale/fresh, later stop, edit and unreadable races;
link to 130. State exactly which producers exist versus need wiring.
No invented private evidence producers, child launch or public start.

## Wave 7k: native admission and remaining live cuts

Use /worker unless specified. Read 123, 134 and 135 (`research/wave-7-{down,route,required}.md`),
D `src/{invocation,settlement,service}/NOTES.md`, the earlier briefs for
your seam and rows 142–146. 134's risks require tests, not waivers. C =
`rust/crates/squeal-cli`. Preserve the existing hot path and gated service.
No parallel daemon, fallback on uncertainty, replay, current claims from
history or weakening pins. No change to public commands, TS or shim wire.
Check standalone builds as well as `daemon-allocator`. Send APIs early.

## 032-147 Relative Before cwd

Correction (117). Start D `invocation/exchange.rs`, where `Call::prepare`
creates the normalized event. Add a default optional Provider entry cwd
method supplied by C `hook/provider.rs` using `fixture.cwd`. Resolve relative
Before tool cwd against that explicit absolute base, matching TS lexical path
semantics before 106 realpath. Not the registration root or ambient cwd.
Preserve absolute inputs, explicit missing base as safe miss, shell limits,
malformed paths, non-Before events and location lookup. Own D invocation
module and focused invocation tests, C provider.rs and hook tests. No H
or service changes. See `drive/before/NOTES.md`. Test three native adapters
with relative cwd, A override, symlink/parent and linked root, foreign process
cwd; assert actual wire input through scripted desk. Test unchanged 117
containment. Coordinate with 138 who owns real process tests separately.

## 032-148 First Stop timing

Correction (119). Start with `failure_after_at_stop_seed_stays_owed_not_a_reconstructed_header`.
Follow TS Stop wait **before** missing-main `at_stop`, not a second or
reconstructed seed. Own D `service/hooks/drive/fast*` and `tests/service/fast*`
only. Offer an absence-only observation using 101 inspection and stored
pending lanes, original capped clock. Send design for any additional wait
storage before implementation. No fake registration, authority, held lane
sleep or new service thread per wait. Preserve absence fence including ABA,
actual registration before speech, no competing adoption or lost payment.
Test same gated producer fails during grace (first hook speaks), timeout,
no pending, register/replace during wait and cancellation. Preserve already
registered cases and no duplicate on next boundary. 150 owns settlement;
leave existing mark interface intact pending integration. Coordinate any H
edit first.

## 032-149 Native admission codec

Slice. Start D `socket/message.rs`, private tag 12 `Request::Native` with
literal Settings. Own `src/socket` except future pair module, tests/socket*,
one exhaustive refusal arm in service/mod.rs. No event handler. Expose typed
requests, replies and encode/decode reusable by an inherited pair. Per 134:
native Hook only. Separate preflight, real-child Leave and unguarded main
RecordWait preludes, admission with explicit engine id or absent-root,
controls bound to history epoch (engine controls stay tag 9). Use only
bounded compare conditions for g, u64 turn and optional leave id; no trusted
presence, policy, SQL, result, mark or persisted state from client. Distinguish
pinned paired starts, unpinned renewal, missing vs expected, kept. Reply to
prelude includes eligibility, confirmed stamp when applicable. Return exact
chosen route with first Hook reply. Preserve limits, token rotation, controls,
version and identity checks; strict malformed/wrong-family/foreign host,
wrong-route, oversized, changed reply and desk tests. Keep 9–11 unchanged.
Coordinate precise shape early with parent; 151 handles subprocess only.

## 032-150 Carry child leave proof

Slice. Start `settlement/turn.rs`, add an authority operation returning
144's new LeaveStamp from the same committed writer job under the receipt
turn, not a reread. Own D `src/settlement`, `tests/settlement*` only.
Supply a typed held marked-child departure method on Bundle binding that
stamp and exact prior, enforce at acceptance, carry stamp in Settled to
final removal independently of any subsequent active resume. Keep other
APIs working for unmarked caller tests. Preserve size/precondition checks,
refuse missing/corrupt stamps, no retargeting on Busy or ambiguity. Test
same-ms replacement before and after acceptance, blocked clear, lost vote,
active resume and definite rejection. Send exact methods to join with 119
and 142. Do not edit service, receipts, consumers or lifecycle.

## 032-151 Private operation channel

Slice. Start D `socket/transport.rs`, add `socket/pair.rs` and minimal
module export for explicit configured dev executable launched on one
inherited Unix socketpair with scratch anchor. Own new module, tests/pair*,
private entry in `src/bin/squeal-dev.rs` before stdout wrapper, isolated
stub handler returning refusal until joined. Coordinate with 149: use
bounded framing, opaque transport only; typed tag 12 validation belongs to
149 and join, never let unvalidated bytes reach state. One operation,
optional one terminal verdict on same channel, no Ready, listener, ensure,
state mutations, shell, detached worker, env/cwd leakage, fd leaks or
process-global changes. Parent deadline covers spawn and reap. Child binds
clone, independent hard receive budget and EOF including caller watchdog;
never kill a service owner. Test malformed, partial, missing reply, stalled
client/child, no stdio contamination and full cleanup on scratch. No new
dependency. Explain EOF and kill behavior during future writer work.

## 032-152 Recorded Stop reporting

Slice. Start `stop_text/mod.rs`. Own D `src/stop_text` and `tests/stop_text*`.
Handle 143 recorded-only `Facts` in fast and waiting text without ever
rendering them as current. Read 135 matrix and TS 0.1.811. Preserve remedies,
reasons, ordering and decided fallback, distinguish actual matched failures,
pending and stale, observation revisions, install wait and prior checkpoint.
Do not contradict the recorded reason with a demoted zero status. Test with
actual recorded projections including stale after unwatched change, same-key
retry, mixed groups, required and no-news, checkpoint, stopped and down,
told grace, same-revision news and bounds. Existing Fresh unchanged. Compare
TS and document uncertainty differences and any unresolved D15 decision.
No assumption this changes registration or other news surfaces. No driver edits.

## 032-153 Waiting across arrival

Use /researcher. Challenge the unbound observation plan after 134, not a
repeat of its survey. Own `research/wave-7-arrival.md` only. Trace actual
119–121 H machines, 133, 142–146 briefs and TS. Proposed: retain policy
state in the caller until first terminal private admission or first binding
to service; compare 133 and handoff, reobserve at owner, carry bounded prior
clock/asked group conditions only. No private wait token, lifetimes over
sleep, claims or client authority. Arrival after first group observation
must not reset a budget, reissue an asked name or suppress an eligible hold.
Can the owner revalidate those conditions, or should a trusted one-event
child keep the entire unbound loop? Give minimal safe typed split, what
can be done locally without new wire, concrete counterexamples, and
race fixtures for slow, idle, missing fast. Distinguish private acquisition
invalidating unrelated blocked output from active replacement. No verdict,
changes, real stores or full suite. Bound report to 1800 words.

## 032-154 Concurrent denial proof

Repair 1, 117 command exclusion fixture. Integrated `46190b1fbc`, paired
Node floor first, 92/93 passed; `simultaneous_commands_have_one_durable_winner`
panicked line 47 with no discriminant. Start D `tests/service/before/races.rs`.
The current rendezvous allows one caller to finish before the other's
reservation. Prove what actually happens and enforce overlap at the right
point, using a local barrier, not timing. Keep actual `s.event` calls, exactly
one denial, loser Busy/Conflict under exclusion, durable state and the next
two silent calls. Add safe discriminant diagnostics. Cover the serialized
case too. Own this test file and D `src/service/hooks/drive/before*` only
for a necessary fix or narrow test seam. No global mutable gates. Flag any
product issue requiring other files. Run repeated focused races, then Before
cases on both Node pairings. Report separately what the original red proves
and what you can reproduce. No weaker outcomes, retries or sleeps as fixes.

## 032-155 Registration freshness

Use /researcher. Own `research/wave-7-registration.md` only. Challenge
105/118 and 135 at registration, not Stop policy. 138 saw “0 of 1” on all
three real native starts and late prompts after a live current pass. Trace
actual TS 0.1.811 and D context, delivery, registration and hook_view. Can
demotion conceal failures or change next two boundaries, recovery, warning,
Stop or defaults? Separate the machine action from unsupported truth claims
and benign prose per D15. Give smallest counterexamples and remedies with
fixture cuts for ready, running, peer, no engine and an unobserved edit.
Is there a sound way to use live evidence while retaining the original
registration and held debt without waiting on active JS? Distinguish exact
same-seed proof from a new read. No verdict, product changes or full suite.
Cap 1400 words. Send actionable findings promptly.

## 032-156 Preserve competing Slow wait

Repair 1, Fast writer overlap. 139 live Codex, concurrent Stop and StopSlow,
matched StopWait, Fast silent handoff, slow socket Busy before or after
handoff, cancel Conflict, no hold. Sequential control blocks. Start D
`src/receipts/waits.rs`: poll, first park and defer can fail during the
short write, destroying Slow even if only Fast End. Prove with a barred
actual submission. Own D `src/receipts/waits.rs`, receipt tests, minimal
`service/hooks/drive/step.rs` (148 overlaps; separate commit) and
`tests/service/driver/control*`. Prefer a Slow-only pending rotation with
NO projection/action during observed writing; preserve original budget,
slot, checked-out cancellation and stale detection. No wider Busy exceptions
or spinning. Cover overlapping checkout, initial parking, cancellation,
release versus advance, revocation, expired and ambiguous writer, and next
two boundaries. Do not change semantics for Idle, claim, report or vote.
157 owns observation races after checkout. Flag other necessary seams
before editing; do not edit Slow driver or 139 fixtures. Run focused cases
and document invariant and remaining cut.

## 032-157 Preserve Slow observation

Repair 1, pre-effect observation race. 139 saw live Codex Fast silent
handoff, release gated JS failure, Slow Unavailable 116 ms later with
holds zero. Sequential blocks. Prove exact cause(s) using barriers in D
`tests/service/slow*`. Own these, `src/service/hooks/drive/slow*`, typed
movement evidence in `src/hook_read/guard.rs` and narrow H `stop/slow.rs`
clone support if needed. Read 153. Start at Slow `decide` and `s.recheck()`.
Do not confuse invalid, IO, authority loss, or ambiguous work with moved
proof. On verified transient movement before action, defer on the original
machine and clock, no retained stale decision. Only install progress after
validating the observation, including Pending with changed state. Never
repeat RecordWait, request, checkout, takeover or news. Prove one hold and
ordered news or fallback after gated completion, cancellation and moved
turn reject, original deadlines and no duplicate group requests. 156 owns
Busy writer race in receipts and step; 139 owns process cases. Flag needed
shared edits. No weakened guards or sleep-based retries.

## 032-158 Stale socket fixture

Repair 1, ownership fixture. 149 allocator `--test socket -- --include-ignored`
parallel Node 22/26: 24 pass, `only_the_owner_replaces_stale_sockets_and_cleans_up_its_own`
line 64 AddrInUse after drop(stale). Reverse serial passes. Start D
`tests/socket.rs`, see Wave 6 R3. Own this test and a dedicated isolated
test target only. Prove whether an inherited descriptor before exec can
produce this failure. If so, isolate listener-lifetime assumptions in a
single-test process (not timing, serial global lock or retry), retaining
all assertions under default and allocator builds, CI discovery and
coverage. Prove protected live listener, stale takeover, replacement and
cleanup in repeated runs and parallel socket suite both Node orders.
If product failure, report it before touching any production path. No
changes under `tests/socket/` (149) or workflow edits. Report CI commands.

## Wave 7: owner and caller joins

Read `research/wave-7-{down,route,required,arrival}.md`, 142–151 notes and
relevant preceding rows. Real scratch only. Keep the existing live cases
passing. No main-service, CLI or child dispatch switch unless your row
owns it. Send narrow integration API before building dependants. Use
separate commits for mechanical joins. 155 found historical seed demotion
can change marks, disclosure and actions, not just prose. The registration
slices split preservation (163), presentation (164) and proof (165), then
a join. Do not silently bless unconfirmed results.

## 032-159 Child departure join

Finish 119/144/150. Start D `service/hooks/drive/fast.rs::mark`. Own
`drive/fast*`, `drive/effects.rs`, `FastState` in `drive/step.rs`,
`tests/service/fast*` and 142 `receipts/private.rs` departure callback and
its suspension tests. Thread committed `LeaveStamp` through polls, immediate
and silent jobs, typed held clear or departure, `Settled.leave` and final
conditional owner removal after advance. Real child marks anew; never
adopt a stored timestamp. Offer a narrow entry accepting the originally
committed mark from 162 for a distinct post-prelude admission (no re-mark).
Do not change fork, reacquire on stale evidence, or remove after veto.
Test same-ms re-mark, active resume, Busy, silent and nonblocking case,
blocked clear and replacement after vote, through actual service and
suspended vote. 160 may mechanically change engine accessors; coordinator
joins. Add method on Live locally if needed. No `hooks.rs` edits. 166 owns
Codex caller wire handling. Send prelude seam to coordinator.

## 032-160 Common event context

Slice. Start D `service/hooks.rs` Call and `hooks/fence.rs`. Own those,
`hooks/history.rs`, new context/fence modules and service history tests.
Keep one driver type (`Live` alias fine). Replace mandatory handle with
fallible engine access (`ctx.engine()?`), checked peer and private sources
using 146, and lifecycle fence enum delegating to live or exclusive private
book. Allow mechanical handle access edits in drivers and service tests
only, separate commit; 159/154/157 overlap. No driver policy edits. Expose
checked conversion from 145 and a scoped constructor on 142 Private;
consume the existing book/owner, use private revoke/drain, bind and waiter
cleanup. No new service, listener, Ready, Git, sleep or child process under
lifetime. Preserve quiescence, bound settings, harness and absence checks.
Expose presence and MainGuard for dependent immediate actions, recheck
presence after reads, never infer launch or death. Non-engine calls to
unsupported operations must refuse. Prove real history/private pin, guarded
immediate, turnover, stale and no engine affordances. Send exact API and
remaining call sites; do not wire sockets or call unsupported drivers.

## 032-161 Native caller routes

Slice. Add D `src/invocation/native*`, module export and new tests only.
Build native caller transport around 149/151, not provider policy. Explicit
scratch, settings, anchor, dev path, original deadline; caller chooses
pinned Pong or confirmed absent. Expose one prelude or one admission
returning first H reply AND owned exact controls. Engine controls tag 9,
history tag 12 epoch, private verdict only same Pair. Enforce nonce, identity,
original event family after polls, expected g/allowed owed renewal, rotating
wait, no second Prepare, no retry after loss and confirmed child reap on
no vote. Keep Pending impossible privately. Test against scripted sockets
and inherited child, malformed or wrong identity, replacement, cancellation,
EOF and lost success. No CLI, provider, exchange, dispatch or codec edits.
166 owns Codex real-child held silence exception; plan for its exact narrow
case. Send API for later `exchange.rs` join retaining all existing checks.

## 032-162 Prelude comparisons

Slice. Own D `src/consumers/{leaving,epoch}.rs`, new `consumers` comparison
module and export, `src/settlement/turn.rs` plus new tests. Start 149
`native::{Stamp,Prior}`. Provide comparison-only Main snapshot helpers to
capture and match exact consumer, harness, g, durable u64 turn and optional
original leave stamp. Never construct authority from wire. Paired requires
pinned g; Missing must stay absent at admission. Expose committed stamped
RecordWait and Leave via 103/150, no post-commit reread; same evidence
for unchanged turn may be compared inside writer and confirmed on success.
Keep existing APIs. No policy, service, CLI or socket edits. Test missing,
malformed, wrong harness, same-turn re-mark and post-job prompt with
identical public state; active resume and ABA must not retarget. Caller
must resolve local pin first then compare and require quiescence. Distinguish
a single missing observation from continuous absence (not proved). Report
signatures for prelude and admission. No raw capability from parsed input.

## 032-163 Registration evidence

Repair 1, registration demotion. Start D `context/seed.rs::External::read`
and `context/mod.rs::project`; own D `context/` and `tests/context*` only.
155: ready current FAIL becomes zero, all-run named group becomes not-run
and alters durable marks. Capture original recorded header, failures, tiers,
origins and exact group/slow marks before demotion, with bounded same-seed
comparison for a future confirmed Cut. Preserve validated local provenance,
no arbitrary rows trusted as fresh. Keep ordinary status/history demoted.
Expose typed recorded fields and proof API for 164/165 join, no current
prose without fresh proof; retain conservative rendering until join. No
changes to wire, TS schema, view payment or latest reseeding. Cover paid,
repeat, at-stop, racing changed keys/result at same revision, peer and
unobserved edit, 21 fails, long valid group and 1MiB bound. Test next
marks vs 0.1.811, document unresolved risks. No renderer or delivery edits.

## 032-164 Recorded registration speech

Slice. Own H `src/header/` and focused H tests. Start `registration.rs`.
Expose separate recorded-only rendering of original registered counts,
failures and tiers with explicit scope (observed/recorded revision, workspace
not confirmed). No current-on-disk or false stale/not-run claims. Follow
135 and 155: keep actual stale and pending distinct; avoid demotion changing
group remedies or order. Preserve impacts, tier commands when owed, caps,
UTF16, disclosure, dependency, list and failure detail contracts. Test
mixed, pending, manual group with 5000-char name all-run, 21 failures,
missing/legacy, pending refinement and bounds. Compare to TS, document
truthfulness differences; no generic substitution or clipping. Expose API
for 163 seed and 152 delivery join. Keep fresh APIs and fixtures unchanged.
Do not edit D or assume recorded facts are trusted without local checks.

## 032-165 Confirm published registration

Slice. Start D `hook_view/mod.rs::Owner::fresh` and 136/125. Own D
`src/hook_view`, `src/registration` and new `tests/published*`. Expose a
bounded method for comparing a previously saved registration against an
already stable publication, usable on idle or active flight, not a full
refresh. No forced work, host wait, synthetic readiness, new ledger or
mutation. Use the same disk, pending peer, stamp and Main proofs as 136,
including recheck after projection. Distinguish no proof available from
loss of authority. Never assert currency by inspection or extrapolation.
Test immediately ready and unrelated blocked JS, unobserved edit and
ignored listing, replaced peer, no stable cut and prepublication. Ensure
no promotion/nudge, zero stable republication. Report how 163 can compare
inside `Cut::project`; no seed, context or engine edits without approval.

## 032-166 Silent child vote

Repair 1, Codex nonblocking child. 119 `FastAction::Unregister` intentionally
returns held `Silent` for suppressed nonblocking news. H shell settles on
successful empty output, but D `invocation/exchange.rs::valid` and 149
`socket/native/response.rs` reject. Verify actual reachability first,
including TS route. Own these two D files, `tests/invocation.rs`,
`tests/socket/native/` and new `tests/hook_process/endings/codex.rs` plus
one module line. Test real Codex child end-to-end before and after. Keep
held silence forbidden except this exact event, host and proven report,
including control Poll validation at caller; reject wrong generation, fork,
other host and unheld vote. Preserve ambiguity and loss behavior. Coordinate
with 161 which owns new typed client; no H or Fast edits. If unreachable,
report evidence instead of widening. Do not alter 139 cases.

## 032-167 Trusted arrival challenge

Use /researcher. Experiment, not another survey. Own
`research/wave-7-trusted.md` only. Read 153. Try the minimal private-only
handoff: a random per-event reference to an owner-produced bounded progress
record, stored under exclusive authority in existing private scratch meta,
validated/consumed exactly once by next authorized private or service owner.
No report, pin, decision, writer, or claim crosses; no lifetime lock over
sleep. One original time bound, settings, handoff, progress, g/turn,
revalidate at effects. Check against D3, 153 clocks/asked, interrupted
transfer, death, replay, quota/reaping, forged or stale reference and
ambiguity. Can this be done without busy polling writes or trusting callers?
Compare a service-coordinated alternative if not. Give one executable
minimal probe and actionable split, not product edits. Explicit scratch only.
Cap 1400 words. No verdict. Do not bless client-provided progress.

## 032-168 Publish before replying

Repair 1, registration observation ordering. 154 proved ready evidence
with `last().ready == false` then `cut.command` InvalidQuery, same cut
succeeding after publication (79th call of 100). Own D
`src/registration/drive.rs`, narrow publication or test seams in
`registration/` and focused tests there or `tests/registration*`. 165
owns Confirm command arms and proof stamp changes; leave them alone.
Start `finish_refresh`: publish already checked observation before success,
not after send. Preserve deadline, final peer fence, quiet/expiry and normal
idle accounting. No new I/O between peer check and send. Cover Fresh,
Evidence and Confirm without hiding actual later changes, promoting Inspect,
adding sleeps or retrying requests. Deterministic barrier red/green test
with owner paused immediately after reply, pre-publication and movement
controls. Report other affected callers. No hook, service or engine edits.
Coordinator reruns live Before, Slow and integrated publication proofs.

## 032-169 Debtless Stop challenge

Use /researcher. Own `research/wave-7-debtless.md` only. Follow 155's
long-name failure through actual D `hook_registration::at_stop`,
`lifecycle/open.rs`, `lifecycle/sides.rs`, `delivery::at_stop` and Fast.
Reproduce a genuinely open group overflow in Rust on disposable scratch,
inspect payment and next two boundaries; compare TS action including
Codex shell cap. Specify smallest safe split for the first main Stop:
Main seed precedes side lines so testing complete rendering at Seed::save
alone may not suffice. Compare pre-admission vs temporary debt under
interruption, writer ambiguity, changed evidence, rejected or missing
output. Preserve TS committed timing on ordinary refusal; no incidental
prose reproduction over 10k or lying by omission. Which parts need D15
resolution? Give test cuts, not another survey. No product edits or verdict.
Cap 1200 words.

## 032-170 Recorded delta join

Slice. Start D `src/hook_read/mod.rs` where `main.draft` is finished.
Own that file, `src/delivery/{mod,render}.rs` and tests under
`tests/recorded_stop*`. Join 143 and 152 for `Mode::RecordedStop`, Stop
`Plan::Both` only. Borrow the exact recorded basis from the same observation.
Use `stop_text::recorded_header` for context and `recorded_lines` for
its tail before report admission. No parsing or replacing opaque news.
Preserve genuine pending/stale, raw presence, notice, ordering, UTF16,
command and cap contracts, exact guards and side/news payment. No currency
from demoted fields, synthetic not-run, hidden loss or changed fresh paths.
Compare mixed tests and side news, changed tier and recovery, rejection,
missed guard, acceptance and two later boundaries. Inspect mark behavior
separately: if a wrong kind is paid, prove and report, do not edit context
or settlement without approval. Keep registration and driver changes out.

## 032-171 Trace surviving Slow loss

Use /researcher. Own `research/wave-7-overlap.md` only. Joined 156/157:
matching CLI, D allocator `--test hook_process -- endings:: --ignored
--test-threads=1` Node 22/26 9/9 then 26/22 7/9: `endings::slow::rejected_group_takes_turn_but_leaves_news`
holds 0 not 1, poison next. Both that and `required_group` separately
red 26/22 (0 holds, idle, unchanged, unpaid, silent); `after_result`,
`cancelled_by_prompt` pass. Trace first lost step, not just wire refusal.
Use disposable local instrumentation of synthetic cases only, remove
before commit. Follow both sides of Fast handoff, 156 checkout vs actual
writer conflict, 157 clock/observation vs projection errors before callback,
claim and durable take. Distinguish 168 publication case with evidence,
not by timing. Report exact condition(s), smallest deterministic red
and which single owner should fix it. Stop at clear evidence, no product
patch, policy changes or verdict. 1200 words max. Relay first result.

## 032-172 Absence across owners

Slice. Start D `src/consumers/lifecycle.rs::replace`, 133 and 153. Own
that file, new `consumers/absence.rs`, module export in `consumers/mod.rs`
and new `tests/absence*`. Expose comparison-only evidence for a key absent
in one Main snapshot, usable in a later immediate job even after owner
turnover. Prevent open/end ABA in one ms, including sweep and expiry.
Consider one worktree-local scratch-only meta fence set to the last
replacement's random g in its transaction (conservative invalidation like
148), not unbounded per-departed-session state. No table, encoding, TS
slot, external authority, writer on read or new engine work. Bind key and
root; fail closed on malformed data. Address uninitialized prior, scratch
identity trust and older builders explicitly. Prove across writer reopen,
registration rollback, missed read and linked roots. Don't wire it to H,
public transport, driver or 162. Explain integration for a trusted observer
and exact first-registration transaction. Report any D3 concern.

## Next assembly cuts, 173–184

Read `research/wave-7-{down,route,required,arrival,registration,trusted,overlap}.md`
as relevant and the integration notes beside changed code. No new public
surface. Use /worker except 183. File names relative to D unless noted.
Concurrently added sibling modules: one declaration per commit or keep
module declarations adjacent to their code changes. Send integration
signatures early. No tests requiring an actual terminal response from a
not-yet-enabled history driver; prove dispatch and refusal with real
pins, then gated test seams. All commits build independently. Treat
unavailable authority as refusal, never as proof of absence. Do not retry.

## 032-173 Fresh presence sampling

Repair 1 at 122 (distinct from 168 publication and 157 post-projection
movement). Start `src/hook_read/mod.rs::Request::observe`. Own that file,
its helpers, `src/service/hooks/drive/{slow,idle,fast/observe,boundary/ordinary,before/peek}.rs`
and focused hook_read and Slow tests. 171 demonstrated failure before the
callback with pre-refresh `scanned=false` even when publication already
precedes the Fresh reply. Introduce a deferred provider for pinned live
presence at the exact 111 cut after Fresh, before Main projection, outside
SQL. Update all affected live callers; keep explicit historical evidence,
clock bounds and subsequent guards. Preserve Busy vs Unavailable and
refuse really unavailable evidence. No synthetic scanned, post hoc
fallback, retries, receipt changes or test weakening. Reproduce the 171
barrier red/green deterministically and check `endings::slow::` in the
paired process fixture, individually if poisoned. Note 168 is integrated.

## 032-174 Recorded Stop marks

Repair 1, 170 proved a paid false group mark. Own `src/context/delivery.rs`,
`src/delivery/` draft plumbing only, `tests/recorded_stop/` and focused
context tests. Start 170 `delta.rs` changed_group_and_side_only_news:
waiting → recorded match on a side-only Stop currently pays `not run`.
Use 164 `RecordedHeader` marks from the same verified recorded cut, never
synthetic freshness. Keep 170 lines and exact disclosure consistent with
what is acknowledged; propagate a typed discriminator only for 143 Stop
Both, not all historical reads. If necessary request a separate small
`hook_read/mod.rs` seam at draft construction (173 owns acquisition).
Prove exact slow/group marks after positive vote, nonpayment on loss,
quiet behavior and a subsequent true not-run change is not hidden at two
boundaries. Check genuine pending/stale and malformed inputs. No registration,
wire or service changes. Report any fresh/demoted mismatch elsewhere.

## 032-175 Registration presentation

Slice. Start `src/service/hooks/drive/boundary.rs::collect` and
`src/delivery/registration.rs`. Own those, new presentation helpers,
`src/context/NOTES.md`, service boundary and delivery registration tests.
Keep public APIs working. Join 163–165 for paired and repeat registrations,
including shim answers. Render original saved debt: live claims only on
same `published` cut, `saved.confirm(tx,pin,&i)` and final successful
recheck; None is not a failed cut. Require `recorded.witnessed()` before
recorded matches, otherwise conservative. Historical calls never reach
engine. Fence server, turn, debt, exact seed and sides through admission;
no waiting on running JS, forcing reconciliation, rereading later text,
replaying or paying newer debt. Keep Kept, suppressed, primer and policy
behavior. Use 164's render_complete; supply reusable pure recorded
rendering for first Stop, but do not change Fast or the debtless path yet.
Prove original counts, tier actions, loss, same-revision rotation, missed
publication, no engine, accepted/rejected and next two boundaries; relay
exact new assertions for coordinator process tests. 177 owns H overflow.

## 032-176 First Stop sides

Slice. 169 reproduced 9978 UTF-16 head plus 53 Code units refusing after
Main had paid a missing-main Stop. Start `src/lifecycle/sides.rs::seed_sides`.
Own that file, `src/surfaces/` and focused side/lifecycle tests. Supply
read-only, bounded Stop-only side plans for a missing consumer under
lifecycle exclusion, before Main registration. Include typed lines
renderable with the exact command, prior and exact guarded seed patches,
including awaited, no mutation on refusal. Apply only those plans to
the newly opened target; mismatch cannot pay newer side work. Preserve
normal registration, Main→Code→Lint order, cleanups, deadline and
ambiguity. No cross-store atomicity claim, no SQL held across waits.
Prove changed preconditions, root isolation, refusal without payment,
missing/disabled sides, expected code and lint lines and a later change.
Provide the API for lifecycle/open and hook_registration to admit the
side-inclusive header inside Main, don't edit those files yet. Coordinate
exports, no service edits.

## 032-177 Registration overflow

Repair 1 for 169's disclosure loss. Own H `src/header/` and its tests.
Start `registration.rs::render_complete`. TS Codex blocks with intact
failure count, cut disclosure and status command for an unrun manual
5000-unit name; H refuses the complete header, losing action. Keep exact
ordinary cases unchanged. Supply a bounded fallback for otherwise
unrepresentable heads, both recorded and confirmed: preserve counts,
uncertainty, pending vs not-run, remedy and access to omitted detail;
never clip a command, failure, name or UTF-16 unit. Compare TS and guard
semantic ordering. No silent payment of undisclosed work; refuse if even
minimum truthful disclosure cannot fit. Test 155 all-run vs open and
169 side-overflow examples, large names, many groups and failures, command,
primer, Codex/Claude budgets. Explicitly document D15 limits on disclosure
and action. No change to D, held votes, thresholds or normal test oracles.
If a host cap makes faithful disclosure impossible, report the exact cut.

## 032-178 Native invocation join

Slice. Start `src/invocation/exchange.rs::prepare`. Own that file,
`src/invocation/mod.rs`, invocation notes and invocation tests. Add a
Provider seam consuming the validated, normalized Hook once, so CLI can
supply a 161 Exchange or explicit silence; existing Provider tests should
still work via a default legacy route. Keep pre-validation before cwd
normalization and verify clone/root, original event family, paired pin,
watchdog, cancellation and output deadline. No duplicate connect, Prepare,
verdict, retarget or retry. Vote once on the same exchange even on Codex
child held silence, negative handoff on output failure. Finish unheld
private replies, cancel parked controls on loss. Prove with real streams
and scripted pinned routes including rotated tokens, malformed family,
ambiguous loss and 166. No C, service or codec edits. Send CLI method
signature early; share common checks instead of copying the old loop.

## 032-179 Native service admission

Slice. Own `src/service/mod.rs`, `src/service/hooks.rs`, new
`src/service/hooks/native.rs` and submodules, `tests/service/` native
cases. Start tag 12 refusal and `Service::event`. Implement Admit and
history Control using one checked route: exact engine via `event`, true
absence via `HistoryAccess`, never fallback after failure. Validate literal
settings and original target. Expose shared `Call::admit_native(&mut self,
&Hook,&Prior) -> Result<squeal_hooks::Reply,Refusal>` for private too.
Require 162 compare_prior against locally resolved consumer and same
quiescent receipt pin, terminal rechecks, and 159 `fast_after_leave` only
with matched local mark. Route supported engine events and paired history
collection. Refuse unimplemented history decisions and non-guarded Slow
until the after-record driver exists (no double writes). Controls only on
exact original epoch. Encode in scope, no output waits. Prove real tag 12
prior, settings, generation, same-ms replacement, engine arrival and vote
races. 180 owns preludes separately. Keep the join points explicit.

## 032-180 Native prelude actions

Slice. Own new `src/service/hooks/prelude.rs` and submodules, one declaration
in `hooks.rs`, `tests/service/` prelude cases. Implement shared
`Call::prelude(&mut self, &Hook, &Operation, eligible: bool) -> Result<native::Reply,Refusal>`
for Preflight (162 snapshot), Leave (existing real child) and RecordWait
(registered eligible required main only). Eligibility is a trusted owner
preflight launch decision, never client input; separate it from record
policy. No Git under private lifetime. Reuse 120 policy-only check
without waiting for results, before budget; no work for guards, absent,
wrong harness or no required tier. Use 162 stamped writes, exact durable
turn and receipt, 160 history guard at mutation, return committed stamp
only, advance fence. No waits, report, engine launch or subsequent drive.
Prove owner parity in live, peer and private scopes, authority loss,
no required groups, full holds, stale and ambiguous writes. No change to
Slow, dispatch, child or codec. Tell coordinator the exact no-op replies.

## 032-181 Private admission

Slice. Own `src/socket/pair/child.rs`, new `src/service/private.rs` and
its module declaration, focused private pair tests. Start 151 inherited
handler. Parse exactly one tag 12 operation using 149, literal identity
and original settings, expiry on both packets, no second Prepare or
Pending. Bind 160 `Private::with_call` to 142 private ownership. Provide
a narrow callback seam for later 179/180 driver join, unavailable by
default until integrated. For a held reply suspend exact pin/report,
release lifetime before sending, consume only matching same-pair verdict
with exact operation/settings/hook/report, 159 marked departure with
advanced fence. Close on all other exits. No lifetime across Git or
output, side effects on malformed request or retry on uncertainty.
Exercise private real owners with injected test decisions, accepted,
rejected, expiry, lost output and intervening server. Preserve CLI
default build, no new listener, no changes to 149/151 parent or service
admission. Explain how preflight can precede opening the private owner.

## 032-182 History effect fences

Slice. Own `src/service/hooks/drive/effects.rs` and focused tests in
`tests/service/control*`. Join 160 MainGuard to history-dependent
immediate, immediate-reserved and silent jobs at the actual mutation,
without trusting a prior read. Preserve live decisions and original
turn, receipt, ambiguity, loss and recheck semantics. Held votes still
compare original priors, not later presence. Distinguish independent
lifecycle work (e.g. unconditional ResetPrompt) from dependent effects
if required. Inspect for bypasses and report; don't edit sibling drivers.
Test original peer and private authority, heartbeat or stop movement
between recheck and write, rejection retaining payment, change after
accepted output not voiding an otherwise valid vote. No new wire, history
policy, launcher, engine work or retries. Keep original tests meaningful.

## 032-183 Trusted observer cut

Use /researcher. Own `research/wave-7-observer.md` only. Challenge this
plan before implementation: dedicated trusted scratch event child keeps
H Slow progress in memory without locks across sleep/Git. On first
service arrival, publish a one-time bounded progress digest and fresh
random secret commitment in scratch Main via short private ownership
**before** release; arriving owner consumes ref once, verifying bound
payload, same boot and elapsed time. No CLI-supplied progress, no public
listener. Test a service winning ownership before checkpoint, forgery,
substitution, crash/replay and same-ms handoff. Compare a static one-use
verification key registered with RecordWait and direct challenge to the
child at first admission (no new write on each poll) or a simpler safe
solution. Account for D3, allowed dependencies, 151's two-second limit,
trust of same-user scratch binaries, and service already serving a peer.
Provide a minimal experiment and concrete split resolving or explicitly
rejecting the plan, not a resurvey of 153/167. 1200 words maximum, no
product code, live stores or verdict.

## 032-184 Trusted launch decision

Slice. Start 146 `Git::preflight` and `History::commit_legacy`. Own new
`src/service/preflight.rs` plus module declaration, narrow `src/receipts/private.rs`
accessor if necessary, focused preflight tests. Expose pub(crate) trusted
launch eligibility before native Preflight acquisition at a peer or a
private child, consuming literal checked Settings and the original budget.
Live engine skips launch. Stopped, Fresh and Open are distinct. Git outside
private lifetime, owner/map lock, temp for other work and SQL. For legacy
changes only, admit a fresh inactive-root owner **after** Git, recheck
root inactivity and evidence, hold through submission and fence/drain on
loss. No replay. Detect intervening owner, root, heartbeat, stop and
replacement. Handle zero-byte initial scratch/Main explicitly without
creating eligibility for events requiring a prior store. Return a checked
decision for comparison with the later 160 call; no caller-supplied
truth. Test ordinary and until-start, stale/equal prints, late ownership,
unsafe path and ambiguous/failed change. No launcher, pair, dispatch or
prelude changes. Tell coordinator exact active-root and child APIs.

## 032-185 Native registration budget

Slice. Start H `src/shell/output.rs::cap`, own that file, `src/shell/mod.rs`,
new sibling shell modules and focused shell tests. Expose a pure function
for D 175 to supply the actual UTF-16 budget to registration rendering
**before** payment. Inputs: harness, normalized Prepare (event, skill and
command), stored primer bit. Return precise room for the header before
primer and skill; use actual H primer and preserve ordinary `with_tail`
behavior incl shim limits. Codex 8000, Antigravity 10000, Claude no shell
cut, but shared 10k. Respect startup vs child start vs resume, missing
prompt and later tool repeat. Share skill-line formatting. Address any
ambiguity when raw Entry is unavailable rather than guessing greater
space. Prove ordinary bytes unchanged, astral, exact fit ±1, long skill
and command, primer present/absent and fallback refusal via actual shell
render. Compare TS; no D9 or public contract change. Report API and Stop
limits separately (no skill on block, additional policy text in D). 177
owns header overflow; no header, protocol or D edits.

## 032-186 Seed before launch

Slice. Start D `src/service/hooks/lifecycle.rs` and `src/lifecycle/client.rs`.
Replace inactive `Down::default` at tag 11 Open with real 146 History::seed,
including offline acquisition via a new `open_*` wrapper obtaining the
original &ServerGuard during the scoped socketpair callback. Own those
files, exports in `lifecycle/mod.rs`, `socket/lifecycle.rs`, `hook_registration/mod.rs`
and focused lifecycle/registration tests. Keep existing API callers building.
Use 160's peer presence or exact root absence under transition exclusion.
Do not run Git here: 184 preflight is separate. Recheck evidence before
writes, supply 146 MainGuard in actual seed transaction, no owner locks
across external work. Preserve live/Kept, no usable store, End, before-ensure
ordering, no launch from failed evidence. Test until-start, no-stop grace,
late/changed beats and evidence races with actual private and peer owners;
check first stamped snapshot, guard and debt, no false proof of launch.
Do not change CLI yet: relay exact replacement for 108 `Client::open` and
131 `debt` assertion. Coordinate overlapping module declarations only.

## 032-187 Native target selection

Slice. Start `rust/crates/squeal-cli/src/hook/engine.rs::Existing`. Own
that file, new engine helpers, focused CLI engine tests, and **only** the
D `tests/hook_process/command.rs` fixture launcher to pass 151 pair entry
through via exec without counting a launch. Supply a checked selection
for 161 using literal `Root`: confirmed absent, pinned Ready + no root,
or pinned Ready + exact active engine id. No inactive route on Starting,
retirement, unsafe/malformed socket, timeout, lost service, changed pin or
ambiguous reply. Initial registration may move from absence to the first
pinned service, never rebind. Support pinning across separate operations
(prelude, 113 Open, ensure and admission). Preserve old caller semantics
until 178 join. No mutations or retry behind lookup. Test absent vs peer,
linked roots, engine arrival and turnover, unsafe socket, invalid Stats,
same id different service, private pair and gated inherited launch. Never
log session or secrets. No provider, invocation, pair, waiting policy or
service edits. Send CLI plan seam early.

## Observers and admission

Read 123, 134, 153, 167, 169, 171 and 183 in `research/wave-7-*.md`
as relevant. Still D12 Wave 7, no shipping launcher or persistent auxiliary
service. Paths below relative to D unless otherwise noted. After 173, use
`observe_with` for live reads; 182 guards historical immediate writes.
Driver workers exercise `HistoryAccess` and `Private::with_call` directly
without editing dispatch. New internal modules may add their declaration
in `src/lib.rs`; gate unused integration-only seams narrowly with a reason
and identify them for removal. No new dependencies. Keep progress private
to the observer, never rebind an admitted waiter, claim, report or vote.
The private process keeps unfinished work without holding lifetime across
sleep, Git or output. The first Ready service may take authenticated
unfinished work exactly once; a peer already present keeps it in memory
without first binding a retiring history receipt. This is separate from
151's terminal call. A confirmed RecordWait is not a progress credential.

## 032-188 Fresh through settlement

Repair at D `src/registration/drive.rs::control`. Own registration owner
and tests, focused `tests/service/slow/movement.rs` and helpers. 173 proves
provider ordering but records another cut: while result journal ack is
outstanding (`running && pending && !executing`), Fresh becomes Confirm,
refuses before sampling presence, losing a required hold. Test first with
173's gated stall, then release **after** owner receives Fresh. Keep the
single Fresh request alive through this transition under original deadline,
check renewed evidence, don't wait for busy JS. Distinguish an actual
flight, result publication, stale/changed input and failed journal. Preserve
125/136/165 Confirm, exclusivity, 168 publication order and authority
rechecks. No driver retries, timeout smoothing, downgrades or new waits
inside SQL. Prove refusal/expiry on lost evidence, no starvation; run
mixed_flight, published, confirmation, registration, focused Slow driver
and ignored `hook_process` endings both orders with matching CLI. Tell me
if another cut remains. No policy, CLI or engine edits without asking.

## 032-189 Unbound policy state

Slice. Own H `src/stop/slow.rs`, submodules, `src/stop/mod.rs` exports and
focused tests. Start `Slow::poll`. Provide a small typed snapshot of
**unfinished** pre-endpoint Slow progress for 183's trusted observer and
checked restoration to the actual local receipt turn; no public wire or
store change. Export by consuming machine; reject terminal, malformed,
excess, time reversal, impossible phases and duplicates. Bind original
start, mode, accepted handoff, time spent, exact wait and asked names.
Retain 1024 names/256 KiB bounds, no truncation. Git head/failure cache,
133, 191 nonce and elapsed-clock proof belong to D. Do not copy policy
logic or alter existing TS-facing clocks. Prove uninterrupted vs moved
153 cases, skipped name without endpoint, handoff accepted before Git,
continuous Down/interruption, remaining deadlines, late and invalid
progress. Give API and precise constraints for D decoder; no claims of
authentication, live evidence, public launch or exact-once effects.

## 032-190 Observer time

Slice. Own D `src/observer_time.rs`, submodules, declaration and tests.
Implement the **local** clock proof for 183's trusted observer across
processes, not a wire protocol. One owner captures monotonic origin and
wall epoch, charges setup already elapsed from normalized hook start
(no credit for future), deadline, Git, sleep, handoff and transit. Return
validated local epoch and Instant anchor/deadline without double charge.
Linux and macOS: prove comparable monotonic ticks, check boot and time
namespace where applicable. A verified live child challenge may constrain
the boot assumption; document exact limits and avoid deployment-specific
paths. Refuse missing, mismatched, overflow, backwards or expired evidence.
Use existing dependencies; isolate and justify any unavoidable unsafe as
D2 requires. Test real child crossing and injected clock edge cases,
distinguish untested platforms. No edits to Step, hook dates, signatures,
wire or lifetime, no global clock overrides or waiting in SQL. Relay the
minimal typed evidence for the 192 binding and later service join.

## 032-191 Handoff identity

Slice. Own D `src/consumers/`, `src/settlement/turn.rs` **End branch only**
and focused handoff tests. Follow leaving.rs. Every Main End with handoff
must mint separate private evidence even for identical idle bytes at the
same millisecond. Capture via `Pin::handoff_stamp(tx)` in same snapshot,
check original via `stamp.current(tx, &pin)` at subsequent admission and
effects, expose comparison parts needed for trusted transfer. Preserve on
Trim and retained guards. Invalidate on no-handoff End, takeover, cleanup
and replacement, including held and linked paths. Keep 133 unchanged on
End so a waiting poll awaiting its first handoff remains eligible. No D3
change. Prove missing/malformed evidence, rollback, equal-ms replacement,
Trim and active transitions using actual writers and settlement. Document
any fixture-only raw slot bypasses. 192 adds stamped issue in a separate
module, no act/apply overlap. I own scratch marker v4 before relying on
new writer behavior. No driver edits or tag changes.

## 032-192 One-use observer issue

Slice. Own D `src/settlement/observer.rs`, submodules, declaration in
`settlement/mod.rs`, focused new tests. Follow 183 and existing
`record_wait_stamped`. Private observer only: commit registration-wide
RecordWait and **two** distinct secret commitments in one guarded Main
submission. No key from CLI, no mutation in a read-only check. Reuse
writer/turn checks, ambiguity and quiescence. Return secrets only on
confirmed commit. 32 fixed ≤1 KiB scratch `dev.*` slots per clone with
safe expiry/reap. Store digests, never raw event/env/secrets. Input exact
fixed binding digest supplied by trusted later join. Provide consume by
first secret and binding in an immediate tx returning second commitment
for 193 only on confirmed commit; private terminal consumption must also
be possible. Reject forged, malformed, mismatched, rollback, stale pin,
ABA, excess and unavailable state. Test replay, lost acknowledgment,
concurrent claims, wrong root, deadline and quota. No polling writes, no
schema, wire, registration, service or actor edits. Tell me where binding
and cleanup are verified and supply precise API. 191 owns End.

## 032-193 Observer admission challenge

Slice. Own D `src/observer_proof.rs`, submodules, declaration and tests.
Implement only 183's bounded single-use **in-memory** challenge and
transcript primitives. Direct trusted owner freezes progress bytes and
binding plus server (domain-separated length frames, SHA-256); expose
typed opening digest, echo comparison, fresh nonce, final check. After a
confirmed 192 consume, pin second commitment and original digest to
one random challenge, max 32, min(original expiry, one 2s budget), no
retained full settings or progress if hashes suffice. Atomically take
before validating finish. Never log material, never restore or retry;
no locks around input or callbacks. Keep types narrow with checked
bounds and exact canonical framing, no handwritten signature scheme.
Realistic gated tests: replay, concurrent finish, swapped transcript,
changed server, reused nonce, lost/forged opening, expiry, cancellation,
excess. Document assumptions from 183 and required verification order.
No socket, handler, clock, DB or CLI edits. Relay digest and primitive
shapes early; 192 supplies random a,b and commits H(a),H(b).

## 032-194 Before without engine

Slice. Own D `src/service/hooks/drive/before.rs`, `before/`, focused
`tests/service/before*`. Use 160, 173, 182. Read 123 loss cuts. On true
peer or private history alone do not request Fresh, launch, execute Git,
spend a current command denial or promote historical results. Preserve
per-harness ordinary resume and command miss behavior; edit peek may
deny exactly observed untold PASS→FAIL without claiming live currency.
Use `Mode::History`, endpoint false, original policy and guards. Keep
live behavior, tests, idle/hold/leave semantics, ambiguous loss, positive
and negative votes. Prove both checked history paths, new versus existing
failure, no-current command, lost output then next two boundaries,
expiry and movement. Do not route from native.rs yet, invent presence,
retry or fork a second policy. Report missing housekeeping, warning or
status behavior and integration conditions. No shared fixture edits
without coordination.

## 032-195 Idle without engine

Slice. Own D `src/service/hooks/drive/idle.rs`, `idle/`, focused
`tests/service/idle*`. Use 160, 173, 182 and 129. Supply one **unbound**
Claude idle observation on a checked historical Call after registration.
Return either terminal Reply on this owner or a typed delay with no
retained receipt/pin (not private Pending); caller owns original entry,
116 lock, g/133 continuity, sleep and cancellation. Rebuild scope each
step, only confirmed guarded Trim changes it, reserve and recheck Wake,
never pay on loss. Timeout TouchSeen only within original limits. Support
immediate historical End (interrupt, abort, guarded) with correct scope
and no handoff. No Fresh, nudge, wait, launch, Git, lifetime across host
output or fallback. Reuse live decision machinery. Test actual peer and
private owners, idle vs active, keys, refinement, turn loss, movement,
timeout, rejected and accepted wake. Provide API and any cancellation
seam needed. No new wire, lookup, grace or dispatch changes.

## 032-196 First Stop admission challenge

Use /researcher. Own `research/wave-7-envelope.md` only. Read 169 and
177. Challenge the plan to admit a side-inclusive, header-only 177
registration in Main immediately before committing missing-main Fast,
then run policy/Stop reasons and host output normally. Give one minimal
case where this **still** loses an action (real policy or stopped suffix,
UTF-16, shell wrapping or partial commit), and propose an exact earlier
cut. Compare staging an unpaid provisional seed vs previewing the whole
report on unchanged facts. Preserve TS immediate no-debt effects after
valid admission even on broken pipe, 172 absence, policy order, actual
side priors and no replacement of the seed. Compare a compact fallback
when whole unbounded names cannot fit, preserving remedy and action.
Bound the investigation to concrete options in the existing architecture;
no SQL around external I/O or pretending cross-store atomicity. Use a
small disposable scratch or pure formatter probe. No product edits or
verdict. 1200 words maximum.

## 032-197 Trusted native dispatch

Slice. Start D `src/service/hooks/native.rs::native` and `src/socket/pair/child.rs`.
Own both, `src/service/private.rs`, relevant NOTES, focused tests in
`tests/pair*` and `tests/service/native*`, remove provisional dead code
attributes in `service/mod.rs` and `hooks/prelude.rs`. Join 179,180,181,184.
Only Preflight runs trusted 184 eligibility and conditional Git; recompare
in actual Call before 180. Engine event_encoded with exact settings vs
HistoryAccess::admit, no fallback on failure. Leave and RecordWait go
straight to current authority, eligible false; private owner via 181
Access with `Child::Initial` only on proven zero Main Start, else same
184 owner or direct non-preflight Private::open. Admit invokes 179 once,
Route::Private in child, no private Pending, vote with exact suspended
pair. No new history decisions or Slow admission yet. Test socket and
actual executable private pair, stale epoch, turnover, malicious family,
stopped vs eligible, registration before launch, loss and verdict. Flag
any pin gap in prelude packets; don't silently change codec or two-second
limits. No CLI, lifecycle or semantic driver edits.

## 032-198 Prompt and tool history

Slice. Own D `src/service/hooks/drive/boundary/ordinary.rs`, its new
submodules, focused `tests/service/boundary*` tests, narrow guarded open
helper in `src/hook_registration/mod.rs` adjacent to `open`. Use 160,173,
175,182,185 and 186. Extend ordinary Prompt/Tool at actual peer and
private owners: missing eligible Open, guarded Repeat on owed only, paid
ResetPrompt before held news, initial idle retained on loss and next two
boundaries. Distinguish stale launch eligibility from no launch. Use
146 `after` with Skipped for confirmed skipped, never synthesize launch,
unavailability or warning; report any producer gap. Endpoint false,
Mode::History, no command denial, nudge, discovery, authority downgrade,
fresh claim or hidden debt. Verify MainGuard inside lifecycle registration
as well as effect jobs; retain exact stored primer, absence and original
prior. Test policy, until-start, stale evidence, loss, same-ms replacement,
recorded vs known results and no duplicate edit evidence. No Fast,
service dispatch, CLI or shims edits. Call shared driver in fixtures;
coordinator joins dispatch.

## 032-199 Native CLI route

Slice. Own `rust/crates/squeal-cli/src/hook/provider.rs`, its helpers,
CLI tests and removal of 187 Selection provisional allow attributes in
`hook/engine.rs`. Start 178 `Provider::prepare`, 187 lookup/owner, 186
`lifecycle::open_seeded`. Join 161 for nonwaiting native events only.
One normalized admission, trusted Launch Preflight only before an eligible
ensure, real-child Leave **before** that check, absent child silent,
paired Open and exact Kept/g, eligible stale startup without store ensures
only, suppressed launch still admits valid history. Preserve registered
prompt no-launch, eligible missing prompt register first, Tool, Before,
quiet, fork, End and Interrupt contracts (123). For no-launch compare
local 162 read-only stamp, not a gratuitous legacy write. Require same
Ready, active engine and literal root, no Stats as authority, no launch
on refusal, no retry after ambiguity. Keep existing Wait and Slow on
178 legacy binding until observer join (I expose `Admission::legacy`).
Test using focused scripted CLI fixtures; 197 supplies service dispatch
separately. Do not silently downgrade settings, weaken existing assertions,
or edit D process probes; relay expected changes. No public launcher.

## First Stop and handoff cuts

Read `research/wave-7-{envelope,debtless,arrival,observer,down}.md` for
these cuts. 196 shows one unit of overflow loses the remedy. Protect the
entire reply before opening a missing main, not just registration. Keep
one seed, no ordinary debt and no second decision after commit. 201–204
supply independent parts, not service assembly. 205 begins with a real
registered consumer only. D paths unless stated. Send signatures early.
Use private, narrow seams and direct fixture tests for pending joins. No
schema, published transport, TS or shipping changes. Common checks above.

## 032-200 Slow handoff cuts

Repair. Start `src/service/hooks/drive/slow.rs::decide`. Own it, `slow/`,
the Slow state in `drive/step.rs`, focused `tests/service/slow*` except
188's journal cut in `movement.rs`. 191 protects every End independently
of 133. Retain the **first accepted** nonce with Slow, not the last read.
Require it on later polls, before requesting a group and in TakeHold's
actual tx. Capture with the observation: if needed own an additive stamp
in `src/stop_facts/guard.rs` and narrow accessor. No extra RecordWait.
Preserve tentative 157 movement, Trim, handoff after initial park, and
cancellation. At f299509d97 service:: 26/22, 177 passed, only
`expired_handoff_budget_does_not_restart_on_dispatch` failed at slow.rs:163
(non-silent). Prove why with a deterministic cut (try movement on the
expired no-handoff observation); fix without delaying legitimate handoffs,
weakening tests, sleeping, retrying writes or skipping RecordWait. Test
same-ms replacement including before TakeHold, stale handoff and original
expiry on both Node orders. Preserve live driver API. No history or wire
assembly yet; send the extension point for restoring 189.

## 032-201 Fast envelope

Repair. Own D `src/stop_text/`, `src/service/hooks/drive/fast/output.rs`,
focused Stop text and envelope tests. Start `stop_text::fast`. Factor
one pure whole-envelope admission: subtract ordered policy reasons,
separators and stopped notice once; render the exact registration via a
closure given remaining UTF-16 room only when called for. Check final
host text, including Codex 8000, Antigravity 10000 and shared registration
cap, preserve Claude behavior. No primer on Stop. Apply the same guard
before holding or paying a normal combined Fast delta or spending a count.
Preserve Pi/OpenCode, child suppression and the actual block vs context
choice. Refuse rather than clip paid data. Do not lose a policy reason or
acknowledge omitted news; flag irreducible overflow for D15. Test 196
cuts through H shell, policy-only, news-only, visible sides, stopped,
non-BMP, count and held-vote loss. No registration, lifecycle or policy
changes. 205 owns `fast.rs` and `fast/decide.rs`; request any necessary
fixture declaration, don't edit another driver's tests.

## 032-202 First Stop side evidence

Slice. Start D `src/stop_facts/side.rs::probe`, `src/surfaces/stop.rs`.
Own side.rs and `src/surfaces/` plus focused side tests. Expose bounded
owned decision evidence from 176 `StopSides` plans before Main: what
would be open, newly over, blocking, required and untold **after these
seeds**, including the code bound, passes and awaited. Resolve the real
bound externally and compare inside Main if needed. Reuse 115/89 decision
logic, not a second heuristic. Render the original command. Provide
comparison before submission for changed producer evidence, not just the
destination CAS. No side transaction around Main, no dummy committed pin,
no temporary write for projection, no paying newer inputs. Show prospective
vs actual post-registration facts, changes behind caps, stale/failure,
missing and empty stores. Retain 176 writer order. No edits to
`lifecycle/sides.rs`, `stop_facts/guard.rs`, `hook_read`, `hook_view`,
Fast or settlement. Tell 204 how to derive the evidence from `&StopSides`
and the coordinator how to attach it to `Facts` inside the Main job.

## 032-203 First Stop projection

Slice. Start `src/hook_view/mod.rs::Cut::project_with_external` and
`src/hook_read/project.rs::Prepared::read`. Own both module trees and
focused projection tests. Factor the transaction-local main decision for
an uncommitted newly opened real pin, without requiring read access to a
committed pin. Prepare owned Send inputs outside SQL: live Fresh cut
then presence or explicit witnessed RecordedStop, policy, environment,
command and display. Reuse the same durable closure, test and withdrawal
checks, recorded proof, revision, known, turn, code bound and view logic.
Give the eventual registration writer a closure over `Facts`, status,
original External and display with no filesystem or external waits in SQL.
Supply final pre-submit recheck and Main guard; no downgrade after failed
Fresh. Compare against existing readers on a real initialized scratch;
prove mismatched revision, unobserved edit and rollback. No side planning,
registration, Fast or policy changes. 202 supplies side evidence separately;
allow attaching it before decision. Send exact typed seam and where to
compare the original captured seed, including provenance and time.

## 032-204 First Stop lifecycle

Slice. Own D `src/lifecycle/{open,sides}.rs`, new helper modules, narrow
`src/consumers/mod.rs` unfinished-generation check and new focused tests.
Start `Owner::open` and `StopSides::register`. Provide a dedicated guarded
first registration under exclusion: original 172 absence through drain,
plan 176, read-only preparation callback on `&StopSides`, then one Main
job checking original absence, `Mode::AtStop` seed and exact decision
callback on (tx, real opened pin, seed data, lines). Error rolls back.
Apply only frozen sides, save lines, bind and return prepared output after
success. Make a partially committed generation unusable through restart
(e.g. private scratch marker set at end of first Main job and cleared in
final lines job; no migration/replay). Check all recovery readers. Prove
rollback, same-ms ABA, side conflict after Main, crash prefixes, stale or
malformed marker, normal restoration and EPIPE after success. Preserve
ordinary opens, no cross-store atomicity claim. Do not wire Fast, edit
hook_registration or remove existing callers yet. Send API including how
202 and 203 prepare checks and return the exact reply. 198 owns client
and mod exports. Flag any other file needed before editing.

## 032-205 Historical Fast

Slice. Own D `src/service/hooks/drive/fast.rs`, `fast/{observe,decide,child}.rs`,
new history helper and `tests/service/fast*`. 201 owns output. Start
`drive_step`: use the same H state and decisions for registered Fast
on a peer or private historical Call. 143/170/174 RecordedStop, endpoint
false, guarded effects, no current claim or nudge. Confirm ordinary launch
suppression; quiet needs no ensure. Retain marked child and fork rules,
policy order, truth of unknowns and full guarded End behavior. For history
only expose a typed no-effect delay or bounded ReadTree request **before**
terminal admission, no private Pending. Caller later drops lifetime,
sleeps or uses 146 Git, compares 133/Leave again and reenters with the
original clock and cached result. Never transport a receipt/decision or
trust CLI input; no second Leave. Prove real owner paths, quiet, requested
stop with pending work, recorded pass/failure, held output refusal and
next two boundaries. Keep existing Live callers. Do not touch wire,
dispatch, CLI, missing-main registration or the live absence table.
Describe conditions for safe reentry and pinning.

## 032-206 Observer challenge

Use /researcher. Own `research/wave-7-contention.md` only. Challenge
183's plan as implemented so far. 142 invalidates suspended output on
every private lifetime acquisition. Can a parallel private Slow observer
reopening to poll every 250 ms repeatedly invalidate legitimate votes,
or starve Fast launch? Check the smallest realistic case with disposable
scratch and bounded gates; separate actual from synthetic. Look for a
simpler alternative to repeated private opens: no-effect read-only hints
while waiting, verified terminal reobservation and direct first service
contact, no independent trusted client or progress mutation. Consider
Trim, same-ms End, stale heartbeat, active engine disappearing between
polls, time namespace, cancellation and hung output. Recommend one safe
ownership split for Slow, and whether it applies to Idle and short Fast.
No weaker movement checks, DB waits, persistent service, polling writes,
new dependencies, signing scheme or replay. State D15 evidence and gaps,
not a verdict. 1200 words maximum. Do not modify product code.

## 032-207 Observer transcript

Slice. Own D `src/observer_data.rs`, its submodules and declaration in
`src/lib.rs`, focused tests. Join 189–193 **data only**, no dispatch,
service, CLI or protocol changes. Start with `observer_proof::Binding`.
Expose canonical original event evidence for 192 issue, consume and 193
challenge: clone/build, literal settings, normalized main Slow hook,
policy, g, durable turn, all clock fields and derived expiry. Expose bounded
progress bytes: exact 189 phase and fields, Git untried/failed/clean,
accepted 191 stamp parts and freeze tick. Reject noncanonical or impossible
encodings before use; bound arrays and byte allocations before copying.
No truncation; leave room for actual frame overhead or reject. Verify
comparison with an actual handoff stamp, never construct authority from
bytes. Provide receiver verification order including `Evidence::resume`
and `SlowProgress::restore` against new facts. Never accept progress or
secrets from ordinary calls, never log settings or credentials. Prove
changed fields, foreign time, replay boundaries, same-ms End and exact
limits. If needed change only `Settings::params` visibility in
`src/socket/message/settings.rs` to pub(crate) for canonical settings.
Send the minimal API and how the actual later frame will carry it.

## Next joins after 199

197/199 found two gaps. The client compares Leave **after** it may have
marked a replacement. Preflight can clear a stop even after an observed
engine disappears. And 186 Open can replace a newer generation. Compare at
selection and **before** mutation. The private development protocol is not
a change to the frozen TS wire; do not touch the JS tags or public launcher.
Use existing validated stamps for comparison only. Disjoint ownership below.

## 032-208 Pin native preludes

Repair. Start `D/src/service/hooks/native.rs` and C
`squeal-cli/src/hook/provider/native.rs::prelude`. Own tag 12 Preflight,
Leave and RecordWait only: `socket/native`, `invocation/native`,
`service/{preflight,hooks/prelude,hooks/native,private}`, `socket/pair/child`,
C native provider and matching tests. Carry the selected engine id or
required engine absence into all three. Check before Git/legacy change
and again in actual dispatch. Leave and RecordWait must require the
original registered generation and turn, compare before mutation, use the
same 162 checked turn in the job. No old unpinned mutation variant. Do not
allow a private engine or stamp with fabricated leave. Keep first service
contact possible before selection. No downgrade after loss. Preserve paired
and ordinary admission. Show rejection without changed slots on engine
replacement, retirement, same-ms renew and turn movement, plus real child
order. Adapt necessary constructors mechanically and list them. No Open,
observer, lifecycle, history policy or process test changes. Send interface
and any remaining history-epoch issue.

## 032-209 Guard Open

Repair. Start `D/src/lifecycle/open.rs::Owner::open`. Provide a native
Open that compares 162 generation/turn or 172 original absence under
exclusion **before** revoke or kept return, then again at the actual
immediate Main write. Require same harness, literal settings, exact
engine id or explicit absence under transition exclusion, and (if named)
prior peer history epoch. Keep deliberate startup/resume sweep and
compact/reload behavior. Supply the checked server and offline entry points
for later tag 11 wiring. Own `src/lifecycle/{client,mod,open}.rs`,
`src/hook_registration/mod.rs`, `src/service/hooks/lifecycle.rs`,
`src/consumers/absence.rs` if needed for checked comparison fields, optional
new helpers and focused tests. 204 only adds first_stop there; do not touch
that path. Keep existing APIs building. **No wire or CLI changes** yet.
Prove turn lost in drain, replacement before kept/sweep, absent ABA,
engine replacement, and an unchanged linked session on rejection. No CAS
from a later observation, or replay. Tell coordinator the exact fields to
carry and comparison order; note whether shared session sweep needs more.

## 032-210 No-engine process proof

Test slice. Own `D/tests/hook_process/history.rs`, its children, and
only the new declaration in `tests/hook_process.rs`. Reuse 131 and its
NOTES. Exercise the actual 199 CLI, 197 service and inherited child on
initialized scratch after shutdown and with only the peer engine alive.
Prove paid prompt never launches, missing interactive registers before
allowed ensure, Before edit peek and command non-spend, stopped Tool,
Interrupt or Antigravity guarded End. Include a lost stream, next two
boundaries, retained peer, durable slots and no launch/engine creation
where expected. Explicit private marks only, no guessed Down. Compare to
TS, 194/195/198 notes and 0.1.811; no invented current claim. Prove a
missing action with a focused isolated case before assuming stale fixtures.
If blocked send the first actual wrong observation and a reproducible test;
keep the correct expectation. Do not change product, CI, existing tests,
Fast/Slow or Claude Wait. Both matching CLI + allocator daemon pairings,
serial ignored tests; avoid duplicating unrelated checks.

## 032-211 Idle selection before ownership

Slice. Start D `src/service/hooks/drive/idle/history.rs`. Own idle driver
and new focused tests only. Factor a read-only selection for the 195
Claude Wait loop when no service is present. Using the original g/turn,
policy, time and registration, inspect durable idle inventory with the
same 129 rules and decide **only** whether a terminal or Trim observation
is needed. No SQL writes, lock invalidation, private acquisition, Git,
heartbeat-based authority, reservations or retained decisions. On timeout
request real Seen. On a hint require 195 guarded reobservation from
scratch, never use it for an effect. If a truly empty poll can be excluded
by a cheaper safe hint use that. Ensure no missed rekey on K→L→K, stale
news, partial identity, first failures, unknowns, null history, prompt
and simultaneous engine arrival. Test against real 195 calls and 116 lock.
Caller owns re-selection each poll and cancellation. Send minimal interface,
limits and any unavoidable gap. No dispatch, CLI or protocol changes.

## Unbound observation, after 206

Read `research/wave-7-{arrival,observer,contention}.md`. 206's real
RecordWait during Git defeats Fast launch; 142 must still reject any
intervening lifetime owner. Serialize private *entry* where safe, keep
Quiet hints free of ownership. One trusted observer per Slow. Before
binding only, a private observer can move to the first Ready via 192/193.
A peer epoch is not an engine. A clone-local, bounded checkout can outlive
that inactive registration **only before binding**; it owns observations,
not receipts, and compares actual g, turn and accepted handoff every time.
A Poll waits on the client, not the socket lane. No polling writes. No
service, writer, or private capability survives in the CLI. Keep these
slices independently testable. Avoid new dependencies and new D3 formats.

## 032-212 Order private entry

Repair. Own `D/src/launch` private admission helper and focused process
tests. Start `guard.rs` and read 206. Demonstrate and prevent Slow
RecordWait/issue taking lifetime during private Fast preflight Git. Provide
a bounded cross-process private entry guard: serialize before lifetime
acquisition (e.g. advisory lock on the checked private scratch directory,
not a database, launch claim, witness or lifetime). Release on cancellation,
death or return, never inherit to Git. No lifetime across Git. No waiting
on orphan files or holding admission across arbitrary output, no polling
writes. Require same deadline including time spent waiting. Contention
before any operation is not permission to retarget an ambiguous call.
Real launch and other lifetime grants must still invalidate a suspension.
Prove Git barrier, death and delayed launch, revisit the 500 ms Fast record
window, and report any remaining failure. Do not edit `service/preflight`,
`private`, CLI, paired transport, scratch layout, or bypass 142. Give
coordinator a minimal callable guard to put outside both private dispatch
and observer issue. Do not claim to fix a slow consumer blocking its vote.

## 032-213 Unbound service waits

Slice. Start D `service/hooks/drive/fast/absent.rs` and 127's cancel
ordering. Own new `src/service/unbound.rs`, children and its module
declaration only in `service/mod.rs`. Provide one bounded service-local
checkout table generic over unfinished progress, separate from a retiring
engine or peer. Pin literal Settings, harness/session/agent and absolute
expiry, retain original Prepare privately; no caller progress. Opaque random
WaitId, rotate on every park. Reserve capacity before mutation. Max 32
including checked-out entries, checked bounds for payloads as in 189/207.
No eviction of active work. A lost checkout ends on drop. One Cancel can
win against a checked-out Poll, even before reservation, until a synchronous
win for effect or terminal binding. No map lock over callbacks, entropy,
work or expiry cleanup of external resources. Show duplicate polls, stale
ids, wrong identity, expiry, cancellation at barriers, capacity under
checkout, service replacement and dropped replies. No wire, registry,
engine, dispatch or CLI. Send API including how to spend before a handoff
into live 127 and how to park after a committed Trim without replay.

## 032-214 Historical Slow and live resumption

Slice. Start `D/src/service/hooks/drive/slow.rs::decide`. Own Slow driver,
`drive/step.rs`, focused Slow tests. 200 joined: reuse 191 first accepted
stamp, not latest. Expose one unbound historical step for the trusted
observer under checked peer or private Call. Use `Mode::RecordedStop`,
endpoint false, preserve asked/elapsed/Down and policy, verify movement
before retaining progress. Return local delay or Git probe for caller
outside ownership, terminal silent or guarded TakeHold. For private
terminal let caller supply the 192 burn + optional hold writer in place of
immediate, never burn separately; recheck held evidence inside tx. Use
143 paired same-revision news after hold, or original fallback. Supply
live admission of already authenticated progress with original clock,
accepted stamp, cached HEAD including failure and **local** turn, no second
RecordWait. Test 135 outage contrasts, 153 spent names and arrival before
budget, equal-ms End, changed policy/turn and lost votes. No private
Pending or delayed decision reused in a later Call. No observer transfer,
wire, CLI, dispatch, settlement or receipt changes. Send integration API.

## 032-215 Long private pair

Slice. Start `D/src/socket/pair.rs`. Own this module (except
`pair/child.rs`, 208), new submodule, `src/bin/squeal-dev.rs` entry and
new pair tests. Add a dedicated Slow observer inherited entry and parent
transport, sharing the small private pair machinery. Do not extend 151's
ordinary bounds. Accept only one native main unguarded Slow Prepare with
generation/turn expectation, never caller progress. Validate pair and
scratch as 151. Capture 190 clock before input. One absolute hour ceiling,
2 s initial read and bounded final output/verdict. EOF or cancellation
must stop sleep and prevent later effects; no lifetime or writers over
external waits. Supply a synchronous nonblocking cancellation check for
observer effects. No detached process, listener, raw inputs in logs or
credentials on argv. Child driver callback refuses until joined. Parent
must also support a terminal reply forwarding the first pinned Ready
route so controls stay there, not a second Prepare. Leave actual admission,
transfer, protocol changes and CLI wiring for later. Test initial timeout,
EOF, cancellation, child death, excess frames, reap and ordinary pair
isolation with short deterministic gates. Send minimal transport API and
remaining limits.

## Joining the checked entries

Use /worker and the common checks above unless specified. These are joins,
not new protocols where existing ones suffice. Prefer replacing the old path
to leaving parallel production flows. Keep each refusal final. Bring any
additional shared change here before editing. The coordinator will preserve
adjacent declarations and unrelated changes at integration. D = daemon,
C = CLI, H = hooks. Read `research/wave-7-{debtless,envelope}.md` for first
Stop and `research/wave-7-{observer,contention}.md` for the Slow transfer.

## 032-216 First Fast on an engine

Finish. Start D `service/hooks/drive/fast.rs::register`. Replace this
post-commit render with 201–204. Own Fast driver except history.rs,
FastState only in step.rs, focused first Fast tests. Narrow helper in
`settlement/turn.rs` and re-export if needed for immediate End/CountHold via
`Action::checked` on opening Main. Capture 172 before grace; carry through
148 parks and cancellation. Win once. Resolve any needed bounded Git outside
SQL. `FirstRequest::fresh`, `Owner::first_stop`, `decision_evidence`,
`plan.recheck`, `seed.decide` on actual pin, `facts.attach_sides`, poll
with original H machine/clock. Admit exact answer with 201, registration
news only for known failures, visible sides, no primer, confirmed scope only
with proof. Encode before commit. No report debt. Preserve guarded End,
count and nudge; no second decision after opening. Make decision reusable
with historical FirstPlan later. Prove real overflow rollback, unchanged
priors, ABA, paid loss followed by two boundaries and new fingerprint, and
pending grace. Avoid extending the old test-only injection to production.
No wire or private dispatch. Send historical join API and residual limits.

## 032-217 Private registered Fast

Finish. Own D `service/private.rs`, optional children, remove 205 allowance
in `service/hooks/drive/fast.rs` only, focused private tests. Dispatch 205
registered Fast and child stops on private tag 12. Start with `prepare`;
share validation, terminal encoding and suspension with immediate drivers.
Carry same hook, settings, Expected stamp, deadline and pause. On delay or
Git close Private first, then `pause.outside()` and `resume.reenter` under
new private authority. No Pending, no fresh launch, no second Leave or
mark, no voting on another owner. Do not retain lifetime over Git, delay
or output. Do not lock out Slow RecordWait during Fast's 500ms record
window. 212 provides an outer entry guard separately for preflight and
Slow issue. Check quiescence. Prove gated reentry after changed g/turn,
active and fork, paused real child, positive, veto and lost vote, exact
refusal and no writes on launch-eligible ordinary Stop. No peer dispatch,
missing main, CLI, wire or pair edits. Give coordinator a shared terminal
helper usable by 215 and 195.

## 032-218 Carry checked Open

Finish. Start C `hook/provider/native.rs::open` and D `lifecycle/client.rs`.
Wire 209 through native tag 11, server and private paths. Own those files,
D Open arms of socket message, lifecycle, Request, service dispatch, focused
tests and narrow absence codec. Retain the **original** presence or 172
absence before launch check (a direct validated Main read on a usable
store is fine). Compare against Preflight, never adopt a race. Require
original engine id or absence, pin server, literal settings, harness and
identity. Preserve zero-Main start and kept compact. Use `lifecycle_with`
and `open_offline_checked`; no unguarded native Open fallback or retry.
Do not change host tag 10, tag 12 or Fast. 219 adds independent observer
tags and adjacent declarations; coordinate touched files. No changes to
production TS or hook_process. Prove engine rotation, consumer replacement,
absent ABA, private-to-service and stale prior on real calls. Report any
remaining history epoch limitation. Keep matching fixture clients building;
no unguarded legacy tag 11 tuple on the production route.

## 032-219 Direct Slow transfer frames

Narrowed during implementation to the offline scratch codec only. Own D
`socket/message.rs`, settings split and `message/transfer*.rs`. Strictly
bounded typed JSON frames with dummy fixture inputs only. Open carries
literal settings, normalized main Slow, clock and binding material. Finish
recognizes the nonce before decoding the rest. No client, transport,
authorization, dispatch, process or network exercise. Both service tags
remain refused. Legacy frames unchanged. Verify exact caps and malformed
fields. This does not constitute a working transfer.

## 032-220 Redeem Slow at Ready

Slice. Start D `observer_proof.rs` and `service/hooks/prelude.rs`. Own
`observer_proof*`, `observer_data/progress.rs` as needed, new
`service/hooks/transfer.rs`, declaration in `service/hooks.rs` and focused
lib tests. Join 192/193/207 on the receiving side inside a checked live or
peer Call. Rebuild Original with local policy, g and durable turn, check
actual wait, quiescence and priors under exclusion; consume a via guarded
192. Only a confirmed commit yields an Echo. Retain settings, hook,
Original, original owner selection and turn once in that bounded challenge,
not a second map. Return these and Authenticated on one-use finish, before
fresh re-admission to the original target. No receipt in the map. Reject
malformed finish by nonce, expiry, server replacement, duplicate, policy
and turn movement. Test real scratch jobs, refused/ambiguous burn and
replay, and cancellation. No transport, Service struct, CLI, Slow, writer
or sender changes. Supply API to coordinator for 219 and 214, including
what still needs comparison upon finish. Keep current 193/207 tests green.

## 032-221 Challenge the final Slow join

Use /researcher. Own `research/wave-7-transfer-check.md` only. Independent
early challenge, not candidate review. Read 206 and 212–220 briefs. Focus
on the *joined* private Slow to peer then engine cut. Try to falsify one
trusted observer and no missed or duplicated holds using a concrete
ordering across issue, Fast End, an intervening private vote or launch,
Ready transfer, first peer Poll, first engine Poll and cancellation. Is
one of the proposed mechanisms unnecessary? Distinguish stale evidence,
observational gaps and ordinary ambiguity from a proven D15 break. Name
the smallest executable gate and exact owner missing it. Inspect the
actual 192, 193, 200, 207 contracts. Do not repeat 206's isolated Git
experiment or general survey. Short findings with per-claim evidence and
reproduction, not new dependencies, a new policy or a verdict. No source
changes. Send any concrete blocker immediately.

## Observation join decisions (222–230)

Read `research/wave-7-{transfer-check,contention}.md`, D
`service/hooks/drive/{slow,idle}/NOTES.md` and the relevant 205–221 briefs.
221's bound History rejection is correct. Keep one 213 table of unbound
work per Ready service. 222 owns the public-to-scratch-client shape; 223
owns the table; 224 and 230 supply typed steps. Work in parallel. Until
222 lands, exercise service methods directly with a typed encoder callback
`FnOnce(Option<native::Route>, squeal_hooks::Reply) -> socket::Reply`.
None means unbound, never Private. No pretend success in dispatch, no
second table in production. Coordinator joins service arms and exercises
actual packets next. Keep focused fixture declarations additive. Siblings
may share module declaration files, not logic. No new dependencies,
schema change, live user stores or release paths. C = `rust/crates/squeal-cli`.

## 032-222 Carry one unbound route

Finish. Start D `socket/native/response.rs` with the negative control in
221. Own `socket/native*`, `invocation/native/controls.rs`, 215 forwarding
and decode arms only, related tests. Add scratch `Route::Unbound` for Pending
or exact Cancelled echo only, `Operation::Observe` (Poll/Cancel only, never
private); mechanical refusal/exhaustive arms elsewhere including 219. No
service dispatch. Admission without engine may return Unbound Pending for
eligible main Slow, Claude Wait, registered Fast. Observe rotates or ends
on terminal History(epoch), or binds the first Engine(id) for Slow/Wait
only, even on Pending. No History Pending on Observe. Exchange checks the
**original** family and prior, generation, same Ready and exact rotation,
then routes all bound controls via tag 9 or Control(epoch). Keep old bound
rules. Reject other combinations, private controls, malformed transitions,
replays and crossed cancellation. Test exchange with scripted scratch
replies, including first-engine Pending then Cancel, and no cancel through
vote. 226 owns `invocation/native/mod.rs`, 227 owns observer entry, 225
adds private Wait-only delay helper independently. Report join points.

## 032-223 Peer Slow observation

Finish. Start D `service/unbound.rs`, own it and new `service/hooks/observations.rs`
plus children, module declaration and Service field/constructor only. One
`Table<Progress>` per service with Slow now; leave 224/230 variants for
join. Reserve before mutation, cancel or poll before any history lookup.
On first peer Admit(Expected), compare local turn under exclusion, seed
214, guard `record_wait_stamped`, advance and keep confirmed state. Use
original 190 cutoff and `retention()`. Release Call before bounded Git;
sleep on client. Re-select this service's peer or first engine under checked
admission each poll. Never switch after binding. Use `history_slow` and
`resume_slow` with checkout win, including after 220 restore via reusable
entry. No retry. Encode under owner. Expose one reusable registry selection
helper; reject transitions with no proof. Prove cancellation, rotation,
expiry, registration after peer delay and before next observation, stamped
hold, settings and turn changes. Give coordinator exact dispatch and 220
entry signatures. No transport, private driver, idle, Fast or live first
record changes. 230 needs your selection API; relay early.

## 032-224 Peer Fast reentry

Finish. Start D `service/hooks/drive/fast/history.rs` and 217's loop as a
guide. Own that file, new `service/hooks/peer_fast.rs`, declarations and
focused tests. Supply Service method for a registered peer Fast including
children, taking original hook/settings and either Expected prior or your
bounded resume, synchronous win callback before any effect/reservation,
encoder per common join, returning terminal or local resume with retry ms
for 223. No sleep in service. Keep exact peer epoch, never a new engine.
Do Git outside Call. Recheck original g, turn, Leave and policy every step.
Do not park cloned inputs, WorktreeEnv or unbounded policy in 213: prefer
digest with guarded comparisons, reconstruct from original bounded inputs.
Expose charged size. Keep 217 API. Prove stale epoch, g/turn, cancellation,
Leave, refusal, vote, delay and Git. No service fields/table, missing main,
Step layout, private dispatch, CLI or socket edits. Send method and resume
shape to coordinator. Coordinate any necessary extra drive declaration.

## 032-225 Claude native Wait

Finish. Start C `hook/provider/wait.rs`. Own this, Wait arm/imports of
`provider.rs`, D `invocation/exchange.rs` and new private idle helpers
under `invocation/native`, `service/private` and `socket/native` plus
narrow declarations and tests. Preserve 116 through termination or vote.
10 s grace for registration, not engine. Capture 133 and native Expected
in one snapshot, pin generation and settings. Select with 187; Ready uses
native Admit, no ensure. Only proven absence uses 211's read-only hint;
reselect after quiet delay, immediately on Break. Original news cutoff,
not extra 2 s. On actual private step use 217 `Packet::admit_step`, 195
under freshly compared turn and history. Suspend before output. Return a
strictly checked **pair-only** delay (no vote or receipt, never Pending)
on Continue, then reselect; no replay on ambiguity. Reuse 151. Keep child
steps bounded. Coordinate declarations with 222,226,229. Prove registration
grace, quiet polls, rekey, expiry Seen, vote, lock, cancellation and no
launch. No Ready dispatch, Slow or changes to shared H. Send API early.

## 032-226 Native Slow caller

Finish. Start C `hook/provider.rs` StopSlow arm, new provider/slow.rs and
D `invocation/native/mod.rs::Client::admit` plus dedicated tests. Only
main unguarded registered Slow with original Expected (preflight read from
Main; unpinned inner Prepare) goes to 215 on confirmed absence. Ready sends
one native Admit to selected engine or peer. No RecordWait prelude, retry,
launch, new Open or second Prepare. Match guarded/unregistered/non-main
silence to H/TS. For private terminal reuse Private/Exchange with original
nonce. For forwarded Ready retain exact owner/op, call received and preserve
controls and cancellation. 222 owns route codec and controls. 225 owns Wait,
coordinator removes now unused Existing after both joins. Keep changes to
shared files minimal, flag any necessary allowances. Test fake paired and
Ready replies, exact prior and clock, no legacy or recontact on ambiguity.
No child driver, CLI Open, control, Fast, service or process fixture edits.

## 032-227 Private Slow observation

Finish. Start D `service/private/slow.rs` (new), declaration only in
`service/private.rs`, 215 inherited entry, focused tests. Reuse 217 Packet,
214 `slow_private_seed`, 192 guarded `record_wait_issue` and `history_slow`.
Compare Expected before the one issue, retain confirmed stamp. Use Watch
for cancellation including at effect guard, caller cutoff and per-entry
limit. 229 guards each `admit_step`; coordinate API. Never keep lifetime
over Git, sleep or output or acquire on every quiet poll: implement bounded
read-only hints for actual change/deadlines, then recheck in guarded Call.
Honor exact 191 acceptance, required groups, Git once and spent names. End
with local finish and same-pair vote, or return typed unfinished local state
to coordinator on first verified Ready. No transfer or wire implementation;
refuse that case pending integration. No new listener or launch. Test issue,
quiet, gated cancellation, accepted replacement, release across pause,
Ready arrival, terminal hold and refusal. Report remaining observation gaps
and exact API. No CLI, live service, fast loop or 215 forwarding edits.

## 032-228 Direct engine Slow

Finish. Start D `service/hooks/native.rs::admit_native` and `drive/slow.rs`.
Own direct engine first unguarded Slow and focused tests. Compare local
Expected g/turn under exclusion, **without** requiring an existing wait;
record exactly once on original turn for eligible policy. Reuse stamped
writer guard and 127 live driver with same clock, policy and actual local
pin. No second begin or RecordWait. Preserve no-groups, guarded and
unregistered semantics, tag 9 and shim behavior. No effect or lease on
stale prior or refused call. Prove active route via actual native dispatch,
change between comparison and write, group request, Pending, cancellation,
handoff replacement, hold and lost vote. Preserve 200 and 214. 222 adds
only a refusal arm near Operation::Control. No wire, peer, private, client,
Step layout, CLI or other driver changes. Report joined API and limits.

## 032-229 Private entry integration

Finish. Start D `tests/launch/entry.rs` remove test-only outer guard when
production owns it. Own this, D `service/private.rs` prepare and admit_step,
212 helper as needed and focused tests. Join 212 with 217. Hold entry
through Preflight including Git, guard each fresh admission separately.
Not across Fast's loop, sleep, clean_head, output or vote. Bound wait and
job by caller cutoff and two seconds. Expose cancellation-aware single
admit_step for 227; retain ordinary API. No double-lock or mutation replay.
Prove via real dispatch the 206 failing Git schedule now preserves Fast
and allows one Slow RecordWait, including grace. Negative controls: timeout,
continued cancellation before admission, unrelated vote remains protected
by original witness semantics. 225 and 227 add independent dispatch arm or
module declarations only. No CLI, wire, service registry, fixture launcher,
Fast policy or Slow driver edits. Send signature to coordinator immediately.

## 032-230 Peer Wait observation

Finish. Start D `service/hooks/drive/idle/history.rs`. Own idle driver,
new `service/hooks/peer_idle.rs` and narrow declarations plus focused tests.
Supply Service adapter for one Claude Wait step under 195 or first engine
admission. Accept original literal settings/Prepare, Expected or bounded
resumption, fresh selected optional engine id (223 performs lookup),
synchronous win callback and encoder per common join. Keep original
monotonic cutoff excluding +2 s, fixed policy evidence and original turn;
charge resume bytes. Require exact peer validation or first engine with
same durable prior, recheck through claims. Confirm cancellation wins
before Trim/Seen/Wake or 127 binding. On Continue return local state and
retry for 223; no sleeping or parked lease. Live binding may itself yield
Pending; never revert. Carry original budget into 127. Test timeout, rekey,
claim races, cancelled polling, registration on other root, launch on this
root and replacement. No CLI, service fields/table, private, socket, Step
layout or non-idle edits. Communicate adapter signature and required expiry.

## 032-231 First Fast on recorded facts

Finish. Start D `service/hooks/drive/fast/first.rs::Opening` after 216.
Own new `fast/first/recorded.rs`, declaration, focused gates and narrow
visibility through drive. Provide one state machine for private and peer,
not dispatch. Only eligible missing nonquiet main after checked launch
suppression. Capture 172 before grace and keep original event clock,
settings, policy evidence and peer epoch or private kind. Use 216's H
machine and Opening, 203 `recorded_stop`, checked 186 fence during drain,
actual decision guard and End/CountHold, no nudge, no Fresh, no debt.
Return delay or bounded Git request for outside ownership; no sleep, peer
book, receipt or unbounded inputs in parked state. Call win before first
mutation, adopt after success only. No fallback from failed engine calls.
Supply charged bytes, reentry API and exact guard needs. Prove stopped
history, ABA, change during drain, accepted prior, lost output and overflow
rollback before any side commit. Preserve 216 tests. 224 owns history.rs,
229 private entry. No socket, service fields, dispatch, CLI or step edits.

## 032-232 Private Stop process proof

Finish. Start D `tests/hook_process/history.rs::without_engine`. Own new
`tests/hook_process/history/stop.rs` and that declaration only. Use existing
217 and 218 with matching squeal CLI and allocator dev binary. Real private
**registered** Fast with no service, both quiet and ordinary Stopped,
Codex real child and fork cleanup where legal. Capture stdout, stderr, exit,
actual payment and suppression on the next call, refused/lost vote leaves
news owed, no accidental launch, exact turn and generation. Check against
TS behavior and recorded attribution per 210; no stale current claims.
Test original inputs, not hand-crafted stand-in replies. No Slow, missing
main, peer proof or CLI/launcher edits yet. If blocked send first concrete
failure, isolate it, never loosen the assertion. Run serial focused tests
both Node orders. Give short reproduction and any timing limits; no
shipping latency claim.

## 032-233 Scratch observation messages

Finish. Start D `socket/message/transfer.rs`, the offline 219 codec. Own
D socket message, response checks, client and narrow Request declarations,
focused socket tests and one explicit refusal arm in service dispatch.
Adapt 219 to existing local development IPC for the private long-running
Stop's two typed messages. No public client API, new listener, endpoint,
production path, change to authentication or new authority. Preserve all
current checks; ordinary requests cannot attach observer progress. One
absolute two-second window, validated scratch clone, server and Ready state,
bounded parsing and strict response family, no data logging or retry.
Recognizable malformed Finish must reach the consuming handler as invalid
material, not simply disappear. Keep refusal until the separate 220/223
join. 222 adjusts FinishReply for Unbound, preserve it. Expose typed
internal interface and document what receiver still checks. Test positive
and negative codec and local handler plumbing on disposable test fixtures,
including lengths and deadline. No edits to observer modules, service
logic, CLI, inherited pairs or real user stores.

## 032-234 Compact first answer

Repair. Start H `header/registration/overflow.rs` and 177 tests. Own H
header packing and focused tests only. Read 169 and 196 actual thresholds.
After existing complete forms fail try a lossless compact form for the
whole head and disclosure, keeping all actions, counts, origins, policy
budget, omitted count, first why, uncertainty, warnings, tier and side
meaning and intact shell commands. Cover 196 N=7329 plus 156 and the
N=7484 compact example, Code shift, astral and shell names, standard and
recorded. Preserve exact existing normal output. Keep strict Incomplete
if indivisible content cannot fit; never hide an actual group, truncate
commands, substitute a lookup, advance debt or change cap. Name the
remaining irreducible cases separately for D15; compact prose alone does
not resolve a missing block. No D, oracle or host output changes. Test
adjacent sizes and guard realistic interactions with the relevant H
fixtures. Report any conflicting downstream 216 expectation separately.

## 032-235 First Fast observation reply

Finish. Start D `socket/native/response/route.rs::can_observe` after 222.
Own D socket/native/response and its route module, observe fixtures in
`tests/{socket/native,native_caller}` and relevant NOTES. Permit 231 to
return Pending(Unbound) on missing nonquiet main Fast (matching H enter)
when there is no engine. Keep terminal first reply on History with actual
opened generation, no held report. Preserve rotation and Cancel, reject
transition to engine or private even after a poll, wrong family, quiet,
child, guarded or non-Fast. Preserve registered paths and other missing
cases. Check immediate and deferred responses through real Exchange on
scripted scratch and regress existing 222 cases. No changes to service,
invocation, wire shape, client, transfer or hook policy. Call out if the
existing callers do not preserve first-generation semantics.

## 032-236 Native hook parity gates

Finish. Start `.github/workflows/rust-parity.yml` Clone daemon step. Own
only that workflow. Inspect D ignored test target list against current CI
including feature gates, ignored real user-systemd probe and Node pairs.
Keep pairing, --locked, SQUEAL_BIN, no test weakening; break out the
serial hook_process suite to an independent bounded step (local 41 cases
169+158s alone, new tests coming). Ensure every relevant Node-backed
target runs and the ignored local-only probe stays excluded; don't run
full suites here or require a user bus or live store. Check YAML, script
syntax, test inventory, explain any exceptions. No unrelated workflow or
product changes. No time-based test skip, timeout increase for individual
tests, or benchmark change.

## 032-237 Private Git handoff refusal

Repair. Start D `tests/launch/entry.rs:276` on integrated 6061551e53.
`w7joins8`: 22/26 71 lib cases passed. 26/22, serial `cargo test --locked
-j 2 -p squeal-daemon --features daemon-allocator --lib -- driver::fast::
fast_parks_alongside_slow_record stop_facts::policy:: launch::entry::
socket::pair:: service::preflight:: --include-ignored --test-threads=1`:
70 passed, slow_record_cannot_invalidate_fast_during_git Unavailable on
final Slow, after mark cleared. Isolate that test first; find the cause
before changing code. Own launch/entry and tests, coordinate any other
narrow change before editing. Preserve original deadline, app ordering,
real sibling processes and strict results. No retry of a mutation or
masking, arbitrary sleeps, larger budgets, or assumption it's host load.
Prove sequential admission and cancellation at barriers; repeat focused
case on both pairings. Report separately if it also affects 227 or 228.

## 032-238 Service observation dispatch

Finish. Start D `service/hooks/native.rs::native`. Own this dispatch,
`hooks/observations.rs` and children, 224/230 adapters as needed, service
fixtures and NOTES. Join 222 Observe before lookup to 223 including Cancel;
Admit(None,Expected) registered peer Slow, Fast (including children) and
Claude Wait. Use 224,230 original Prepare on each step. One shared table,
checked retained bytes, reserve before mutation, win before effect, bind
once, `next_id` then encode pending and publish after admission; no token
on failed final checks. Use 224 admit_with rather than sentinel values.
Preserve 228 Fast End vs Slow Pending. Remove your interim allowances,
leave 220/223 transfer hooks for 240. Keep missing Fast for 239. Prove real
Service dispatch and 222 decoding, turn replacement, current and stale
votes, token rotation, old id after engine arrival, first engine Pending
then Cancel and positive through handoff per 221. No new fields, socket,
private, driver policy, transfer or CLI edits. Coordinate 239 extension.

## 032-239 First historical Fast dispatch

Finish after 238 and 231. Start D `service/private.rs::dispatch`. Own
private first Fast entry and 238 peer first variant plus focused tests.
Admit(None,Missing) eligible first Fast only; use 231 `recorded_first` on
original literal inputs after launch suppression; compare original absence,
policy, expiry and private kind or same peer epoch at every step. No retry,
engine fallback or standalone claim from null stamp. Fresh guarded entry
for each private step, one 223 progress variant on peer, 235 for replies.
Delay and Git outside, win before first mutation, encode once, no report
or second payment. Prove stopped history only, ABA and launch invalidation,
expiry/cancel, grace, bounded bytes and side lines; lost output must not
create debt. Preserve registered path. No new transport, CLI, 231 policy
or ordinary owner edits.

## 032-240 Receive Slow handoff

Finish after 233. Start D `service/hooks/transfer.rs`. Own transfer,
Service field, constructor, tag dispatch arms and related tests. Use 233's
checked internal scratch messages only. Instantiate 220 once per Ready
server, fail closed for bad fixture ids. Reserve 223 capacity before Open,
cap by reservation deadline, retain with challenge. Checked selection on
this server, no lease parked. Finish consumes the one challenge even on
malformed material with recognized nonce. Call 223 restore_observer with
that exact reservation and authenticated state; encode on the selected
owner. No second record or retry. Test real dispatch through codec,
expiry, movement, 32 lost finishes, altered prior and first engine between
Open and Finish vs replaced already selected engine. No new authority,
caller state, external listener, authentication change, socket, private,
CLI or observations edits. Keep internal-only fixtures and no raw payload
logs. 238 owns hooks/native and observe; 241 owns sending child.

## 032-241 Forward private Slow on arrival

Finish after 233. Start D `socket/pair/slow/observer.rs::observe`. Own
that module, private Slow arrival helper and focused pair fixtures. On 227
Arrival use 233's typed scratch-only send with the exact first Ready and
shared 193 window, 207 original progress, 190 clock evidence. Check Watch,
retain original stamp and inputs, forward validated native response to
215 including Unbound Pending. No retry, re-record, return to private,
caller-supplied progress, raw payload logs or change to auth. Prove real
inherited child handling with scripted Ready and cancellation/lost response,
movement, expiry and enforced check of original answer family. State
any unavoidable ambiguity. No service receiver, socket client, CLI,
ordinary pair or external launcher changes. 240 implements receiver.

## 032-242 Waiting Stop process proof

Finish. Own D `tests/hook_process/history/waiting.rs` and declaration.
Use 226–229 with matching real CLI/dev and scratch fixture; test registered
native Slow on a live engine then in a separate no-service case. Drive
actual fast handoff, pin turn, verify RecordWait once, exact action, hold
and subsequent quiet, lost output and no accidental launch. Include a
no-required-groups case to verify adapter exit/stdout/stderr, not just
internal refusal. Keep literal host input and real commands; compare TS
expectations, isolate first counterexample. No peer arrivals, production,
launcher or config changes. Run serial focused tests both Node pairings;
record timing limits. 243 and 244 own sibling files.

## 032-243 Idle process proof

Finish after 238. Own D `tests/hook_process/history/idle.rs` and declaration.
Use actual Claude Wait CLI with matching dev and initialized fixture.
Cover no service and linked-root peer, live arrival, one waiter lock through
vote, original news cutoff, timeout touch, quiet refusal, lost stdout and
retained wake. Check exact stdout, exit and stderr, unchanged g, no launch
and peer unaffected. Use deterministic barriers not timing guesses. Run
focused serial both Node orders. No shared fixture, CLI, launch, Wait policy
or Stop changes. Report first real failure, never dilute an assertion.

## 032-244 Peer Stop process proof

Finish after 238. Own D `tests/hook_process/history/peer_stop.rs` and
declaration. Use real CLI/dev pair and `without_engine` to prove registered
Fast in peer history (ordinary Stopped and quiet) and peer Slow with
handoff. Check original pinned epoch for votes, generation, durable turn,
unchanged unrelated root, actual host action/exit/stderr, no launch,
receipt after lost output. Include real child Leave. Distinguish stale
recorded attribution from Fresh. Compare 232 private checks and TS.
No missing main or private transfer yet. Run focused serial both pairings.
No shared fixture, runtime or socket changes; report any joined defect.

## 032-245 Irreducible host boundary

Use /researcher. Own only `research/wave-7-host-limit.md`. Read 169,196 and
234; do not repeat their fitting examples. Decide the remaining D15 case
against actual 0.1.811. When the **command alone** exceeds Codex's cap, what
does TS really show, omit, mark cut and pay? Include a genuine many-group
example, stopped status and a registered delta or required policy only.
Inspect supported command lengths before treating synthetic long commands
as reachable. Compare Claude and Antigravity. Use minimal disposable
fixtures with actual TS format/host and current H when needed. Distinguish
headline, why, client action, ambiguity, disclosure, receipts and holds.
Identify the narrowest **exact parity** path for unavoidable host cuts
(keep 234 for complete answers), including whether existing H renderers
and shell can already produce that precise result. No new lookup,
change of command, arbitrary clip, D15 waiver, or further refusal in lieu
of the TS action. Name exact tests, seams and any impossible contract
conflict. Send conclusion early. No code change or new product proposal.

## 032-246 Order initial selection behind private writers

Repair. 242 traced a lost Fast End: while Slow issue holds lifetime EX,
Fast CLI gets launch SH then lifetime SH EAGAIN and exits before 229.
Start C `src/hook/engine.rs::Selection::lookup`. Own C selection and its
tests, NOTES. On a missing socket, order the nonmutating absence probes
behind the same bounded `launch::with_private_entry` as private writers;
keep actual lifetime and launch probes. No waiting under a lock, no
invalidation, no permission from contention, no Ready fallback on busy,
no guard over network, Git, sleep, launch or output. Keep caller deadline,
nonblocking cancellation if available, strict malformed/retiring evidence,
no retry of an operation and no rediscovery after pin. Prove the ordering
with a barrier and a real private owner, active launch without socket,
expiry, movement and pinned failure. Check other direct probes for the
same gap; report before widening. No daemon or provider edits. 242 owns
both process cases; coordinator will run them on the join.

## 032-247 Prove the private transfer through real processes

Finish after 238,240,241. Own D `tests/hook_process/history/arrival.rs`
and declaration. Follow 221 `research/wave-7-transfer-check.md` through
actual CLI/dev, a confirmed private Slow issue then linked-root Ready,
then engine. Prove one RecordWait, original clock and handoff, no replay,
correct required-group actions and hold on first arrival. Include loss or
cancellation and verify no accidental repeated observation or stale vote.
Use observable barriers not guessed sleeps. Distinguish what requires a
lower-level test. Run serial both Node orders. No runtime, fixtures or
transport edits; coordinate test helpers before widening.

## 032-248 Prove first historical Stop at the CLI

Finish after 239. Own D `tests/hook_process/history/first.rs` and
declaration. Real CLI/dev with explicitly initialized prior store,
missing main and stopped launch suppression; prove private and peer,
whole recorded news, exact stdout and exit, original attribution, one
registration and End including Code and Lint, absence of ordinary debt
on lost output. Include quiet/child negative, launch suppression loss
and no unrelated-root changes. Compare 232/244. Use barriers, no production,
shared fixture, launch or policy edits. Run serial both pairings. Report
any counterexample before adapting tests.

## 032-249 First Stop host compatibility

Repair after 245. Read 169/196/234/245, D15. Start D `drive/fast/first.rs`
Speak. Preserve existing strict complete rendering (including Brief) when
it fits. For unavoidable size alone, use the same checked seed and visible
sides with the 245 TS 10k Preview body, original policy and suffix, then
**only** the existing final shell cut at client. Keep recorded scope and
uncertainty; never infer authority from a clipped line. No fabricated
lookup or generic error fallback. Own H header recorded Preview and tests,
D delivery/registration, stop_text/envelope, first.rs, and first-only cases
in tests/service/fast/{envelope,first_recorded_delivery}. Keep strict APIs
for ordinary debt, malformed facts and SQL failures, wire budget, no second
planning or payment. Test exact irreducible 245 cases, holds, side marks,
lost output and rollback on actual refusal. Preserve existing negatives for
strict helpers. 250 owns status, prepared delta and registered driver;
coordinate shared helpers first. No shell, protocol or non-Stop changes.

## 032-250 Registered Stop host compatibility

Repair after 245. Read 169/196/234/245, D15. Start D `delivery/render.rs`
and `drive/fast/output.rs`. Own these, `stop_text/recorded.rs`, related
tests including **only first two** registered tests in service/fast/envelope.
Keep complete output where possible; use TS 10k delta Preview on unavoidable
size only. Preserve original policy and status appended outside that budget,
including recorded attribution and uncertainty. Shell alone applies final
host cut, not D, including 245's long command. Coordinate helper in
`stop_text/envelope.rs` with 249; leave first registration, ordinary debt
and non-Stop unchanged. Preserve guards, validation, actual wire bound,
silent cases, refusal on malformed status. Test real held delta vs policy-only
with same clipped display: rejected vote leaves both unpaid, reoffer then
quiet on acceptance, immediate policy hold even on lost output. Include
Slow fallback: own `drive/slow/report.rs::block`, `tests/service/slow/live.rs`
and matching NOTES too. Preserve its pre-commit wire check and committed
hold even on lost news. No extra reads. No changes to shell, codec, payment or
policy semantics. Report resulting integration API early.

## 032-251 Prove host output after admission

Finish after 249 and 250. Own D `tests/hook_process/history/limits.rs`
and declaration. Reproduce 245 through actual shell hooks, exact Codex,
Claude and Antigravity decisions for an oversized manual group and failure.
Check actual omission and final cut against TS, not just output lengths.
Cover first paid despite broken pipe and registered delta requiring vote
vs immediate policy only, preserved stale attribution, hold and recovery.
Keep original launcher test-only; no runtime, fixture, transport, policy
or bundle edits. Serial focused tests both Node pairings. Report any
counterexample and isolate the first difference; no assertion weakening.

## 032-252 Attribute peer Fast rejection

Repair the observed 239 verification failure. Start D
`tests/service/fast/peer_fast.rs:156`. `retired_epoch_and_arriving_engine_cannot_resume_fast`
passed alone then failed in serial Node 22/26 history: Conflict as expected,
Main writer submissions 6 to 7, possibly from the engine just started by
`f.register()`. Prove attribution before changing expectations. Own that test
file only. Check the original refusal before effects, unchanged priors, no
admission and no relevant submission, with an explicit barrier or deterministic
per-call attribution, not elapsed time. Keep negative controls and existing
checks when no independent engine. No weakening, retries, new production
hooks, policy, fixture or runtime changes. Report if wider ownership needed,
or actual effect. Verify serial history group and focused test on both Node
orders. No change to 239 dispatch, 248 process tests or 244 linked peer work.

## 032-253 Registration producer attribution

Use /researcher. Own only `research/wave-7-producer.md`. 248 saw a real
failure with original revision and fingerprint but first historical header
said the producing result is no longer identifiable. Is that true on the
same inputs? Start D `context/mod.rs:181`, `results/{history,write}.rs`,
`test_news/proof.rs:141` and `squeal-states/src/failures.rs::producing`.
Compare TS `recorded.ts`, failure producer/key lifecycle, time, load, retry,
remote, attribution, frame and no-earlier-pass semantics. Test minimal
explicitly initialized scratch with actual producer before and after peer
replacement, not merely a seeded fake. Coordinate 248's setup by reading
its file (`../5192cdb6-200a-40fe-9292-8f86b1942f67/.../tests/hook_process/history/first.rs`)
if useful. Decide D15 classification; supply the smallest sound fix and
tests for any loss, including damage, shared result replacement, JS units
and inherited evidence. Distinguish genuine absent evidence. No schema,
producer or runtime changes. No scan per check, broadening current claims
or generic fallback. Send actionable evidence early.

## 032-254 Bind scratch hook failures to their producer

Repair D15 loss confirmed by 253. Own D `src/context`, narrowly `results`
read visibility if needed, `squeal-states/src/failures.rs` and supporting
states reads, matching NOTES and unit tests. Start `context/mod.rs:181`.
Project from verified `results::history::read` worktree facts (see
`test_news/proof.rs`) and the exact shared (check, key) result in the
same snapshot. Reuse **all** producing checks including D14 and origin.
253 reproduced A's intact local witness after B replaced the shared row:
recover before only, unknown and no B facts or frame after. Gate frame on
that same row. No scan per check. Preserve genuine remote, retry, missing
load. No `noEarlierPass` from absent flips: scratch has no flip writer.
Keep seed and live confirmation projection identical. Test JS units,
damage, replacement, inherited and missing evidence, placement and bounds.
No changed TS status path, schema, new persisted fields, wider freshness
or generic fallback. 255 owns process tests. Send API and changed expected
lines early. Read 253's report when available.

## 032-255 Prove real registration attribution

Prove red before 254, green at integration. Own D `tests/hook_process/history` and
minimal declaration. Use 253's real linked replacement schedule, check exact
first historical header before and after B overwrites the same result key.
Only A with shared proof gets time and revision, still no load or inferred
flip, no peer frame after. Adjust affected 248 and 251 expected bytes from
verified evidence, never mask arbitrary text or drop the conservative,
compact, host-cut, recovery or payment assertions. Share small fixture
helpers when identical. Run the new schedule serially on matching builds
both Node orders, first proving the original unknown text on both sides of
replacement. Then assert the recovered facts from 253 and commit this red
regression. Report exact commands and filters. Do not copy 254 into your
tree. The coordinator runs the joined proofs on both orders after 254.
No runtime edits.

## Independent Wave 7 review

Use /reviewer. Own only `reviews/wave-7.md`. Review the assigned exact
candidate against its main base. Read D3, D9, D12, D14–15, the Wave 6
carry, Wave 7 status notes and independent challenges. Start with the
private CLI and both shims. Trace inputs through immutable owner selection,
wait, burn, vote and replay refusal to the actual durable effect. Check
scratch boundaries, malformed data, teardown, deadline, cancellation and
Git outside locks. Challenge a stale edit and linked-root replacement
through seed, confirmation, producing row, recorded and paid output. Check
Stop under lost output, host cuts and first or existing registrations. Test
Pi and OpenCode acceptance differences, the 1 MiB boundary, advice and
uncertainty explicitly under D15. Separate an actual lost action from a
wording difference, and staged scratch limitations from a cutover claim.
Assess fixture and CI coverage, including both Node orders. Use focused
reproductions only, no broad runs, live user stores, pushes, retries or
bundle edits. Give base, head, evidence, unverified paths, verdict and
smallest regression for each blocker. No launcher or speed claim.

## 032-257 Structure synthetic daemon hook inputs

Repair the integrated private check. Own only D `tests/hook_process.rs`
and its modules, `tests/invocation.rs` and its modules, and
`tests/stop_text/envelope.rs`. `pnpm run check:private origin/main` flags
synthetic session with cwd on a single source line. Verify all hits in
scope really are synthetic. Structure object builders one field per line
and static test events by field (`concat!` with whole fields for byte
strings where needed). Prefer shared typed fixtures when identical. Preserve
exact bytes, field order, deliberate malformed and byte-limit cases. No
obfuscation, guard, allowlist, runtime or oracle changes. Compare all changed
event strings to the originals, document that proof. Run fmt, Clippy on
these targets and focused inputs tests. After commit check your paths with
`pnpm run check:private HEAD^` or equivalent base. Report any real material
immediately. Coordinator owns the joined gate and generated golden.

## 032-258 Structure shell fixture fields

Repair the integrated private check. Own C `src/hook/NOTES.md`,
`src/hook/provider/slow/tests.rs`, `tests/hook.rs`, `tests/hook/desk/before.rs`;
H `src/shell/input.rs` and `tests/shell/`. Inspect `pnpm run check:private
origin/main` on those paths. Verify all examples synthetic. Format CLI
examples and test event builders by field, not single-line session records.
Preserve exact input bytes, order, malformed inputs and limits. For the
Codex transcript schema key use the field identifier `stringify!(transcript_path)`
with the purpose explicit, not disguised text or any input behavior change.
No change to the guard, allowlist, fixtures outside these paths or TS. Prove
114 shell vectors and controls, run focused C tests, fmt and Clippy. After
commit check `pnpm run check:private HEAD^` or equivalent base. Report any
real material immediately. Coordinator owns the generated golden exception.

## Wave 7 repair 1: candidate 043a66938d

Use /worker and the common checks above. Rust CI 49174388520, first
repair for each mechanism. Do not retry CI, hide a failure, mark a test
ignored or relax time limits. No change to a host contract.

## 032-259 Recorded tail boundary

Own D `tests/recorded_stop/`. Both Linux jobs fail `delta.rs:270`.
Compare the raw recorded draft, delivery and the host cut after 250
with `research/wave-7-host-limit.md`. Prove both sides of the boundary,
exact payload including the astral character and no lost action or
premature payment, and keep an actual refusal control for invalid evidence
or wire overflow at its correct layer. Do not assert success just because
an error disappeared. Check for other obsolete expectations here, run the
whole focused `recorded_stop` target including paired ignored cases, both
orders and Clippy. If the runtime is wrong, report the smallest reproducer
and stop before runtime edits.

## 032-260 Waiter grace on macOS

Own `squeal-cli/tests/hook/desk.rs` and private waiter fixture helpers.
macOS 26 `desk.rs:231`: silent exit 0 instead of 2. Ten subsequent poisoned
locks. Trace the first failure. Reproduce the schedule with a real child,
not a sleep assumption. Separate startup cost, a launch while waiting,
owner selection and a missed wake. Make the test deterministic if its
barrier is wrong, preserving real grace, exclusion, generation, offer,
vote and cleanup assertions. If production is wrong, send the smallest
case and proposed files before editing outside this scope. Run focused
`-p squeal-cli --test hook`, repeat the regression, Clippy and fmt. macOS
proof on the next candidate. No workflow edits or deadline changes.

## Independent Wave 7 re-review

Use /reviewer. Own only `reviews/wave-7-r2.md`. Read the independent review
brief above and `reviews/wave-7.md`. Recheck B1 and B2 against the actual
recorded draft, host cut and receipt, and both launch and Ready schedules.
Inspect S1 and N1 dispositions. Review the delta since `043a66938d`,
separating main's changes, and verify exact candidate CI. A local Linux
pass alone is not evidence for macOS. Report the exact head, base, focused
checks, remaining gaps, verdict and minimal isolating case for any blocker.
No change to the original report, retries, pushes or public launch.

## 032-261 Isolate the reverse-pair Slow loss after 188

Use /researcher. Own only `research/wave-7-slow-ci.md`. CI 49174388493
at `043a66938d`: native hook processes 22/26 78/78 then 26/22
`endings::slow::required_group` at `slow.rs:41` empty, 0 holds, idle,
unchanged, unpaid in 2.65s. `rejected_group` passed. 64 poisoned follow-ons.
This branch adds two unrelated fixture fixes. Trace the first lost step
on the exact real process schedule with narrow temporary instrumentation
in disposable copies. Distinguish stale presence (171/173), settlement
(188), simultaneous Fast and Slow during refresh, commit/owner movement and
actual authority loss. Read `research/wave-7-overlap.md`, D
`src/service/hooks/drive/slow.rs` and `tests/service/slow/movement.rs`.
Seek a deterministic barrier that triggers this symptom, compare controls,
report the first evidence promptly, and identify the smallest correct owner
and test. No production changes, no CI retry, no raw inputs or credentials.
Use matching binaries, Linux targeted 26/22 then 22/26, no broad loop.
Report any inability to isolate after focused probes. No speculation as fact.

## 032-262 One Groups request across terminal publication

Use /worker. Repair 1 for Groups dispatch, not 188's Fresh. D registration
owner, NOTES and `tests/service/slow/movement` or focused sibling, narrow
test probes. 261 forced CI 49174388493's silent loss: after Slow validates
running, wins and rechecks handoff, JS finishes. `Groups` reaches
`registration/drive.rs::control` during `running && pending && !executing`;
E `request_groups` refuses before mutation. The spent poll dies.

Test first. Keep **one** owner call through this terminal publication only,
within original deadline and ownership. Share 188's settlement fences where
sound. Never wait for executing JS, accept a changed policy or withdrawal,
queue on a stale inventory, mutate after expiry or hold SQL over waits.
Keep inspection, retirement and failure responsive, reject real conflicts.
No Busy catch, driver retry, second submission or change to E readiness.
Prove exact schedule with stalls: one request, hold and vote, no duplicate
launch, expiry, withdrawal, changed handoff. Check mixed names including a
still-needed miss. Run movement and `endings::slow::` serial on both Node
orders with matching CLI. Stop and report if outside scope or evidence
requires a different owner. No workflow or process assertion changes.

## 032-263 Serialize competing live hook pin reads

Use /worker. Repair 1 at live pin acquisition (before 156 and 262).
261 aligned Fast EnginePreflight and first Slow Poll just before
`service/hooks.rs::event_encoded` on both Node orders. Poll and Cancel
lose to a 6–8 ms requester read and bind, returning Busy before checkout,
Fast completes End, no Slow hold. No sleep under exclusion.

Own D `src/lifecycle/mod.rs`, `src/service/hooks.rs`, narrow live entry
helpers, lifecycle NOTES and focused service fixture/tests only. Make
competing **live requester** reads take turns before entry under the
original deadline, not by retrying Busy. Preserve fail-fast for conflicting
lifecycle mutations and real Busy inside work. No SQL, registry or map lock
across waits. Keep resolve/bind once, stale pin and retirement refusal,
closed-owner handling and driver rechecks. No queue across caller work,
no generic lifecycle waiting. Prefer one small owner primitive. Prove with
a barrier both orders, deadline and cancellation, replacement and genuine
busy rejection. Run focused tests and `endings::slow::` in both Node
orders. No change to 262's registration, Slow driver or movement tests,
CI or process assertions. Relay first red and chosen boundary.

### Additional re-review inputs after parity completed

Read `research/wave-7-slow-ci.md`. Review 262 and 263 against both
reproductions and against cancellation, changed generation, same-time
handoff replacement, unready or withdrawn inventory, mixed groups, expired
call and retirement. Distinguish callback admission from any failure after
checkout or dispatch. No repeating a submission. Verify the isolated
barriers, both paired process orders and all four checks on this head.

## 032-264 Immediate private handoff fixtures

Use /worker. Repair 1 for the D lib private lifetime transitions. R2
`e917a0348c`, Rust 49180752114: x64 and arm hit WouldBlock at
`src/service/hooks/transfer/tests.rs:126` (malformed_cancelled,
authenticated_finish); macOS at :170 (lost_writer_ack) and
`tests/pair/private_slow.rs:29` (inherited_pending). See Wave 6 R3,
158 and `tests/pair/votes.rs`. Prove whether a concurrent fork can
retain a private lifetime descriptor until exec at both boundaries.
Distinguish a real holder. Relay proof and approach before editing;
report any production problem immediately. Hosted schedule unknown.

Own only transfer test modules and pair private tests plus one shared
D lib test-only isolation helper if needed. If confirmed, cover the whole
immediate reacquisition family, not just four names. Prefer sharing
votes' bounded exact-child pattern with a nonempty selection proof.
Keep assertions, parallel scheduling, CI discovery, real locks, child
protocols and deadlines. No blanket serialization, retries, sleeps as
proof, changes to runtime or CI. Coordinate the helper with 265.
Run focused allocator lib filters in parallel repeatedly and serially,
both Node orders, fmt and Clippy. Report limits. No benchmark.

## 032-265 Clean private Fast clock

Use /worker. Repair 1 for private Fast fixture clock. R2 `e917a0348c`
Rust 49180752114 Ubuntu ARM hit `expected ReadTree` at D
`tests/service/fast/history.rs:277`. Own only that file. Check whether
main(true) starts the call before fixture creation, Git commit, seed and
close. Reproduce deterministically, identify decision, rule out a
production break. If setup is charged, capture a real first entry after
preparation, retaining identity and the same original start and deadline
through the probe and resume. Preserve handoff and real deadline checks;
prove expired control. Check analogous calls in this file. Coordinate
with 264 for immediate lock reacquisition. No retries, inflated budgets,
weakened assertions, runtime changes or CI edits. Report a production gap
before widening scope. Run focused allocator lib history cases serially
and in parallel, both Node orders, fmt and Clippy. No benchmark.

265 scope clarification after 264's positive inheritance control: also
use the shared test-only helper at the two immediate Fast Git handoffs
in `first_recorded.rs` and `first_dispatch.rs` (entry calls only).

## Independent Wave 7 third review

Use /reviewer. Own only `reviews/wave-7-r3.md`. Read the original review
brief, both prior reports and the re-review inputs above. Compare this
candidate to `e917a0348c` and its main base. Recheck all blockers, including
264's real lock handoff assertions and positive nonempty child selection,
265's Fast clock and expiry control. Check that the isolated test child
cannot mask failures. Distinguish the eight-thread local `dispatch.rs`
failures (marked child wait, registered Fast verdict) from hosted failures;
check the actual runner results. Verify all four exact-head workflows,
no reduced coverage, public changes or new parity waivers. Report verdict,
checks, remaining gaps and smallest reproducer for any blocker. No retries,
pushes or product edits.

## 032-266 Complete private handoff isolation

Use /worker. Repair 2, same D lib fixture mechanism as 264. Rust
49184826368 on `1512ba98f2`: x64 `tests/service/boundary/history_news.rs:51`
verdict and macOS `tests/service/before/history.rs:141` Private open hit
WouldBlock. See 264's controls, `src/test_isolation.rs`. No inference about
the hosted schedule. One owner: D lib tests only, including path-included
service and socket fixtures. No production, CI, unrelated target or
clock changes. Audit **all** remaining immediate lifetime handoffs, including
hidden calls, across the library: open, close, suspend/verdict, private
dispatch, scratch initialization, writer/service drops and ServerGuard.
Distinguish a real holder and an intentional contention test. Apply 264's
bounded exact-child helper before setup to the affected family, not a
blanket wrapper. Preserve env, original budgets, child modes, all real
locks and assertions, ignored status and CI discovery. No retries, sleeps,
serializing the suite or new isolation implementation. Report scope and
exceptions before edits. Flag a production gap immediately. Prove a retained
descriptor at a new cut, compare test list, run targeted affected and
neighbor filters at four threads and serial, both Node orders, fmt and
Clippy. Record the coverage rationale in a short test comment. No benchmark.

## Independent Wave 7 fourth review

Use /reviewer. Own only `reviews/wave-7-r4.md`. Read the original review
brief and previous reports. Review the delta since `1512ba98f2` against
all open findings, especially the R3 private lock cuts. Inspect actual
fixture entry, ignored selection, child failure propagation and whether
any other library transition still assumes immediate reacquisition.
Check the exact candidate on all four workflows, including both Node
orders and all three ordinary Cargo runners. No retries, pushes or product
edits. Report exact verdict, checks, follow-ups and the smallest isolating
case for any blocker. No benchmark or release: still private scratch only.
