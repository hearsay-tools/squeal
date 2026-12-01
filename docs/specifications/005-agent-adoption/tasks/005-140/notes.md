# Row 005-140 notes: stored bytes of the 21 per-session rows through a session's life

## Deliverables

Split into three phase files (each about 300 lines or under, no `vi.mock`, all pinned against main's unchanged source with an injected clock and `ensureBirthMarks` armed):

- `test/delivery/session-rows-bytes.test.ts` (261 lines, phase 1): steps 1 to 8b, pinning 13 rows (`consumerVersion`, `edits`, `editsLate`, `harnessProcess`, `holdTold`, `livenessTold`, `registered`, `registeredKeys`, `registrationOwed`, `revisionTold`, `slowTierTold`, `turn`, `viewMark`).
- `test/delivery/session-rows-bytes-hooks.test.ts` (301 lines, phase 2): steps 9 to 16, pinning 11 rows (7 new: `commitTold`, `countsOwed`, `groupTiersTold`, `leaving`, `stopWait`, `testCommandDenied`, `uncoveredTold`; plus `edits`, `revisionTold`, `turn`, `viewMark`).
- `test/delivery/session-rows-bytes-end.test.ts` (280 lines, phase 3): steps 17 to 20, pinning 12 rows (1 new: `registeredLeft`; plus `consumerVersion`, `edits`, `editsLate`, `harnessProcess`, `livenessTold`, `registered`, `revisionTold`, `stopWait`, `turn`, `uncoveredTold`, `viewMark`).

Union across the three files: all 21 per-session meta rows (`WORKTREE_META_ROWS`). No stored value holds a temp path or host fact; every comparison is exact raw JSON string equality (`store.meta.get(worktreeMetaKey(row, worktreeId))`).

## Steps and pinned rows

| Step | Action (public path) | Rows pinned in step |
| --- | --- | --- |
| 1 | Fresh registration of `s1` with listed test files (`delivery.register`) | `consumerVersion`, `edits`, `harnessProcess`, `livenessTold`, `registered`, `registeredKeys`, `registrationOwed`, `revisionTold`, `slowTierTold`, `turn`, `viewMark` |
| 2 | Registration text handed over (`delivery.registrationSent`) | `registrationOwed` |
| 3 | Second session `s2` registration (`delivery.register`) | `consumerVersion`, `edits`, `harnessProcess`, `livenessTold`, `registered`, `registeredKeys`, `revisionTold`, `slowTierTold`, `turn`, `viewMark` |
| 4 | Tool boundary with new `pass-to-fail` (`delivery.onToolBoundary`) | `revisionTold` |
| 5 | Own edit and first-edit line (`delivery.onToolBoundary`, `sawEdit`) | `edits`, `revisionTold` |
| 6 | Late notice (`delivery.onToolBoundary`, `editsLate`) | `editsLate` |
| 7 | Caught up after late notice (`delivery.onToolBoundary`, `caughtUp`) | `edits`, `editsLate` |
| 8a | Merge hold starts (`delivery.onToolBoundary`, `holds`) | `holdTold` |
| 8b | Merge hold ends (`delivery.onToolBoundary`, `holds`) | `holdTold` |
| 9 | Commit report told with `checks` policy (`delivery.onToolBoundary`) | `commitTold`, `groupTiersTold` |
| 10a | `s2` registers while test files are unlisted (`delivery.register`) | `commitTold`, `countsOwed`, `groupTiersTold`, `viewMark` |
| 10b | Test files listed again; `s2` pays owed counts (`delivery.onToolBoundary`) | `commitTold`, `countsOwed` |
| 11 | Uncovered path told (`uncoveredEditLine` via `withContext`) | `uncoveredTold` |
| 12 | Test-command deny (`testCommandOf` + `denyCurrentTestCommand`) | `testCommandDenied` |
| 13 | Stop with a hold counted (`stopTurn`) | `commitTold`, `groupTiersTold`, `revisionTold`, `turn` |
| 13b | Leaving mark seeded (`markLeaving`, as `session-rows-life.test.ts`) | `leaving` |
| 14 | Prompt clears `stopHolds` and `leaving` (`submitPrompt`) | `leaving`, `turn` |
| 15a | `endTurn` with handoff while `FAST` is queued (`delivery.endTurn`) | `turn` |
| 15b | Waiting Stop entry records `stopWait` (`stopSlow`) | `stopWait` |
| 16 | Waiter's delivery wakes idle `s1` (`delivery.waitForDelta`) | `edits`, `groupTiersTold`, `revisionTold`, `turn` |
| 17 | Second registration of `s1` while still registered (`delivery.register`) | `consumerVersion`, `editsLate`, `stopWait`, `viewMark` |
| 18 | Unregister `s1` (`delivery.unregister`) | `consumerVersion`, `edits`, `editsLate`, `harnessProcess`, `livenessTold`, `registered`, `registeredLeft`, `revisionTold`, `turn`, `uncoveredTold` |
| 19 | Fresh registration of `s1` takes up parked registration after revision gap (`delivery.register`) | `consumerVersion`, `edits`, `harnessProcess`, `livenessTold`, `registered`, `registeredLeft`, `revisionTold`, `turn`, `uncoveredTold`, `viewMark` |
| 20 | 12-hour expiry of `s2` while `s1` stays (`expireConsumers`) | `consumerVersion`, `edits`, `harnessProcess`, `livenessTold`, `revisionTold`, `turn` |

## Mutation probes

Run in a detached scratch worktree (`git worktree add --detach "$SCR" HEAD`, symlinked `node_modules`), restoring `src/` between probes and removing the scratch worktree afterwards. This worktree's `src/` was never modified.

| Probe | Mutation in scratch copy | Test run | Result |
| --- | --- | --- | --- |
| 1 | `src/core/delivery/edits.ts:84` (`startEdits`): `{ since: revision, said }` -> `{ said, since: revision }` | `timeout 600 node_modules/.bin/vitest run test/delivery/session-rows-bytes.test.ts` | Failed at step 1 (exit 1): expected `"edits": "{\"s1\\nmain\":{\"since\":1,\"said\":false}}"`, received `"{\"s1\\nmain\":{\"said\":false,\"since\":1}}"` |
| 2 | `src/core/delivery/register.ts:71` (`registerNow`): `{ mark, at }` -> `{ at, mark }` | `timeout 600 node_modules/.bin/vitest run test/delivery/session-rows-bytes.test.ts` | Failed at step 1 (exit 1): expected `"viewMark": "{\"s1\\nmain\":{\"mark\":2,\"at\":1000000}}"`, received `"{\"s1\\nmain\":{\"at\":1000000,\"mark\":2}}"` |

## Notes

- `seedStore` opens a store without arming `state_born` triggers, so each phase calls `ensureBirthMarks(store)` as a live daemon does; without it `viewMark` stays unwritten.
- In step 15b (`stopSlow`), `now` is kept equal to step 15a's `endTurn` timestamp so `turn.handoff.at >= now() - performance.now() - STOP_SLOW_HANDOFF_SLACK_MS` holds on the first poll regardless of process uptime.
- `leaving` is cleared before `stopTurn` returns in every normal subagent Stop (only an abrupt timeout leaves it set), so step 13b seeds it via `markLeaving` as `test/delivery/session-rows-life.test.ts` does, and step 14 (`submitPrompt`) pins both its written bytes and its clearing to `{}`.
