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
