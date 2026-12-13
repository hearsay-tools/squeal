# Wave 7: inputs before the hook port

Source surveys on `9bc523f3db`. Read 032 D3, D9, D12, D14–15, ADR 0006,
the active board handoff, `reviews/wave-6-r3.md` and the private service
NOTES in `rust/crates/squeal-daemon/src/service/`. One file each, commit
it alone. `export GIT_NO_REPLACE_OBJECTS=1`. No code, board, test runs,
shipping, live data, delegation or pushes. Keep these short and concrete.

## 032-75 Subtraction before hooks

Use /quality. Scan Waves 4–6, `284fd93ed2..48f2d7d684`, restricting attention
to `rust/crates/squeal-{wire,watch,worktree,scheduler,engine,daemon}`.
Start at engine discovery `keying/observed.rs` and private registration.
Check `reviews/wave-6-r2.md` S1 and the 42 idle commits in
`research/wave-6-smoke-r2.md`. Distinguish proven from possible; no new
measurement. Identify unnecessary crate splits, duplicated rules, boundary
leaks and specific small reductions worth doing before hooks and hosts.
Reconcile prior scans against landed fixes, do not repeat resolved items.
Own `quality/2026-12-4.md`. Give each suggestion a check and priority.

## 032-76 Shell event contracts

Use /researcher. Own `research/wave-7-shell.md`. Start with
`src/harness/{claude-code,codex,antigravity}` and corresponding plugin
entry points, specs and tests. (1) Which runtime events and fast paths
actually run, as distinct from installation/update? (2) Map input, output,
exit, state, timeout and control effects, including harness differences.
(3) Which exact tests or comparable fixtures cover each? Identify seams
into shared decisions, not their internals. Flag launch-only work separately.

## 032-77 Shared decisions and session state

Use /researcher. Own `research/wave-7-delivery.md`. Trace
`src/harness/shared` and `src/core/delivery` to daemon, stores and policy.
(1) What is read, written or acknowledged on each decision, in what order?
(2) Where do the existing Rust service, journal, registration and read-only
crates already supply those facts, and what is missing? (3) Name concrete
regressions for session isolation, stale reads, Stop, interrupted delivery,
changed and recovered failures. Cite source and tests; no adapter survey.

## 032-78 In-process harness contracts

Use /researcher. Own `research/wave-7-shims.md`. Trace `src/harness/pi`
and `src/harness/opencode` through plugins and tests. (1) Map the host
callbacks, event lifetimes, disposal and observable effects of each runtime
adapter. (2) Which inputs and responses cross into shared logic? Separate
host-only requirements from durable data; no SQLite or graph in shims.
(3) Identify executable test examples for order, duplicates, concurrent
sessions, lost sockets and teardown. No installation or shared logic survey.
