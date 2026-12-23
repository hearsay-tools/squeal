# 032-497: which TS writers did the installer confirm?

**Wait for both writers in the positive test. Keep refusal on a late arrival.**
A store first visible in scan B would explain the refusal. The failed run
does not show whether that happened. Static reading only, 2026-12-22. No reproduction.

| Question | Finding at beta.7 R7 | Evidence |
| --- | --- | --- |
| What failed? | The installer rejected the second inventory before signalling. The differing record is unknown. | inferred from the retained failure and `install.sh:1442–1459` |
| Is this new since beta.7 R6? | No change to this code or fixture. No measured comparison of the two scans. | read in source code, R6 and R7 |
| Does the linked root explain it? | Not by itself. Both normal working directories resolve to the same locked worktree. | read in source code |
| Is one ready daemon enough? | No. Even the empty first count issues code writes. The shared writer can appear later. | read in source code |
| What would distinguish a real change? | Record both accepted inventories and the identity evidence for additions and omissions. Force a late writer separately. | inferred |

## What the log establishes

**Inferred, R7.** The retained `beta7/497-fragment` lines 1–9, 17 from
[Node 22 shard 5](https://github.com/hearsay-tools/squeal/actions/runs/51032297109/job/157559162615)
show one confirmation line, TS daemon PID 67733 at the linked tree, then
`daemon list changed; retry`. Exit 1, one failed, 4,137 passed, 58 skipped.
The [task record](../tasks/beta-7.md#497-installer-inventory-at-startup)
keeps CI failed. No second list, store PID, child exit or probe trace. No
proof that the store was absent from the machine or that TS malfunctioned.

**Read in source code.** `git show`, `git ls-tree` and `git diff --name-status`
with `GIT_NO_REPLACE_OBJECTS=1`:

- R7 `a9ea7ce8727c3d97bdfe4fe10ee7d2def1151515` vs beta.7 R6
  `14073f2a774674e88078ece649fa5de3106d4b91`: only the prior review and four
  files under Rust `status_wait/` differ. Same `install.sh` (`48288e6acc`),
  `test/cli/install-sh-rust.test.ts` (`3726ddc198`) and bundled TS CLI
  (`plugins/claude-code/dist/cli/squeal.mjs`, `914455da35`).
- That CLI reports **0.2.0-beta.7**, not stable. Against `v0.1.812`
  (`ace84ed8f3eb094a23aca0bf28fb20aa36366dfe`) the CLI diff is the version
  and a remote bootstrap change. The daemon, code pass and store-process
  sources and bundled relay/writer are unchanged. Stable's installer lacks
  this native path. The older `032-r6-02` checkpoint `662076ccf4` already
  had both guards (`install.sh:1210–1214`) but not the intervening early
  drain. It is **not** beta.7 R6. No timing conclusion follows.

## The two scans

**Read in source code, R7.** `test/cli/install-sh-rust.test.ts:66–129,
466–520,548–561,906–918` creates a private HOME and runtime directory. Let
`C` be the main tree's real `.git`, `W` the main or linked checkout, and
`h` the first 16 hex digits of SHA-256. It starts the bundled `node …/squeal.mjs
daemon .` in `W` with `{}` config. `expectDrain` via `withWriter` waits only
for `C/squeal/locks/h(W).sqlite` to exist. Packaging a version-reporting
shell stub before `--native --version 0.2.0-beta.7 --pi --yes` is not a
barrier. Success checks the daemon line and PID disappearance, not the
store. Finally it attempts SIGKILL on the child and awaits exit even on error.

`install.sh:2276–2280` discovers A, checks loaded code, prints A, then
`stop` discovers B. `--yes` skips only the prompt. The extra `ps` for
`drain(true,A)` includes PPIDs, excludes covered descendants and does not
refresh A (`1551–1598`). Each discovery shortlists the user's `pid=,args=`
rows. Linux `probe` checks HOME, NUL-separated script/role/root arguments
and open descriptors (`1181–1253,1294–1296,1370–1391`).

- From `W`, `.` resolves directly. From `C/squeal`, match the open lock
  hash against canonical clone roots, checking linked `gitdir` both ways,
  HEAD and `commondir` (`887–920`). A bad relative resolution or mismatched
  daemon lock has its own error. The cwd itself is not compared. No
  candidate lock at all can instead drop the row (`1219`).
- `store-process C --store code` needs the open `C/squeal/locks/store-code.sqlite`
  and the matching common dir. It prints **`dirname(C)`**, not linked `W`.
- `same` is deep equality (`697`). TS records contain PID, kind, roots,
  common, full `ps` args, undefined exe and null incarnation. Not an OS
  start-time check. An addition or changed record in B, even changed args
  at one PID, trips `1444`. An A record missing from B trips `1446` only
  if the PID still looks alive. Linux counts missing or Z/X/x as gone
  (`1090–1099`). Order alone and simple exit alone do not trip either.
  A missed shortlist, skipped probe or lock closed before exit can leave a
  live PID unmatched. A reused PID is not necessarily the same process.

Only afterwards does `stop` re-probe, SIGTERM TS worktree writers and wait,
then handle remaining stores, rescan and checkpoint (`1447–1484`). A later
arrival there has a different error. On signal the daemon closes its passes
and relay before releasing its lock. The relay can notify its own children
with SIGUSR2 and release its lease. The store can therefore exit without a
second installer signal (`src/cli/{daemon,store-process}.ts`, `src/core/daemon/daemon.ts:259–265,1668–1743`,
`src/core/store-process/{release.ts:57–75,relay-thread.ts:214–224,server.ts:160–168}`).

## Why wait for two?

**Read in source code, R7 and stable.** Paths below are under `src/core/`.

1. `daemon/{open.ts:85–153,lock.ts:83–114,scratch.ts:185–214}`: file creation
   precedes exclusive ownership, main-store open and the cwd move. The daemon
   serves pings before registration. It starts the code pass asynchronously;
   `ready` after `code.nudge()` does not await its writes
   (`daemon/daemon.ts:230–253,513–549,902–954,1058–1119`).
2. A detached Git worktree alone is not Squeal's marked commit mode
   (`daemon/commit-mode.ts:104–113`). Complexity defaults on (`types/policy.ts:615`).
   Even with zero matching files, a missing cursor means first count.
   `stageQuiet` clears staged rows with an unconditional DELETE, then the
   pass writes its cursor (`code/pass/{index.ts:166–205,cursor.ts:110–112,
   pass.ts:69–111,stage.ts:40–42,62–67,157–175,end.ts:25–29}`, `code/store/states.ts:250–253`).
3. A nonempty batch goes through `delivery/sending-connection.ts:185–192,325–329`
   and `store-process/relay.ts:127–172,238–264`. The relay itself opens and
   releases the store lock to test availability. On the first free probe it
   attempts a detached spawn and writes directly without waiting for service
   (`store-process/{relay-thread.ts:97–110,owner.ts:146–153,spawn.ts:44–79}`).
   Neither lock pathname, `code.sqlite`, nor a completed write proves service.
   A successful spawn is not guaranteed. The store takes its lock, awaits
   `writer.ready`, then binds (`store-process/server.ts:101–114,191–209,241–254`).
   Discovery sees an open lock descriptor, not SQLite ownership or the
   socket. It can count a starting store, even before exclusive acquisition.

## Smallest discriminating check, not run

**Inferred, R7.** After separate authorization, use an isolated Linux Node
22.19.0 external harness, no TypeScript or product edits. One installation
per fresh fixture. Change only the positive setup and assertions, not
`withWriter` globally: negative cases deliberately use fake lock holders
(`test/cli/install-sh-rust.test.ts:859–904`). Keep the original time bounds.

- **Positive, main and linked.** Before installation require bounded
  replies to newline-delimited `{"type":"ping"}` on both sockets directly
  under the fixture’s short `XDG_RUNTIME_DIR`:
  `squeal-h(W).sock` (spawned PID, root `W`, worktreeId `h(W)`) and
  `squeal-code-h(C).sock` (distinct PID, root `C`, worktreeId `""`). Require
  schema 1, ok, ping, expected version and phase `ready`. Pin endpoint and
  `startedAt` for each, check both still live and holding their respective
  lock files. Fail setup on timeout or replacement. This proves readiness
  then, not future stability. Require both exact PID/root lines, successful
  switch and both processes gone before teardown. A socket name alone as in
  `rust/crates/squeal-cli/tests/update/live.rs:77–89` is weaker. See
  `daemon/{paths.ts,client.ts:50–142,socket-requests.ts:92–111}` and
  `store-process/{paths.ts,server.ts:191–209}`.
- **Late arrival, linked.** Use `test/daemon/pause-preload.mjs` with
  `SQUEAL_TEST_PAUSE=store-open` on the child launch only. Verify it stopped at
  `daemon/daemon.ts:238`, after the worktree lock, before the relay. Let
  the first real scan run. Gate only the second exact `pid=,args=` query
  with a fixture `ps` wrapper, not the intervening `pid=,ppid=,args=`.
  Send SIGCONT to the child, await both ready identities, then exec real `ps`
  unchanged. Require A = daemon, B = same daemon plus store, refusal at
  `1444`, neither signalled by the installer, both alive and no published switch. Always resume and clean up
  both. This tests a real addition, unlike hiding a row (`test/cli/install-sh-rust.test.ts:953–980`).
- **Attribution.** For an unforced failing run retain sanitized A/B records
  at the actual comparison, guard taken, per-PID rejection reasons, argv,
  cwd, lock targets, OS start identity and exit state at each scan. A
  diagnostic copy must not change the decision. Capture only fixture
  processes and distinguish first open from an earlier missed descriptor. Raw `ps` alone misses
  filtering. A newly eligible store warrants refusal. If the same eligible
  writers persist, trace the lost or varying field before calling a false
  positive. Uncertainty still requires refusal.

Cost: two bounded readiness probes per positive setup and one controlled
ordering case, plus tracing to diagnose a natural failure. Duration and
frequency are unmeasured. Neither forced ordering nor a green rerun can
recover the missing R7 scan. No retry, relaxed comparison or TS change.
