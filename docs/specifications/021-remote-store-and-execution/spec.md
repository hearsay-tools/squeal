# Store contention and runner hosts, local and over SSH

Stage: approved by the human 2026-11-11 ("Spec 021: Approve, build"; remote lost: "Run locally"). Written 2026-11-11 from `research/store-contention.md`, `research/runner-split.md`, `research/daemon-model.md` and `research/cpu-budget.md`, after the human's "Spec all five steps".

## Problem

Two problems share one cause: every worktree's daemon does everything in one process, and every process writes one SQLite file.

1. **The store fails under contention.** One clone has one store file. Every daemon, every hook and eight CLI commands write it, and SQLite admits one writer at a time. More than 40 lock failures are on record (`store-contention.md` Q1). Two classes are open. One-shot CLI writes give up after 1 to 2 s and do not retry: `hold` reports nothing on hold and still runs the command (#162, #186), `stop` reports success without its mark (#158), `start` cannot clear the mark (#108); about 20 reports since 2026-11-06. Daemon writes outside the retry path leave a revision applied late or a file without a key (#138, row 011-104). Live, cezar's daemons held the write lock 55% of one 4-minute window in holds up to 1.2 s, hooks held it 0.9 to 1.8 s to write one page, and cezar's daemons spent 21% of their main-thread samples in SQLite's busy wait (`store-contention.md` Q3, `daemon-model.md` Q1). No incident since 2026-10-09 named the holder.
2. **Test runs cannot leave the daemon.** The Vitest instance runs inside the daemon process (019-04). A runner crash or a blocked transform stops the daemon's socket and heartbeat; on 2026-11-11 one cezar daemon's main thread ran at 100% for 2 minutes with a heartbeat 4 minutes old (`daemon-model.md` Q1). And test runs cannot move to another machine. This host was above the slowdown knee (16 busy vCPUs) in 10 to 43% of samples per day from 3 to 10 November; test runs were 82% of busy CPU, and Squeal's background tiers 94% of Squeal's work above the knee (`remote-execution.md` Q1).

The human rejected moving the whole workspace to another machine ("just shrugging off the problem") and asked for "a good primitive that could contain this properly".

## Goals

1. No one-shot command reports success after a failed store write, and none fails on a lock whose holder ends within its bound (#162, #186, #158, #108).
2. No daemon write that can be busy is lost or left unretried (#138, 011-104).
3. The longest regular holders are shorter, and any write transaction over 250 ms names itself in the daemon log, so the next incident names its holder.
4. **The runner host** is the primitive: one process per worktree root and runner, which hosts the project's own runner adapter and answers a small protocol over its stdin and stdout. The daemon drives it the same way as a local child or as `ssh <host> squeal runner-host <root>`.
5. A runner crash or hang no longer stops the daemon.
6. A user can send one runner's background tiers to one SSH host they name, opt-in. A remote result is stored only when the remote tree is proven equal to the revision and the remote environment equals the local one.
7. Hooks and CLI commands write through the serving daemon, so the daemons are the only regular writers.
8. A measurement, after goals 1 to 7, decides whether one daemon per clone is needed.
9. Nothing is tuned to this host (the human, 2026-11-07).

## Non-goals

- A live or remote store, or another engine. The git-ref route of spec 018 shares main's results (`store-service.md`); no engine on the list gives multi-process concurrent writes Squeal can ship (`store-contention.md` Q4).
- Splitting the store file into per-worktree files. Only if the lock stays busy more than about half the time after this spec (`store-contention.md` Q6), with its cross-file atomicity cost.
- One daemon per clone. Goal 8 measures whether it is needed; its design is a later amendment (`daemon-model.md` Q6 step 5).
- Mutagen, rsync on every save, or any sync tool beside the protocol (`remote-execution.md` Q3: Mutagen's `flush` reported success with stale and missing files).
- Machines started on demand (boat.dev and others). SSH is the surface they share (`remote-execution.md` Q5); a later spec may start one and hand its SSH target to D11.
- Edit tiers on a remote host, and coverage on a remote lane, in this spec.
- A shared pool of runner hosts across repositories (`daemon-model.md` Q2 (c): it fixes no store failure and saves no memory).

## Design

### Part 1: the store, one file, used correctly

#### D1. One-shot writers retry and report honestly

`hold`, the `stop` mark, the mark clear in `start`, and `start`'s handoff claim use the bounded retry of row 011-212 (`whileBusy`, `src/cli/store-writes.ts`): 2 s per try inside a 10 s bound. When the write does not land within the bound:

- `hold` does not start the held command. It exits non-zero and names the holder when D5 can (#162).
- `stop --until-start` exits non-zero: "could not record the stop: the store is busy" (#158). Amended 2026-11-26 (row 021-39, #285): each worktree's stop mark now lives in an atomic per-worktree file `<commonDir>/squeal/locks/<worktreeId>.sqlite.stopped`, serialized per worktree by `<lockFile>.stopped.lock`, so another worktree daemon's `store.sqlite` write lock no longer stalls `stop` or drops the mark; `readStop`, `stopHolds`, and `clearStoppedMark` retain read/clear fallback for legacy `meta` `daemon-stopped:<id>` rows (with `whileBusy` and D15 routing when a legacy row exists), and filesystem write failures still exit 1 for `--until-start` and warn + exit 0 for plain `stop`.
- `start` exits non-zero when the mark is still there (#108).

A test holds `BEGIN IMMEDIATE` in a second process for 1.5 s (the fixture holder of `store-contention.md` Q3) and for longer than the bound, and checks both outcomes for each command.

#### D2. Daemon writes go through the retried path

Revision apply, refinement apply, socket requests that write (retry, promote, focus, group, full suite), `#reconcilePaths`, CI import, `#register`, the baseline's ledger commit and shutdown use the sliced, retried path of 001-422 (`src/core/store/busy.ts`) instead of one 5 s wait. A refinement that throws is queued again, not dropped (#138; `runner-work.ts:315`). A revision whose apply is still busy stays pending and is applied by the next pass, never skipped (011-104).

#### D3. Shorter holds

- The hook's hand-off hold (`delivery/held-connection.ts`, row 011-288) no longer waits on `code.sqlite` or for the host to read its output while it holds `store.sqlite`. Whatever it reads from the code store, it reads before it takes the write lock. The rule it protects (a report is marked delivered only once the host has it) stays; how is the worker's choice, within: no wait on another file and no wait on the host inside the hold.
- Any write transaction that holds the lock for more than 250 ms writes one daemon log line with its operation name, duration and rows written, to the worktree's daemon log `<commonDir>/squeal/logs/daemon-<worktree id>.log` (001 D10; row 021-32, 2026-11-14: until then a spawned daemon's lines went to `/dev/null`) (2026-11-11: frames cannot be read without dropping the lock; see status). This finds the daemons' 0-frame holds of up to 1.2 s (`store-contention.md` open question 1).
- Import (`transfer-import.ts`) and prune write in slices like tier records. After each slice, the lock stays free for as long as the slice held it, at least 10 ms, so a writer in another process gets turns; the code-store prune runs as slices of the same driver after the main store's (amended 2026-11-14, row 011-350, GitHub #220: back-to-back transactions let a waiter in 0 times in 8 s, `../020-quality-gate/research/issue-220.md` Q1).

#### D4. WAL size

The store sets `journal_size_limit` and the daemon runs a `TRUNCATE` checkpoint when it has been idle for a minute and holds no read. This bounds the WAL (cezar's was 443 MB beside 4.0 GB) and the recovery work that failed readers in #8. Values are the worker's, measured on a copy of cezar's store.

#### D5. Naming the holder

`squeal ps --locks` (Linux) lists the processes that hold or wait for each store's write lock, from `/proc/locks` on byte 120 of the `-shm` file, without opening the database (`store-contention.md` Q3, `probes/store-contention/lock-watch.mjs`). The busy messages of D1 name the holder's pid and command when this source exists. Elsewhere they say the holder is not known.

### Part 2: the runner host

#### D6. The process and its protocol

`squeal runner-host <root> --runner <name>` is a process that builds the project's own adapter for one runner over one root (`createVitestAdapter`, `createNodeTestAdapter`, `createPytestAdapter`), with the root as its working directory (`runner-split.md` Q2: otherwise failure text changes). It never opens the store. It speaks request and reply over stdin and stdout, one JSON object per line, each line starting with a fixed marker; its own stdout and every library's go to stderr (`runner-split.md` Q3).

Messages, shaped by `RunnerAdapter` (`src/core/types/runner.ts`):

| Message | Answer |
|---|---|
| `start` with protocol version, Squeal version, policy values (the adapter's `exclude`, `observe` and similar options as data) | the environment descriptor (spec 018 D1), the values the runner's traits answer from (the files the listing left out, Vitest's widths), capabilities |
| `testFiles`, `enumerate`, `closure`, `invalidate`, `affected` | the adapter's answer, paths relative to the root |
| `blobs` with paths | the git blob id of each path, or absent |
| `run` with files, run options and the expected blob ids of each file's closure | streamed `fileEnded` events, then the `RunReport`, observed inputs, the blob ids of closure and observed paths after the run, and the run's log files |
| `cancel` | the cancelled run still answers once |
| `close` | the host closes its adapter and exits |

Events from the host: `note` and `optimizer` (today's callbacks), and a new values message when an instance restart changes those values. `beforeForce` runs on the host. Every request has a deadline the daemon sets. When its input ends, the host stops its run and its workers and exits (`runner-split.md` Q6: 1.5 s in the prototype). Protocol versions are compared at `start`; a host of another Squeal version is refused.

Prior art for this shape: the LSP's process per root and the Bazel worker protocol (framed JSON over stdio, a handshake, one answer per cancelled request), Develocity Test Distribution for declared inputs and path mapping (`daemon-model.md` Q3, `runner-split.md` Q7).

#### D7. The daemon's side

A proxy adapter implements `RunnerAdapter` by sending these messages. It is one more `create` under `createRecoveringRunner` (`src/core/daemon/daemon.ts`). Watcher, hashing, keys, scheduler, store, the stability check and delivery stay in the daemon. Its traits are its runner kind's (011 C14), answering from the values the host last reported. A host that exits or misses a deadline is a run that did not complete (`crashed` or `timed-out`, every check of the tier `unknown`); the recovering runner starts a new host.

#### D8. Local runner hosts first

The daemon starts its Vitest runner as a local runner host child: same messages over a pipe, no SSH. Its environment and `execPath` come from the worktree's hook, as the daemon's do today. node:test and pytest follow in later rows of this spec, by the same cut (`runner-split.md` Q5). Cost: 26 to 46 MiB per worktree and runner (`daemon-model.md` Q7), one more process in `squeal ps`. Nothing for the user to set up.

Amended 2026-11-12: the cost estimate was wrong. On this host a Vitest runner host held 0.3 to 1.6 GB and each node:test host 20 to 100 MB, for as long as its daemon lived; 14 cezar daemons held 9.1 GB beside 6.4 GB in Vitest hosts and 1.3 GB in node:test hosts (the coordinator's survey before an out-of-memory stop, `status.md` 2026-11-12). D20 bounds a host's life.

### Part 3: a runner host over SSH

#### D9. Opt-in, and where the target lives

A remote lane is off by default (vision principle 8). The SSH target is per user, not per repository, because a host name and its access are the user's: a user-level setting names, per repository (by its remote URL or path), the SSH target, the runner and the lanes it serves. The repository's `squeal.config.json` may forbid remote lanes. `squeal status` names the target whenever a lane is remote. Exact names and file are the first row's choice, listed in open question 1.

Amended 2026-12-04: spec 026 Part 6, D30, names the user-level file `~/.config/squeal/pools.json`, read as `remote.json` when `pools.json` is absent, and the command `squeal pools`. `remote.allowed: false` forbids remote pools and lanes but keeps a `local` pool's cap.

#### D10. The tree on the remote

- First connect: the daemon sends every tracked and every non-ignored untracked file of the worktree, never an ignored one (`remote-execution.md` Q3: Mutagen copied a git-ignored `.env`). The remote root is a directory the host owns under its cache directory, one per local worktree.
- Each revision: the daemon sends the changed paths with their bytes and blob ids in one message; the host writes them and answers `invalidate` and `affected` (`runner-split.md` recommendation 2: two messages per revision).
- Dependencies: the host installs from the lockfile with the project's package manager when the lockfile's blob differs from its last install. This runs the project's install scripts on the remote, as tests run its code there; the opt-in of D9 covers both. A failed install is the existing runner failure ("vitest/node does not resolve ...").

#### D11. Proof and environment

A remote result is stored only when both hold:

1. **The tree is proven.** The host's blob ids of the run's closure, before and after the run, and of its observed inputs after the run, equal the revision's (`runner-split.md` Q3; the remote form of `changedSince`). The closure includes each test file's declared inputs, the files policy `inputs` selects for it, as its key holds them, always taken from this worktree, also when the host plans (D8.3) (row 018-106, 2026-12-11: a run on a tree without a declared input was stored at a key that held it). A difference is a refusal: nothing is stored, the daemon sends the files again and retries once.
2. **The environment is equal.** `compareEnvironment` (spec 018 D1) of the host's descriptor against the local one answers `equal`. 018's `passes` tolerance for CI does not apply. A difference is a refusal and status names it ("remote Node v24.21.0, this worktree v24.22.1"). Without this rule a remote on another Node patch version passed under the local key (`runner-split.md` Q6).

#### D12. Which work goes remote

The first remote lane carries background tiers (start and restart baselines, backlog) of one runner, Vitest first. Edit tiers stay local. Coverage is off on the remote lane until a later row converts coverage payloads to relative records on the host (`runner-split.md` Q2).

#### D13. When the remote is lost or hung

Every message has a deadline; nothing else notices a hung remote (`runner-split.md` Q6, `remote-execution.md` Q6). A run on a lost or hung remote ends incomplete: its checks are `unknown`, never a failure and never a pass. Then the policy decides, set per project by the user (the human, 2026-11-11: "Policy setting"; default "Run locally"):

- `local` (default): the lane's files run locally, under the CPU budget of D18, and status says "remote <target> unreachable since <time>; running here". The daemon tries to reconnect with backoff and moves the lane back when the remote answers.
- `not-run`: the lane's files stay not run, and status says "remote <target> unreachable since <time>; N files not run".

#### D14. Squeal on the remote

At first connect the daemon copies its own runtime bundle over the same SSH connection to `<remote cache>/squeal/<version>/`, verifies a checksum, and starts `squeal runner-host` from there (the human, 2026-11-11: "Daemon copies itself"). A version already present is reused. Node on the remote is the user's; D11's environment check refuses a different Node version. Squeal never installs Node, never edits the remote's shell profile, and never reads or forwards credentials: SSH runs as the user's `ssh` with the user's own configuration.

### Part 4: writes through the daemon

#### D15. Hooks and CLI send writes to the serving daemon

When a daemon serves the worktree, hooks and the writing CLI commands (`stop`, `start`, `hold`, `retry`, `import`, named waits) send their writes to its socket, and the daemon writes them in its own retried path. They write the store directly only when no daemon serves, with D1's bound. The daemons are then the only regular writers. `daemon-model.md` Q2 counts 8 transaction call sites in `src/cli` and `src/harness` to move.

### Part 5: the gate for one daemon per clone

#### D16. Measure, then decide

After Parts 1 to 4 have shipped and run for a week, a research row repeats `store-contention.md` Q3's lock watch and `daemon-model.md` Q1's main-thread sampling on the same stores. If daemons still wait on each other's lock in more than 5% of main-thread samples, or the lock is busy more than half of a 25-minute window, the coordinator proposes one daemon per clone (`daemon-model.md` Q2 (a)) as an amendment, for the human. Otherwise this spec ends here.

### D17. Status and `squeal ps`

`squeal ps` lists runner hosts under their daemon, local or remote with the target. `squeal status` names a remote lane, its last proof or refusal, and an unreachable target (D13). Busy messages name the holder (D5).

### D18. A CPU budget for background runs

From `research/cpu-budget.md` (row 021-06), a replay of 2026-11-04 to 2026-11-11 on recorded runs and sar history.

**What a budget does, measured by replay.** The human asked whether a ceiling would finish work sooner because runs stop competing. For CPU, yes: Squeal spends 9.5% less CPU, because each background file costs 7% less on a quieter host and 2.5% of background work need not run once a later revision or a removed worktree overtakes it. Agents' own test runs get 8.8% faster and edit tiers 6.4% faster; host time above 20 busy vCPUs halves (13.2% to 6.7%). For background results, no: every budget delivers them later on this host, a median 9 s and a p90 2.4 min per tier, backlog p90 30 to 47 min. Other load alone sat at 12 cores or more in 106 of 107 samples above 20 busy, so background's own work rate still rose with each core it took. A budget finishes background work sooner only where Squeal's background alone pushes a machine past its throughput peak, such as a quiet laptop (`cpu-budget.md` Q1, Q4).

**The budget (the human, 2026-11-11: "75% cpu can be a default, but it needs to be configurable. I'd keep it simple").** A ceiling on the host's busy CPUs for background work, taken from the machine itself:

- Ceiling: a share of the CPUs the machine reports (`os.availableParallelism()`), default 75%, set per user in the existing capacity settings beside `capacity.hostSlots` as `capacity.backgroundShare` (a number from 0 to 1). On this 24-CPU host the default is 18.
- Rule: a backlog tier or baseline takes a permit only while the host's busy CPUs, as the pool already reads them (row 011-182), are below the ceiling. The ceiling alone is the bar: `capacity.hostSlots` does not lower it (amended 2026-11-19, the human, row 011-404, gh-225: on a 24-CPU host, `hostSlots` 6 made the bar 6 busy CPUs, `research/cpu-ceiling-measured.md`). Where the host's busy cores cannot be read, the fresh marks' cores count against the ceiling. The slots still count test runs: the permit files and each daemon's fair share are sized by `hostSlots`. The `grants < hostSlots / 2` term in `src/core/capacity/cores.ts` goes. Edit tiers, named waits, checkpoints and agents' own runs stay outside it.
- Floor: when no background tier of the user's daemons runs, the oldest waiting one takes one permit, so background work never stops.
- Scope: one ceiling per user and machine, as the pool already is. A remote runner host (Part 3) counts against its own machine. **Amended 2026-12-07 (the human, row 021-46, task `d3f0cb7a`, reversing 0.1.448 Decision A):** A background tier whose files will execute on a remote runner host skips local `PermitPool` admission and does not wait on the local host's slots or D18 background ceiling (starting with an already-away permit handle and sizing its backlog pick budget from the remote's last grant rather than the local offer). If execution falls back locally (`whenLost: "local"` or direct local run), it acquires local permits (`permits.back()`) before running locally under the local pool and D18 ceiling. Amended 2026-12-12 (011-499, #375): a promoted batch uses edit routing, not background routing. When all its files go remote it also skips local admission. Local fallback first obtains checkpoint permits, outside the background ceiling. See 011 C4 step 5 for sizing.
- The daemon log records one line per refusal episode by the ceiling, with the busy CPUs read and the ceiling (`the background ceiling refused a backlog tier: 19.4 busy CPUs, ceiling 18 (0.75 of 24 CPUs)`), not one per look (amended 2026-11-19, row 011-404, `research/cpu-ceiling-measured.md` recommendation 4: 490,833 lines in 4.5 days on this host). An episode starts at a refused look and ends at the pool's next backlog grant, with one line of its length (`the background ceiling let a backlog tier start after 30 s and 5 refused looks`), or after 30 s without a refused look, with none. `squeal ps` shows the ceiling.
- On this week's replay a ceiling of 18 gave Squeal CPU −9.4%, edit-tier wall −7.2%, agents' test runs −9.3%, background tier p50 17 s and backlog p90 40 min (`cpu-budget.md` Q1). The adaptive slowdown controller of `background-backoff.md` is not built; it stays the next step if containers or unusual CPUs show the share is wrong.
- Row 021-19 measures it after a week on this host and on one other machine.

The budget is sold as protection for foreground work and less CPU, not as faster background results.

### D19. What tests need: commands, and the repository

Two settings in `squeal.config.json`, kept apart on purpose (the human, 2026-11-12: "It's one thing to require git or python3 as a command. \".git\" being present on the other host is a special case. So make sure not to mix the two under one setting"; boat trial D2):

1. **`requires.commands`**: the commands the project's tests need on `PATH`, such as `["git", "python3"]`. Squeal checks each one when the daemon starts here and when a remote lane connects. A command missing here is named in status ("tests need python3; not found on PATH here"); the tests still run. A command missing on a remote refuses that remote with the same named text, and its lanes run here (D13 `local`) or stay not run (`not-run`).
2. **`remote.needsRepository`**: test-file patterns whose tests read the repository itself (`.git`: commits, tags, tracked files). The remote tree has no `.git` (D10), so these files always run here when a remote lane is on; every other file may go remote. Default `[]`.

A guard backs the second setting: a remote run whose failure says the directory is not a Git repository (Git's own "not a git repository" text) stores no result for that file, reruns it here, and status names it with the hint to add it to `remote.needsRepository`. A false failure is never stored as current.

3. **`remote.alwaysLocal`** (row 021-40, [#294](https://github.com/hearsay-tools/squeal/issues/294)): test-file patterns whose tests read this machine itself (its kernel, processes or tools). They always run here while a remote lane is on, also when the remote tree is a Git repository (026 D8.4) and under remote planning; no condition sends them remote. A remote result for such a file would be a result about the remote machine stored under a key every worktree shares. Default `[]`.

### D20. Idle local runner hosts close

The human, 2026-11-12, after the host ran out of memory: "speed is still important but high parallelism is even more important. Many devs don't have 48g of ram just for their agents and test runners." And on the limit: "just a setting. Keep it simple. No need to tweak it on the fly based on the host total memory etc. The default could be based on that, but that's it."

1. **Started on first need.** A local runner host (the fast Vitest instance, each node:test and pytest runner) starts on the first call that needs it, not at daemon start. The synchronous members answer from the values the host last reported, or from the runner's options before any host has reported.
2. **Closed when idle.** A host with no call in flight closes after `runner.hostIdleMinutes` with no call started. Closing the process returns all of its memory; closing an instance inside a process that stays up does not (`../011-core/research/daemon-memory.md` 3).
3. **A planned close is not a crash (D7).** No check becomes `unknown`, no note is shown, and the next call starts a new host. Projects whose config inputs did not change while the host was closed are not reported recreated, so unchanged keys stay current and nothing reruns. A config change while closed still recreates its project, as it does today.
4. **The setting.** `runner.hostIdleMinutes` in `squeal.config.json` and the user config, a whole number of minutes; `0` keeps hosts up for the daemon's life. The user config wins over `squeal.config.json`, which wins over the default: memory belongs to the machine, and the project file is shared by machines of different sizes (the coordinator, 2026-11-12, on worker 6abbd574's question). Its default comes once, at daemon start, from the machine's total memory: one minute per 8 GiB, rounded, at least 2 and at most 10 (16 GiB gives 2, 48 GiB gives 6, 80 GiB or more gives 10; a 48 GB machine that reports 47.04 GiB still gives 6). Squeal does not change it while it runs.
5. **Scope.** Lane instances keep their 60 s close (`SlowRelease`). A remote runner host (Part 3) is not closed by this rule: its memory is on another machine.
6. **Cost.** The first call after a close pays a cold start: about 0.4 to 0.7 s for the process and instance, then the related-file walk compiles every test file's imports again. In this repository (771 test files) an edit took 12.6 to 15.6 s cold against 1.8 to 2.1 s warm (`daemon-memory.md` 3); a small project pays about 1 s. Amended 2026-11-12 from row 021-27 (`research/daemon-heap.md` Q3, load 15 to 20): a cold start adds 23 to 25 s on cezar (1,765 Vitest files; 30.4 to 31.5 s against 6.0 to 8.0 s warm) and 8 to 13 s on this repository; the earlier figures were too low.

### D21. A daemon's own memory

From row 021-27 (`research/daemon-heap.md`). The human, 2026-11-12, approved all four fixes and kept D20's default ("Keep it").

1. **Closures without imports.** `WorktreeKeys.#runnerClosures` keeps a `RunnerClosure` per test file with its `imports` list, 150 MiB of an idle cezar daemon's 281 MiB live heap; nothing reads that copy after `recordImportGraph` has stored the edges (read in source). The daemon keeps closures without `imports`. Saving: about 150 MiB per daemon, idle or busy.
2. **A last-resort GC when busy.** The idle GC (011-69) needs 60 s with no tier, which a daemon with a long queue never has. A busy daemon also runs it after a tier ends when its heap in use is above twice the live size after its last GC, at most once a minute. One such GC took a busy daemon from 1,181 to 722 MiB in 186 ms.
3. **The first `affected` after a reopen from the stored import graph.** A cold host's first `affected` walks every test file's imports: 23 to 25 s on cezar. The daemon already stores the import edges (`import-edges.ts`). Answering that call from them, and keeping the walk for what they cannot answer, would remove most of D20's cold start; it may also cut cezar's 5.5 to 7.4 s warm `affected`. Untested: the row starts with a measured experiment, and keeps results correct (an edit whose affected tests the graph cannot vouch for still goes to the host).
4. **An incremental code-quality pass.** The CRAP loaders rebuild a map over every test file's closure paths on each pass (`src/core/code/crap/loaders.ts`), 41% of a busy daemon's allocation. They update only what a stored record changed.

### D22. A store process per clone, `code.sqlite` first

From row 021-17 (`research/one-daemon-gate.md`: D16's gate met) and row 021-34 (`tasks/021-34/design.md`). The human, 2026-11-19, proposed a dedicated process in place of a writer role inside one daemon: "maybe instead of one daemon taking the role of the writer - we introduce one process (daemon) dedicated to handle the store? But I guess something needs to start it". This is the design's option (2) and step 1 of its migration; the project daemon (its option (4)) waits for step 2's measurement and profile.

1. **One store process per clone and store file.** It holds the only regular write connection of the file. The first slice serves `code.sqlite` alone; `store.sqlite` and `lint.sqlite` follow only after the measurement of 6.
2. **Start and end.** A daemon that needs to write and finds no store process starts one, under a lock file in `<commonDir>/squeal/locks/`, the way hooks start daemons; two daemons that try at once start one. It exits a few minutes after its last client, and at once when the file's schema is newer than its own. It runs the daemon's bundle and version, and `squeal ps` lists it.
3. **Writes.** Daemons send each code-store transaction as one batch (D15's `SendingConnection` and batch format) with its worktree, the store's schema and its kind. The process writes off the thread that serves its socket, so a long write never delays an answer. One queue: batches of one worktree keep their order; edit-tier results first, then other records, the prune last and only when nothing else waits. A batch marked splittable runs in slices of at most 250 ms (D3). The daemon's main thread hands each batch to its relay thread and never blocks on a write (amended 2026-11-19); a caller that reads what it wrote before awaits only its own earlier batches.
4. **Fallback.** Amended 2026-11-19 after two failing reviews of `cand/0.1.571` (`reviews/0.1.571.md`; the human chose "rebuild on one rule"). One owner per batch: the daemon's relay thread owns each batch from send until it is written exactly once, in the worktree's order. It writes a batch directly, with D1's bound and D2's retried path, only when the store process's lock file is free, which proves that process is gone: none started, it exited, or it refused the schema. It never writes directly because a batch is slow. A store process that holds its lock but does not answer a ping from its socket thread within a bound is hung or stopped: the relay ends it (`SIGKILL`; SQLite rolls back its open transaction), and once its lock is free writes the unsettled batches directly, in order. No batch is given up on while a store process may still write it, so a caller never retries a write that may still land. The SQLite lock stays as the safety net (`design.md` section 6); a second writer waits or gets BUSY and never corrupts the file. An older-version daemon during an upgrade writes directly and may wait longer.
5. **Reads stay local.** Hooks, `squeal status`, `squeal code` and the daemons read the file through their own connections, as today. A transaction that reads inside itself before it writes keeps its decision valid by a condition in its own statements, or by the worktree's lease when the rows are the worktree's own.
6. **Measure.** After it has run a week: the daemons' busy wait on `code.sqlite` (target 0), the queue's wait and busy time, and the store process's exits; then decide on `store.sqlite` and on the project daemon.

## Slices

Each row ships and works alone.

| Row | Part | What |
|---|---|---|
| 021-07 | 1 | D1, the one-shot writers |
| 021-08 | 1 | D2, daemon writes in the retried path |
| 021-09 | 1 | D3 and D4, shorter holds, the 250 ms log line, WAL size |
| 021-10 | 1 | D5, `squeal ps --locks` and named holders |
| 021-11 | 2 | D6 to D8, the runner host and the local Vitest host |
| 021-12 | 2 | node:test and pytest as local runner hosts |
| 021-13 | 3 | D9, D10, D14, the SSH connection, the tree and the bundle |
| 021-14 | 3 | D11 to D13 and D17, proof, environment, lanes, failure policy and status |
| 021-15 | 3 | proof on a real second machine: this repository over a real network (cost: a machine the team has, or a boat.dev sandbox; the human's choice) |
| 021-16 | 4 | D15, writes through the daemon |
| 021-17 | 5 | D16, the measurement |
| 021-18 | budget | D18, the background ceiling (75% of CPUs by default, `capacity.backgroundShare`), floor and log line |
| 021-19 | budget | D18's measurement on this host and one other machine, after a week |
| 021-26 | 2 | D20, runner hosts start on first need and close when idle, with `runner.hostIdleMinutes` |
| 021-27 | research | what fills an idle daemon's 0.3 to 1.2 GB, and whether a runner host grows with each run |
| 021-28 | memory | D21.1, closures kept without `imports` |
| 021-29 | memory | D21.2, a last-resort GC when busy |
| 021-30 | memory | D21.3, the first `affected` after a reopen from the stored import graph (experiment, then build) |
| 021-31 | memory | D21.4, an incremental code-quality pass |
| 021-36 | store process | D22.1 to D22.5 for `code.sqlite` |

021-07 to 021-10 touch disjoint files and can run in parallel. 021-11 can run beside them. The holder lookup of D5 has a contract file, `src/core/store/lock-holders.ts`, committed before wave 1 so 021-07 and 021-10 can build against it. 021-13 and 021-14 follow 021-11. 021-18 can run beside Part 1.

## Testing

- Part 1: a second process that holds `BEGIN IMMEDIATE` for chosen times, against each one-shot command and each daemon write path (D1, D2). The six-worktree fixture of `store-contention.md` Q3 as an end-to-end test of D1. D5 on Linux against a known holder.
- Part 2: the protocol against a fake adapter (framing, marker, deadline, cancel answered once, input end stops the run). The proxy against the real Vitest adapter over a pipe, with the existing runner tests, so the local host gives the same results as today's in-process adapter.
- Part 3: an end-to-end test against a container with `sshd`, `HOME` under a temporary directory: first connect copies the bundle; an edit runs remotely; a tree difference is refused and retried; a different Node is refused; a paused container ends the run `unknown` within the deadline; `not-run` and `local` policies.
- No test reaches the real `HOME` or `~/.ssh`.

## Open questions

1. **Where the SSH target lives (D9).** A user-level file per repository is proposed; the name and format are the first row's choice, reviewed in its candidate.
2. **D18**: settled 2026-11-11 (a configurable share, default 75%, one-permit floor).
3. **The real-network proof (021-15):** a team machine or a boat.dev sandbox ($20 minimum a month by its docs). The human chooses when the row starts.
4. **Coverage on a remote lane**: a later row, after 021-14.

## References

- Research: `research/store-contention.md` (021-03), `research/runner-split.md` (021-04), `research/daemon-model.md` (021-05), `research/remote-execution.md` (021-02), `research/store-service.md` (021-01).
- `research/cpu-budget.md` (021-06).
- Earlier: `../019-run-triggers/research/remote-runner.md` (019-04), `../011-core/research/daemon-scope.md` (011-52), `../011-core/research/load-slowdown.md`, `../011-core/research/background-backoff.md`.
- Decisions: `docs/decisions/0002-content-keyed-shared-store.md`; spec 018 D1 (environment descriptor), D14 (the git-ref reader).
- Issues: #1, #8, #86, #108, #138, #158, #162, #176, #186; rows 001-422, 011-104, 011-212, 011-288.
