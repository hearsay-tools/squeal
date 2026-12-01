# Probes for `../../watcher-cpu.md` (throwaway)

Throwaway scripts, kept as the record of how the numbers in `../../watcher-cpu.md` were made. They ran only on boat.dev sandboxes (`/home/user` is the sandbox's home), never on a development host. Do not run them anywhere else: they start and stop daemons, rewrite files in the probe's repository copy, and commit there.

Sandbox A (`bx_5ft7ummc`) ran question 1, the three worktrees and option E; sandbox B (`bx_m8zdxph3`) ran question 3's options and the profiles. The repository is `git archive` of main at `1054dd2ad4` as one commit, with the committed `plugins/claude-code` bundle (0.1.732).

- `setup.sh`: Node 26.13.0 through nvm, the repository as one commit on `main`, `pnpm install --frozen-lockfile`, a copy of `plugins/claude-code`.
- `prep.sh`: branch `b100` (85 Markdown files under `docs/specifications/` and 15 test files under `test/scheduler/` changed from `main`), a bare `origin` and a second clone whose pushes a fetch brings in.
- `env.sh`: the probe's XDG dirs; `start_daemon <root> <variant>` starts `squeal-<variant>.mjs daemon <root>` as `ensure` would, with `count.mjs` preloaded; `mticks`/`pticks` read the main thread's and the process's CPU ticks from `/proc`.
- `count.mjs`: loaded with `node --import` into the daemon only. Wraps the `node:fs`, `node:fs/promises` and `child_process.spawn` functions the watcher uses (`syncBuiltinESMExports`), counts the main thread's calls, the git subcommands spawned, and the calling bundle line of every 25th call; writes the totals every second.
- `patch.mjs <bundle> <variant>...`: writes `squeal-<variant>.mjs` beside the bundle. `instr` adds one `WCPU` line per reconciliation pass and per watch batch (trigger, candidate count, wall time of the git, re-stat and delivery phases). The options, each on top of `instr`: `sync` (A), `worker` (C), `index` (B), `indexsync` (B and A), `trust` (D), `nestcache` (E).
- `lib.sh`: `window <tag> <action>`: snapshot each daemon's CPU ticks and counts, run the action, wait until the changed daemon's main thread is quiet and no test run is in flight (with `WAITRUN`, first until a test run started, at most 200 s), snapshot again. `settle` waits past the next idle pass.
- `running.mjs`: read-only count of in-flight or started runs in the probe's store.
- `q1.sh`: question 1, one daemon, nine kinds three times. `q1b.sh`: three worktrees, only `$R` changes, then five idle windows of 300 s. `q3.sh`: question 3, each variant: ten asked passes (`squeal status --wait`) three times, three checkouts of `b100` and back, and the lost-event case (`mmap-write.py`: a byte rewritten through a shared mmap, which inotify does not report). `qprof.sh`: one main-thread CPU profile per kind (`prof.mjs`, `analyze-prof.mjs`, both from 020's `coverage-remote-cost` probes; the analyzer splits the watcher from hashing). `qnest.sh`: option E against the released predicate. `q3all.sh`, `q3rest.sh`, `q3fix.sh`, `qa2.sh`, `chain.sh`, `run.sh`: the sequences and the detached runner.
- `analyze.mjs <out dir> <daemon log> <bundle> <store>`: one line per window and per daemon, then medians and ranges per kind.
- `out/`: the analyzer's per-window lines (`*.jsonl`) and summaries, the profiles' step splits (`qprof/*.json`), the lost-event lines. Raw snapshots, logs and `.cpuprofile` files are not kept.

The `q3` checkout-back windows of the first attempt never ran (a shell variable of `lib.sh` clashed with the loop's, so the tag held a `/` and bash refused the redirect); `q3` was run again from the start, and its windows are the ones reported.
