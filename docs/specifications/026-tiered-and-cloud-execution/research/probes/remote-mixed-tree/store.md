# Store excerpt, read 2026-12-01 about 13:00Z

Read-only, with `node:sqlite` (`queries/q.mjs`, `SQUEAL_STORE=<git common dir>/squeal/store.sqlite node queries/q.mjs queries/<file>.sql`). Times are UTC.

## Worktrees involved

| Store id | Worktree (task) | Daemon version | Role |
|---|---|---|---|
| `ecf0370e7e0d8c36` | 0b48821d (coordinator that found it) | 0.1.706 | the worktree told `PASS -> FAIL` |
| `ec60106087ae1d06` | 64a131aa | 0.1.706 | took machine `exm3lumgsj` at 11:37:16 |
| `ff94f1a03c262200` | 41d393f4 (lane T, branch `cez/41d393f4` at `build: 0.1.712`, then row 005-136) | 0.1.708 | took it at 11:38:31; its tree holds `src/core/delivery/session-rows/` |
| `126bc85e9733f51a` | 61e10b47 | 0.1.708 | took it at 11:44:16 |
| `3c934ce74c5fbb42` | 8690bf64 (lane T coordinator, `cand/0.1.712`) | 0.1.706 | never on `exm3lumgsj`; on `grvwg9ed82` 11:18 to 11:49 |

Which commit has what (`git show <commit>:<path>`):

| Commit | `test/cli/code-gate-stores-off.test.ts` | listed in `test/version-sensitive.txt` | `consumer-version.ts` imports `session-rows/` |
|---|---|---|---|
| `5d964ab70b` (0b48821d, revision 47) | yes | yes | no |
| `938f095ba0` (64a131aa's history at its claim) | no | no | no |
| `4e77253540`, `04b26dce60` (41d393f4) | no | no | yes (2 imports) |

## The four runs (`runs.sql`)

| Run | Revision | Started | Ended | Files |
|---|---|---|---|---|
| `e626e216` | 47 | 11:37:29.899 | 11:37:33.498 | `test/version-sensitive.test.ts` and 3 more |
| `da74bd72` | 47 | 11:44:17.413 | 11:45:55.399 | 92 test files |
| `d675e3d9` | 48 | 11:47:45.466 | 11:48:42.976 | `test/helpers/build-inputs.test.ts` among them |
| `9f6d4502` | 50 | 12:00:50.848 | 12:01:31.623 | |

## The false failures (`res.sql`, `tr.sql`)

| Check | Run | Recorded | Transition | Failure |
|---|---|---|---|---|
| `[unit] test/version-sensitive.test.ts > ... > has no entry that selects no test file` | `e626e216` | 11:37:33.498 | `PASS -> FAIL` 11:37:33.534 | `+ "test/cli/code-gate-stores-off.test.ts"` (an entry that selects no file) |
| `[isolated] test/harness/codex/packaging/stability.test.ts` (file) | `da74bd72` | 11:45:55.399 | `PASS -> FAIL` 11:45:55.491 | `Build failed with 12 errors` (`Could not resolve "./session-rows/io.js"`) |
| `[isolated] test/runner-host/remote/connect-process.test.ts` (file) | `da74bd72` | 11:45:55.399 | `PASS -> FAIL` 11:45:55.491; `FAIL -> PASS` at revision 50, 11:59:23 | same build failure |
| `[isolated] test/helpers/build-inputs.test.ts` (file) | `d675e3d9`, again `9f6d4502` | 11:48:42.975, 12:01:31.623 | first seen `FAIL` 11:48:43.069 | `the nested run failed` |

Known state at reading time (`ks.sql`): build-inputs `fail` current at revision 50; stability `unknown`; connect-process `pass`; version-sensitive `unknown` (later remote refusals named `session-rows` files).

## Run `da74bd72`: what the proof kept

The daemon's `report.json` for the run lists 8 files with a file-level error, 7 of them the same esbuild failure. The log line at 11:45:55.100 (`daemon-0b48821d.excerpt.log`) refuses 81 of the 92 files ("its tree stayed different at `src/core/delivery/consumer-version.ts`, `edits.ts`, ..."). The 11 kept were:

`collect-scope`, `collect-load`, `collect-early`, `lanes-retry` (test/code/gate), `connect-process`, `stability`, `pi/host`, `codex/runtime-release/network`, `opencode/bridge-client`, `opencode/lifecycle`, `node-pin/pinned`.

Of the 8 file errors, the kept ones are exactly `stability.test.ts` and `connect-process.test.ts`. The refused ones with the same esbuild error: `codex/adapter/runtime`, `opencode/bundle`, `pi/bundle`, `plugin-data-claude-code`, `pytest-bundle`.

Closures in `test_files` (shared by every worktree of the repository; read at 12:16, written by other worktrees, so they show the files' closures now, not the closure the remote planned at 11:44):

| Test file | Closure paths | `src/core/delivery/*` in it | `consumer-version.ts` |
|---|---|---|---|
| `connect-process.test.ts` | 131 | 0 | no |
| `stability.test.ts` | 1787 | 55 | yes |
| `build-inputs.test.ts` | 1749 | 63 | yes |
| `version-sensitive.test.ts` | 3227 | 0 | no (`code-gate-stores-off.test.ts`: yes) |

## Other results with the foreign folder's name (`aff.sql`)

Failures since 2026-12-01 00:00 whose text names `session-rows`: 0b48821d 1 (stability), 8690bf64 1, f0ea35b8 6, one removed worktree 16. Those three others are lane T's own `session-rows` tests, in trees that hold the folder; nothing here says they are false.
