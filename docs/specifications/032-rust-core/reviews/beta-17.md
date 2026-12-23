PASS 149d40527df09c59a94d6fad6734f86f9183b366

Range: `80100ae1abdd79601864cfa9d9cb31513a29aae2..149d40527df09c59a94d6fad6734f86f9183b366`.
Zero blockers; one note. Reviewed under current process 6d, spec 032 D15,
and row 032-525 in `cez/60735288-records`.

## Verification

`export GIT_NO_REPLACE_OBJECTS=1`; HEAD matched and the worktree was clean.
From `rust/`, Rust 1.100.1, Node 26.13.0 with peer 22.19.0:

```sh
~/.cargo/bin/cargo test --locked -j 5 -p squeal-daemon --features dev-harness --lib boundary::live::settling:: -- --ignored --test-threads=1
```

**6 passed, 0 failed.** In an isolated candidate archive, replaced the 18
changed product source files with their verified beta.16 versions, retaining
the new tests and scripted peer. Same command: **4 passed, 2 failed**, exit
101. Saved-change delivery returned `Unavailable`; the two-worktree case
also returned `Unavailable` where a silent answer was required. The four
refusal controls passed. These test observable hook replies and acceptance,
not `Standing` internals. They use four files, not a 2,500-file timing case.

Restored candidate product bytes. Supplemental archive checks, with three
temporary test additions and reversed Node pairing, all passed. These are
not exact-tree certification:

- Same daemon command, filter `settling::reviewer_`: **3 passed**. An accepted
  failure stayed paid after rekeying; a report-only runtime input left unrelated
  news deliverable; a lockfile edit refused the saved failure.
- Filters `boundary::live::post_edit::` and `boundary::live::reread::`:
  **2 and 6 passed**, respectively.
- `~/.cargo/bin/cargo test --locked -j 5 -p squeal-cli --test cli status_wait::remote:: -- --test-threads=1`:
  **3 passed**, including stored-result confirmation, short-wait timeout,
  and dormant snapshots. All runners were disposable local fixtures.

Probes removed. Initial setup attempts selected Rust 1.99.1, then left the
archive unchanged; neither supplies red-proof evidence. `squeal checks`
listed zero test files and no Rust coverage. No affected Rust verdict is
claimed. Per brief, no pnpm checks, full suite, benchmark, installed-package
or rollback run. Exact-candidate CI is left to the coordinator and is
unverified here. Beta 6d replaces the stable benchmark gate.

## Note

**Proven observation limitation, non-blocking:**
`rust/crates/squeal-engine/src/assembly/remote/discover.rs:178` checks the
guest descriptor only after the listing and environment replies. Before
that, a hook can tell a saved failure or recovery under the previous guest
environment, even if a rerun on a changed guest would differ. This is the
same last-observed-environment limit as during execution, now extended through
settling. It does not expose the unfinished run's result. Treat it as a
limitation to name in beta notes, not a wrong returned run result. A different
reply sets `moved` before closure walks and ends the shortcut.

## What fits

No missing invalidation was found among the setters of `restart`,
`withdraw_next`, `problem`, `reconciling`, `deferred` or `withdrawals`.
Peer growth changes withdrawals; startup growth clears `stands`; a sibling
refuses it. Disk and settings comparisons cover edits, membership and lock
changes. Report learning precedes eligibility. Finished-run files retain
their running phase, so their old outcomes cannot become current.

The view borrows one publication. An asynchronous `moved` between its
standing reads is caught by the final control check; outer confirmation
still compares disk and durable evidence after projection. `scanned` admits
an existing publication, including `Soon`, but does not replace those checks.
Local runs, status, waits and explicit runs retain the ordinary status view.

The stamp's 43 files contain version pins, generated bundles and matching
fixture expectations only. Stable Codex and Antigravity pins remain 0.1.812.
No store, protocol or rollback mechanism changed. Preserve both disk
comparisons, startup learning and running phases in follow-up work.
