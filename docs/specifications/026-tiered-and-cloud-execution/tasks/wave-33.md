# Spec 026 Wave 33: a remote host serves a tree only while it is its worktree's (row `026-96`)

Approved: the human, 2026-12-01, task 8e9f68fe ("Yes, fix it now"). The contract is `research/remote-tree-owner.md`: read it whole before any edit; its types, its four moments (M1 to M4) and its message are exact. The defect it closes: `research/remote-mixed-tree-failures.md`. Coordinator c600901c. One worker, one row. Shape: **slice**. Use /worker.

**Outcome.** A host whose tree was handed to another worktree writes nothing more there and answers no run from it: its next write, install, setup or run, and a run in flight at its end, fail with an error that makes the daemon count the host lost.

## Rules

- You are new to this repository. Read `CLAUDE.md`, `docs/styleguide.md`, the two research files above, then only the files named here.
- Edit only: `src/core/runner-host/remote/tree-owner.ts`, `src/core/runner-host/remote/tree-host.ts`, `src/core/runner-host/host.ts`, `src/core/runner-host/protocol.ts`, `src/core/runner-host/connection.ts`, the five new test files, and `test/runner-host/remote/lane-fixture.ts` only to add an optional member a new test needs (every existing caller unchanged). No file under `src/core/runner-host/remote/lane*.ts`, `machine-share.ts`, `lease.ts`, `connect.ts`, `src/core/not-run.ts`, `src/core/types/`, `src/core/scheduler/`, `src/core/daemon/`, `src/core/runner-host/remote/providers/`. Do not edit `docs/board*`, any `spec.md` or `status.md`.
- Change no existing test assertion and delete no existing test. If an existing test fails after your edit, stop and say which, before changing it.
- Test first: write each new test, run it, and keep its failing output for your notes; then make it pass.
- Squeal's own background results in this worktree can be wrong (this is the defect being fixed). Accept your work only on direct runs: `timeout 600 pnpm exec vitest run <paths> --maxWorkers=2`, one run at a time, explicit paths, always with the timeout. Never the full suite. Read `squeal status --wait 60000 <changed paths>` once before you finish and report it as a second opinion, pending as pending.
- Never connect to a real remote machine. In-process hosts only (`test/runner-host/fake-channel.ts` `inProcessHost`, `createTreeHost` on a temp directory, `test/runner-host/remote/lane-fixture.ts`). Do not edit `~/.config/squeal/remote.json` or `squeal.config.json`.
- Do not run `pnpm run build`; do not commit `plugins/*/dist`.
- Finish with `pnpm run lint` and `pnpm run typecheck` clean, commits on your branch, and a notes file `docs/specifications/026-tiered-and-cloud-execution/tasks/026-96/notes.md` (decisions the design did not settle, any name you changed from it, each new test's red output before the fix, what you did not verify).

## Seam and first edit

First edit: the new file `test/runner-host/remote/tree-owner.test.ts`, against `handOver` and the new `holds` of `tree-owner.ts` (design, "What the tree's owner record holds"). Then, in this order:

| File | Edit |
|---|---|
| `src/core/runner-host/remote/tree-owner.ts` | `TreeHold`, `HandOver.hold`, `holds(root, hold)`; `handOver` returns the hold; another owner's attach writes the taking record before `removeOtherTrees`, the sweep and the two `empty` calls, and the final record after them; a record without a mark and the same owner is written again with a mark, nothing removed. `readOwner` answers `null` for a taking record's empty `worktreeId` only if that keeps "another owner": check `handOver`'s `switched` stays true for it. The mark: `randomBytes(8).toString("hex")`. |
| `src/core/runner-host/protocol.ts` | `HostError.ends?: true`; `class HostEnds extends Error`; `errorOf` adds `ends: true` for a `HostEnds` and no key otherwise (`test/runner-host/protocol.test.ts` stays green unchanged). |
| `src/core/runner-host/remote/tree-host.ts` | keep the hold `tree(entries, owner)` got; a new member `held(): boolean` on `TreeHost` (true with no hold); M1 at the top of `write`, M2 at the top of `install` and `setup`, each throwing `HostEnds` with the design's message. |
| `src/core/runner-host/host.ts` | M3 and M4 in `runOf`, exactly where the design's table says. The `finally` of `runOf` runs as today. |
| `src/core/runner-host/connection.ts` | in `#receive`, a reply whose `e.ends` is true: `#lose(message.e.message, false)` first, then reject that request with the same `HostLost` (`this.#lost`). A plain error: as today. |

## The state reads this row adds, each with its pin

1. `handOver`: the taking record is written before the sweep. Pin: the `live` callback, called while `runs/` is emptied, sees `holds(root, <the last owner's hold>)` false and `owner.json` naming no owner.
2. `handOver`: the final record is written after the sweep. Pin: a taking record left on disk (write it by hand) makes the same claimant's next attach answer `switched: true`.
3. M1, M2: read before anything is written. Pin: after a refused `write`, the file is absent or unchanged and `files.json` is byte-equal.
4. M3: read before `differing` and `runDir`. Pin: the fake adapter's `run` count stays 0 and no directory appears under `runs/`.
5. M4: read after the proof's `blobs`. Pin: a `TreeHost` wrapped so that another owner's `tree` request runs inside `blobs` still gives an `ends` error.
6. `connection.ts`: the host is lost before the request settles. Pin: in the request's `catch`, `connection.lost` is that same `HostLost`, and `runnerHostGone(adapter)` is true in a proxy test.

## Done when

The five test files of the design's "Tests" table exist, were red before the fix for the reason they name, and pass; in `lane-tree-taken.test.ts` each scenario (E3a, E3b, E3c under local planning, E3d under `planning: "remote"`) makes the other worktree attach exactly once, inside A's first remote run, through a second `createTreeHost(remoteRoot)` and `tree(entries, { worktreeId: "other" })`, and asserts: the report holds no error from that run, `s.connects` has 2 entries, `s.remoteRuns` has 2 entries, and under `whenLost: "not-run"` with the second connect refused (`unreachable`) the report's `notRun` is `{ kind: "remote-lost", … }` whose `why` holds "another worktree"; one case under `whenLost: "local"` shows the files ran here. These stay green, unchanged: `timeout 600 pnpm exec vitest run test/runner-host/remote/tree-host-handover.test.ts test/runner-host/remote/connect-handover.test.ts test/runner-host/remote/tree-host-lock.test.ts test/runner-host/remote/tree-host.test.ts test/runner-host/lost.test.ts test/runner-host/host-proxy.test.ts test/runner-host/protocol.test.ts test/runner-host/remote/lane.test.ts test/runner-host/remote/lane-proof.test.ts test/runner-host/remote/lane-reconnect.test.ts test/runner-host/remote/lane-planning.test.ts --maxWorkers=2`.
