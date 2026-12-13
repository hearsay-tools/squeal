# Ordinary live hooks (032-118)

Private scratch service only. `drive` supplies `boundary::run(ctx, step)`
with the event, a live engine and the exact current consumer/turn or a
fenced absence. No ensure, offline decision, wait, Stop, host vote or
fallback to history here. Registration text itself is always historical.

## Paired opens and renewal

- Use `Step::paired(self, ctx, kept)` with the exact lifecycle outcome and
  `Prepare.generation = Some(g)`. Fresh start (including subagent), OpenCode
  Register and the native missing interactive prompt or first PreInvocation
  collect 110's retained seed and lines. They never renew. Keep is valid only
  for a main compact/reload. It preserves any older debt, returning just the
  shell primer or no Pi text. Never accept a raced InTurn keep.
- **Integration with 137:** replace the temporary source check in `run`'s
  Start/SubagentStart arm with `let kept = step.kept(); step.paired(ctx, kept)`.
  Until then `Opened(g)` cannot distinguish a fresh main compact/reload from
  a keep. The temporary route preserves the debt in both cases. This can
  defer a new header until the next eligible event. Do not ship this guess.
  The tests pass both dispositions directly through `Service::event`.
  Use `Kept(g)` for the second compact/reload open in `tests/service/boundary.rs`
  and exercise `PrepareKept` through dispatch when integrating the wire.
- A known Pi Run/Boundary or OpenCode Prompt/After generation is **not** a
  paired collection. Repeat unpaid text via 114's `Open::Repeat` on the
  original pin and adopt only its own committed replacement. A known prior
  on these shims requires `Renewed` and a vote on the new pin. With no
  supplied generation the ordinary answer gives the first binding, not
  evidence of any prior. Never replay a lost mutation.

## Live news and tests

Reset paid prompt holds and rotate the turn before claiming news, checking
registration debt again in that writer. A rejected prompt leaves that reset,
not the hearing. Use one fresh 122 projection and confirmation, with the
original guard for immediate silence only. Pi handed suppression, even
without text, still votes. `Cleared` means observed absence, not acceptance.
Independent missing sides have no patch. No report plus a missing side is a
miss. The 110, 122 and 127 bounds and filesystem races still apply.

`tests/service/boundary*` uses disposable writers and `Service::event`.
Run `--lib service::faults::hooks_test::driver::boundary -- --include-ignored
--test-threads=1` with `daemon-allocator` and paired Node executables. Live
fixtures use real Node test results and a seeded complexity notice. The JS
engine rejects lint-enabled registration. No Wave 9 producer, wire/host
acceptance or Wave 10 launcher comparison is established here.
