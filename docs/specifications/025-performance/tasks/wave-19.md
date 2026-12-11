# Wave 19: Squeal's own processes share two malloc pools; the session-start hook cost found (rows 025-63, 025-64)

Started by the human 2026-12-11 (task acd4db1a), on the Wave 16 measurement (`research/idle-ram-baseline.md`): "Pool cap: Measure first", "Start hook: Trace it". Spec 025 D26. Coordinator `acd4db1a`. The two rows run in parallel on disjoint files.

## 025-63: the daemon and its store process cap glibc's malloc pools; nothing they start inherits the cap (build, then measure; the human decides from the numbers)

Why: a settled daemon holds 43 to 73 MiB in glibc thread arenas, one set per worker thread and libuv pool thread (`research/idle-ram-baseline.md`, findings 1 and 4). `MALLOC_ARENA_MAX=2` makes threads share two arenas. glibc reads it once, when the process's allocator starts, so it must be in the environment the process is spawned with. Row 025-57 left it out because the daemon's environment flows to everything it starts: Vitest, Jest and node-test runners, the ESLint worker, oxlint, the code gate, remote setup, installs (`tasks/025-57-notes.md`). The user's own test processes must never run with it.

Shape (change it only with a reason in your notes):

- Linux only (glibc); elsewhere nothing changes.
- The daemon spawn (`src/core/daemon/ensure.ts`, `spawn(... "daemon" ...)`) adds `MALLOC_ARENA_MAX=2` and a marker `SQUEAL_ARENA_CAP=1` to the daemon's spawn environment, only when the caller's environment has no `MALLOC_ARENA_MAX` of its own. A user's own value is left as it is, everywhere.
- The daemon command (`src/cli/daemon.ts`, `daemonCommand`), first thing: when the marker is present, delete `MALLOC_ARENA_MAX` and the marker from `process.env`. Every process the daemon starts from then on inherits an environment without them. Do the same in the store process command (`src/cli/store-process.ts`), and give the store process spawn (`src/core/store-process/spawn.ts`) the same pair, under the same "no user value" rule, so the code store process is capped too.
- Find every other place that builds a child environment from a saved copy of the daemon's starting environment (grep `process.env` captures made before `daemonCommand` runs, `env:` in spawns under `src/core/`); none may carry the pair.
- Keys: if the environment hash or any key input reads `process.env`, show with `test/keys/key-format.test.ts` and the validity cases that results stay valid across the change; no `KEY_FORMAT_VERSION` raise.

Tests: a daemon spawned without a user value gets the pair; with a user value (`MALLOC_ARENA_MAX=8`) it gets neither, and its children keep `8`; after `daemonCommand` starts, `process.env` has neither; a runner, lint and code-gate child environment built by the daemon has neither (use the existing spawn seams; name each); not Linux: nothing added.

Do not edit Wave 18's files (coordinator `8cbd81f3`): `src/core/daemon/daemon.ts`, `src/core/daemon/running.ts`, `src/core/daemon-loop/index.ts`, `src/core/watcher/change-feed.ts`, `src/core/delivery/registered.ts`, `src/core/store/repos/states.ts`, `src/core/scheduler/walk-view.ts`. If the strip must happen inside one of them, stop and ask.

Measurement is the coordinator's: after your commit the coordinator builds a candidate and runs `research/probes/idle-daemon-ram/boat-probe.sh --ref squeal--v0.1.789 --ref <candidate>` on boat.dev. Do not use boat.dev yourself. Your notes (`tasks/025-63-notes.md`) list every spawn site you checked and what each child's environment holds.

## 025-64 (research): what makes the slowest session-start hook 9 to 22 ms slower after Wave 16

Why: the paired `@quick` benchmark of the first Wave 16 candidate (`bench/results/2026-12-11-0.1.786-vs-0.1.788-default-AMD-EPYC/scorecard.md`) showed `hook.sessionStart.max` 168 to 190 ms in `size-l` (+14%) and 89 to 98 ms in `wt-3` (+10%), ranges not overlapping; `ref` 94 to 94. Every source commit between 0.1.786 and that candidate is Wave 16. The hook bundles grew by about 156 bytes. That candidate still had the relay-thread GC (a `gc` lent for a 200 ms window) that 0.1.789 dropped, so the rise may already be gone.

Questions, in order; stop at the first that answers:

1. Does released 0.1.789 still show it against 0.1.786? Measure `hook.sessionStart.max` and the hook's own timeline on boat.dev, paired in one sandbox (`bench/boat-run.sh` with `--cells size-l,wt-3`, or a narrower probe that repeats session starts). Name the spread you need to call a difference real.
2. If yes: which Wave 16 change costs it? Bisect over the four rows (`git log squeal--v0.1.786..squeal--v0.1.789 -- src`): ASCII bundles (`src/harness/ascii.ts`; `cli/squeal.mjs` grew 6.30 to 6.38 MB, which the hook may start or read), `SharedPaths` digests at start, the shared lint connection, the idle release. Read what the session-start hook waits on (its call into the daemon, a daemon start, the store).
3. What a fix would be, with its expected effect. Do not build it.

Findings in `research/session-start-hook.md`; probes under `research/probes/session-start-hook/`. boat.dev only (`~/projects/notes/topics/boat-dev.md`, `bench/README.md`); never on this host. Delete every sandbox you start.
