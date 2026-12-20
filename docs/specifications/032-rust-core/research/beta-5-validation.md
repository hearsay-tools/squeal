# Beta.5: what the published package proved and what it did not

On 2026-12-20 the operator requested publication before checks completed. The
opt-in tag `squeal--v0.2.0-beta.5` points to `e56310278255`, not any of the
later repairs. Compared with `121af592d029` it changes only the root package
version and `install.sh` version stamp. The stable plugins stayed at `0.1.812`.

## Packaged test

All four builds passed (`50681153032`); the eight published archives and
metadata files matched the staged digests. Documentation drift passed
(`50681906483`). In an isolated Linux x64 sandbox the tagged installer used
the published Linux x64 assets. The test ran `squeal start`, added a task-only
environment variable, registered Antigravity, then edited one Vitest test to
fail intentionally. The on-demand remote used the runner protocol through a
local shell standing in for SSH, not a network connection.

With 2,906 files the cold run stored the failure at revision 1 after 143.6 s,
before any status invocation or manual run. The first PreInvocation delivered
it in 0.4 s. The named test wait returned `current`, `fail`, exit 1 in 470 ms.
That proves delivery for one named file, not completion for all readers of a
source edit.

## Multi-file counterexample

The [paired run](../../../../bench/results/2026-12-20-ts-5ccbbc7cc169-vs-rust-121af592d029-default-AMD-EPYC/scorecard.md)
compared stable TypeScript against the Rust candidate, not the stamped tag.
The default-profile `@hooks` run stopped after the first `ref` pair. TypeScript
passed. Rust delivered notifications but returned 10 incomplete verdicts in
24 steps. A `core.ts` edit returned exit 3 with 4 current and 496 stale files.
This was not a false pass. Neither `wt-3` nor `stress` ran; no speed conclusion
is justified. The release page warns users to keep testing isolated.

The [pre-change control](../../../../bench/results/2026-12-20-ts-5ccbbc7cc169-vs-rust-5ccbbc7cc169-default-AMD-EPYC/scorecard.md)
ran both arms at `5ccbbc7cc169` on another CPU class. Rust failed the same
steps (3, 4, 5, 7, 10, 12, 15, 18, 19, 23). The TypeScript leg completed
without incorrect verdicts. The scorecard marks the pair incomplete because
the Rust leg failed. The defect thus predates the beta.5 changes. The session
logs show the CLI output; the Rust daemon logs do not survive cell teardown.

## CI and repair boundary

- Release CI `50681158177` failed. It checked the still-stable marketplace
  bundles against the prerelease stamp. Failures included version and package
  assertions, shipped hooks, a container runner listing no file and duplicate
  installer fixture packaging. Do not count this as a green CI run.
- R1 (`121af592d029`) and R2 (`1e069df9e27d`) have separate [first](../reviews/beta-5-fixes-r1.md)
  and [second](../reviews/beta-5-fixes-r2.md) reviews. R2 fixed the synthetic
  successor version. Its Node CI `50682339807` passed, but Rust `50682340007`
  and parity `50682339933` failed. A disappeared engine produced the wrong
  refusal; a large-walk projection encountered `WouldBlock`.
- `768935c3ae` restores the checked-open conflict. `d2f908b9c4` waits for
  baseline settlement and takes the cut after installing the synthetic walk;
  the guard still has to reject a changed tail. The original race was not
  independently reproduced. On this tree the isolated large-walk test passed
  ten times each with Node 26.13.0 and 22.19.0 as primary and the other as peer.
  The three checked-open tests passed, as did `daemon_service` (154 passed,
  12 ignored), daemon Clippy with warnings denied and `cargo fmt --check`.
  These checks do not validate the multi-file wait or change the shipped tag.
