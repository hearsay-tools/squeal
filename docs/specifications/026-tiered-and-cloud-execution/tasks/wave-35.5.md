# Spec 026 Wave 35.5: repair of row 026-99 after review 0.1.734

Coordinator 50012cdc. Shape: **repair** on your branch `cez/7a856992` (candidate `cand/0.1.734` is your two commits plus the coordinator's build commit; do not touch the build). Read `reviews/0.1.734.md` (B1, B2, "Inputs for the repair") and `status.md`'s last 026-99 line. Use /worker.

## The decision (the human, 2026-12-01: "Q31 Release: B: give up after 30 seconds")

- B1 is accepted: a failed start runs the release a clean stop runs, and the daemon log and stored summary may carry its lines. Keep that; silence nothing.
- B2 is fixed by a cap on the failed start's release only: 30 s. When it runs out, `closeRunner`'s promise settles, the daemon exits with the same exit text, and one line is logged: `remote release did not finish in 30 s; left to the unused-machine prune`. After the cap fired, the assembly writes nothing more for the remote (its log lines, notes, summary rows) and never calls `release` again. A clean stop (`runnerSlot` held) is unchanged: no cap.

## Seam and first edit

`src/core/daemon/runner-assembly/assemble.ts`, the `closeRunner` fallback: race the release against a 30 s timer (exported constant; a test seam in `AssemblyParts` the daemon does not pass), clear the timer when the release settles, log the line through `host.log` when it fires. The "nothing written after the cap" gate goes in `runner-assembly/remote.ts`, where the remote's `log`, `note` and summary writes are routed. Files: those two, the tests under `test/daemon/runner-assembly/`, a new daemon-level test file `test/daemon/failed-start-release-daemon.test.ts` (inject the fake remote by mocking `assembleRunners` with `vi.mock`, as the review's probes did), and your notes. Not `daemon.ts`, not `src/core/runner-host/`; if the cap cannot work without them, stop and ask.

## Done when (each its own test, red without the change it pins)

1. Daemon level: a release that never settles: `daemon.exited` settles after the cap (fake timers or the seam), exit text `daemon exited: could not start: <build error>`, the cap line logged once.
2. Daemon level: a release that rejects: same exit text; `shutdown: runner.close failed: <error>` is the accepted line.
3. The cap fires and the release settles later: no log line, note or summary row written after the cap, `release` called once.
4. A stop requested during the capped wait: one release, one exit, at the cap at the latest.
5. A release that settles within the cap: no cap line, timer cleared (no pending timer keeps the process).
6. A clean stop whose release is slow: no cap line, waits as today.
Keep the six tests of wave 35 green, and `yields.test.ts` unchanged. Name each new moment (the timer, the gate's read) in the notes with its test.

Runs as wave 35 (`timeout 300 ... --maxWorkers=2`, Node 26 and 22.19, add the new file), lint, typecheck, `squeal status --wait 60000 <changed paths>`. Commit on your branch, append the notes.
