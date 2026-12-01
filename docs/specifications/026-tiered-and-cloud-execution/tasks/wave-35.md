# Spec 026 Wave 35: a failed start releases its remote machine (row `026-99`)

Approved: the human, 2026-12-01, task 8e9f68fe ("Q26 Machine: Fix it now"). The row is `docs/board/active/026-tiered-and-cloud-execution.md` 026-99 (was Triage `failed-start-remote-release`); the finding is `specifications/011-core/research/runner-assembly.md`, "Found, not changed", and its paragraph on `beginExit`, `closeRunner` and `withRemoteRelease`. Coordinator 50012cdc. One worker. Shape: **repair**. Use /worker.

## Outcome

A daemon start that fails after its remote exists releases the remote's machine before the daemon exits, exactly once, through the same release a clean stop uses; the user reads the same exit text; a start that fails before the remote exists and a clean stop behave as today.

## Read

`CLAUDE.md`, `docs/styleguide.md`, the research file above, `src/core/daemon/runner-assembly/assemble.ts` and `remote.ts`, `withRemoteRelease` and `DaemonRemote.release` in `src/core/runner-host/remote/daemon-lane.ts`, `beginExit` and `release`/`releaseOnce` in `src/core/runner-host/remote/machine-share.ts` (it is already once-guarded, waits for an acquire in flight, then sleeps or lets go as a clean stop does), `Daemon.#shutdown` and `#step` in `src/core/daemon/daemon.ts` (read only).

## Starting seam

`assemble.ts`, the returned `closeRunner`. Lead (yours to improve): when no composite is held, `closeRunner` returns `remoteSlot?.release()`; with one held, its close (`withRemoteRelease`) releases as today. The release then runs in `#shutdown`'s existing `runner.close` step, after the exit's note is written, under the same bounds a clean stop's release has (`closeMaster` 10 s, `EXIT_EVICT_MS`). Do not add a wait, a log line or a note; do not touch `daemon.ts` or any path a successful start runs. If the fix needs either, stop and ask the coordinator.

## Files

Yours: `src/core/daemon/runner-assembly/assemble.ts`, `test/daemon/runner-assembly/order.test.ts`, `test/daemon/runner-assembly/host.ts`, a new `test/daemon/runner-assembly/failed-start-release.test.ts`, notes at `docs/specifications/026-tiered-and-cloud-execution/tasks/026-99/notes.md`. Leave alone: `daemon.ts`, everything under `src/core/runner-host/`, `docs/board*`, `spec.md`, `status.md`.

## Done when (each its own test, each red when the release is removed)

1. The build throws after the remote exists, no acquire started (the CORNER test in `order.test.ts`, now asserting release once).
2. The build throws while an acquire is in flight: the acquire still aborts at `beginExit`, and the machine it delivers meanwhile is not left acquired. Use the real `createDaemonRemote` over the Agent37 mock and fake `ssh` of `test/runner-host/remote/daemon-lane-exit.test.ts` (its `setup`), behind a delegating `parts.remote` whose later `wrap` throws.
3. The build throws after the machine was acquired: released once, put to sleep or let go exactly as a clean stop's release (same mock calls as that file's "puts a machine acquired already to sleep at the exit").
4. The release rejects, and the release never settles: `opened` still rejects with the build's error (the daemon's exit text is built from it); `closeRunner` returns the release's own promise and adds no wait of its own.
5. A stop requested while the start is failing (`beginExit`, then `closeRunner` twice, as two shutdown callers would): one release.
6. An open rejects with the composite held: one release, through the composite's close, as today.

Every state read you add or move (store, lease record, clock, injected option) is a moment: name it in the notes with the test that pins it. `test/daemon/runner-assembly/yields.test.ts` stays green unchanged, or the notes name the new yield and why. Change no existing assertion other than the CORNER line; ask first.

Runs: `timeout 300 pnpm exec vitest run test/daemon/runner-assembly test/runner-host/remote/daemon-lane-exit.test.ts test/daemon/assembly-exit-remote.test.ts --maxWorkers=2`, also on Node 22.19 (`PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH`); `squeal status --wait 60000 <changed paths>` once before you finish. Never the full suite, never a real remote, no `pnpm run build`. Finish with `pnpm run lint` and `pnpm run typecheck` clean, commits on your branch, and the notes file (each new test's red output, the moments, what you did not verify).
