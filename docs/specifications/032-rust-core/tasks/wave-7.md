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
