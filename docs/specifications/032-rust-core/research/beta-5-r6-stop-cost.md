# R6 stopped process cost (032-374)

Researcher, 2026-12-21. The human asked how much "no extra process" matters
when the extra process is optimized Rust. Compared: a release build of R6 at
`e35858de1b` (`cargo build --release --locked -p squeal-cli`, Rust 1.100.1,
1 min 36 s) and the committed `squeal--v0.1.812` `plugins/claude-code` bundle,
on the same machine in one session. One disposable Boat `large` sandbox
(8 vCPU, BogoMIPS 8583.85, Node 26.13.0), deleted afterwards. Every case used a
fresh `/tmp` directory with `HOME`, `TMPDIR` and `XDG_RUNTIME_DIR` pointing to
it. No live state, product, test or CI file was touched. The driver
(throwaway, not committed) read only `/proc` during the measured phases. It
never pinged a socket and never ran `squeal status`. It read the stores with
`immutable=1` only after every case process had exited.

## Answer

The extra process is cheap. Over the same 22 stopped hooks, R6 with its clone
used about half the CPU of 0.1.812 with no process. Its hooks were about 3
times faster. The clone holds 6 to 8 MB PSS for 120 s after the last hook,
then exits on its own. So resource cost does not justify the 011 C9 rule "the
stopped mark blocks every spawn". The reasons to keep that rule are the
contract, visibility, the held lock, and delivery. One delivery difference
was observed (Q6).

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | Hook time and CPU, stopped | R: 22 to 26 ms wall and 5.4 to 6.3 ms CPU per hook (medians). S: 54 to 78 ms and 55 to 73 ms | experiment |
| 2 | Startup vs steady vs idle | Startup: the cold prompt took 35 to 44 ms wall, 10 to 14 ms hook CPU, and 10 to 20 ms daemon CPU. Steady: 15 to 20 ms daemon CPU per hook. Idle: 170 to 200 ms in 120 s | experiment |
| 3 | Processes, RSS and PSS | R: 1 process, 9 threads, about 20 MB RSS and 6 to 8 MB PSS, no Node child. S: 0 processes between hooks; each hook peaks at about 60 MB RSS | experiment |
| 4 | Time from last hook to exit | 120.03 to 120.21 s in 4 of 4 rootless cases (main, linked, second main, ordinary stop) | experiment; mechanism in source |
| 5 | No roots or tests | No Node child appeared. Root registration was not queried in this run. `runs` and `revisions` were 0 at the stop and after exit, in both versions | experiment |
| 6 | Delivery | Same session lifecycle on both sides. S's first prompt printed the stopped header. R printed 0 bytes on all 22 hooks | experiment |
| 7 | Open files, main vs linked | Only `<common>/squeal/` stores, `-wal`/`-shm` files and `daemon-lifetime.lock`, plus one runtime socket. cwd is `/`. No files open in the stopped linked checkout. The main checkout contains the shared directory | experiment |
| 8 | Sibling use | A main-checkout session joined the same clone (same pid). It registered, ran the edit and reported the failure 0.29 s after the write | experiment |
| 9 | A short idle bound | Defensible on cost; correctness of a respawn not measured. See the recommendation | inferred |

## Session lifecycle (identical for R and S)

There was one session id per case, used before and after the stop.

1. Warm, daemon live: SessionStart (`startup`), UserPromptSubmit, PreToolUse
   (Edit), PostToolBatch, Stop. Then 6 s of sleep, then PostToolBatch and
   Stop again.
2. `squeal stop --until-start <root>` (held stop). Ordinary `squeal stop` in
   one extra R case.
3. Cold, after the stop, with no SessionStart: UserPromptSubmit, then 10 times
   PreToolUse and PostToolBatch with no file change, then Stop.

Each hook was called directly with Claude Code's JSON on stdin and
`CLAUDE_CODE_SESSION_ATTENDED=1`, with `CLAUDE_PROJECT_DIR` set to the root.
R ran `squeal hook claude-code <event>`. S ran `node dist/<event>.mjs` with
`CLAUDE_PLUGIN_ROOT`. Neither went through a `hooks/run` shell wrapper, and
the SessionStart waiter did not run. Hook CPU is the hook plus its waited
children (`wait4`). A zombie read before reaping split self from children.
The split showed 0 child ticks on both sides. It has 10 ms resolution, so R's
split is below it.

## Findings

**Q1 to Q3, cost per case** (verified by experiment). Rows are the stopped
cold sequence of 22 hooks. Daemon CPU is read from `/proc/<pid>/stat`.

| Case | Prompt (spawn) wall / CPU | Other hooks, median wall / CPU | Hook CPU, 22 hooks | Daemon CPU, 22 hooks | Idle CPU to exit |
|---|---|---|---|---|---|
| R held, main, run 1 | 35 / 10 ms | 23 / 6.3 ms | 147 ms | 360 ms | 200 ms |
| R held, main, run 2 | 38 / 14 ms | 22 / 5.8 ms | 139 ms | 360 ms | 170 ms |
| R held, linked | 44 / 14 ms | 26 / 6.2 ms | 143 ms | 460 ms | 190 ms |
| R ordinary stop | 35 / 11 ms | 26 / 5.6 ms | 128 ms | 360 ms | 190 ms (Git child 20 ms) |
| S held, main | 81 / 83 ms | 78 / 72.5 ms | 1591 ms | none | none |
| S held, linked | 201 / 83 ms | 54 / 54.8 ms | 1236 ms | none | none |
| S held, sibling case | 67 / 63 ms | 56 / 55.6 ms | 1281 ms | none | none |

R totals about 0.65 to 0.8 s of CPU per stopped sequence, including the idle.
S totals 1.24 to 1.59 s. Floors on this machine, median of 10:
`squeal --version` 1.3 ms; an R hook outside a Squeal repository 1.9 ms;
`node -e 0` 16.3 ms; an S hook outside a Squeal repository 44.3 ms. Each S
hook pays a Node start (about 57 to 60 MB peak RSS). The clone's steady CPU
per hook (15 to 20 ms) is larger than the R hook's own CPU. That is the
history-book work done in the daemon. Clone memory: 19.6 to 21.5 MB RSS. PSS
was 6.0 to 7.3 MB after the prompt and 7.2 to 8.3 MB after 22 hooks. The
ordinary-stop clone grew to 25.4 MB RSS and 11.6 MB PSS at Stop, after its Git
print. For reference, the live warm phase: R had the daemon (28 MB RSS, 11 to
12 MB PSS) plus a Node runner host (90 MB, 52 to 54 MB PSS). S had three Node
processes, about 200 MB PSS in total. `squeal stop --until-start`: R 82 to
117 ms wall and 8 to 13 ms CPU; S 268 to 333 ms and 262 to 349 ms. Both left
no process when the command returned.

**Q4, lifetime** (exit verified by experiment; mechanism read in source
code). Every hook refreshes the stopped root's history slot. The slot closes
60 s after its last use (`squeal-daemon/src/service/registry/history.rs:144`,
`EMPTY`). A rootless registry then stops after a further 60 s
(`service/supervise.rs:47-50`). The measured 120.0 to 120.2 s matches
60 + 60. The polling interval was 0.25 s. Repeated hooks therefore keep one
clone alive for as long as hooks keep arriving, plus 120 s. With a live
sibling root, the clone stays under the sibling's rules (`UNUSED` 600 s,
`registry.rs:25`). It was still alive at the 150 s probe limit.

**Q5, no validation** (verified by experiment). After every cold hook there
was exactly one process: `squeal --serve-live-inherited <repo>/.git`. It had
no child, except the ordinary-stop Git print. The stores read after exit had
`runs = 0` and `revisions = 0`, the same as at the stop. The same was true
for S. Whether the clone has a registered root was not read, to avoid socket
calls. 366 read `Some([])` with Stats.

**Q6, delivery** (verified by experiment). The lifecycle is the same on both
sides, and both had answered a SessionStart before the stop. So the
difference is directly comparable within this sequence. S's first prompt
after the held stop printed 301 bytes: "SQUEAL · the daemon is stopped until
`squeal start` at revision 0 ... no edit or Git operation starts one". Its
other 21 hooks printed nothing. R printed 0 bytes on all 22 cold hooks, in
held and ordinary stops alike. That contradicts the `beta-5-r6-stop-authority.md`
D2 expectation that the clone "delivers the stopped header". The cause was
not traced (no repair, per brief). R's warm-phase output was not recorded in
the measured runs. A manual smoke check on the same build printed
"registered at revision 0" at SessionStart.

**Q7, files** (verified by experiment). These were taken 0.5 s after the last
hook. The clone's cwd is `/`, which differs from 011 C9's `<common-dir>/squeal/`
for the TS daemon. Its fds are `code`, `lint` and `store.sqlite` with `-wal`
and `-shm` (the `-shm` files are mapped), `daemon-lifetime.lock`, one
listening socket under `$XDG_RUNTIME_DIR/squeal/`, and two unnamed sockets.
These were identical for main and linked. In the linked case nothing was
open in the stopped worktree or in `.git/worktrees/<name>`. In the main case
the shared directory is inside the main checkout (`repo/.git/squeal`), so the
clone pins files under that checkout. That is a property of the shared
directory, not of the stopped worktree. Removing either checkout while the
clone runs was not tested.

**Q8, sibling** (verified by experiment). In the linked case with the clone
alive, a main-checkout SessionStart answered "registered" in 37 ms. It used
the same pid, and no second daemon appeared. A Node runner host started. A
failing edit was told at PostToolBatch 0.29 s after the write. The first
prompt took 281 ms. The held worktree was not re-read afterwards.

## Recommendation

- **Resource cost is not the reason to remove the spawn.** On these numbers,
  "no extra process" costs more CPU and hook latency than the Rust clone,
  because 0.1.812 starts Node for every hook. The clone's footprint while
  stopped is about 7 MB PSS and about 1.6 ms of CPU per second for 120 s
  after the last hook.
- **Keep the decision on contract grounds.** 011 C9 says the mark blocks
  every spawn. The process is visible to the OS, and
  `daemon-lifetime.lock` is held. Option B in `beta-5-r6-stop-authority.md`
  (a documented history-only exception) is cheap by these numbers. The cost of option A in Rust was not measured.
- **A short idle bound is defensible on cost only.** A respawn added 13 to
  21 ms of wall time to one hook (prompt 35 to 44 ms vs steady 22 to 26 ms)
  and 10 to 20 ms of daemon CPU. A rootless, stopped clone exiting 10 to 15 s
  after its last history use would therefore cost at most that much per turn
  gap. It would cut the 120 s tail. Whether owed news survives a respawn of
  the history book was not measured. Measure that before adopting any bound.
- **Treat Q6 separately.** It is a candidate D15 delivery difference (a lost
  stop warning is not wording), whatever is decided about the process.

## Limits and open questions

- One machine class, one run of most cases (held main twice), Linux, Claude
  Code hooks only. No waiter, no `hooks/run` wrapper, no Codex, Pi or
  OpenCode. Exit times have 0.25 s resolution. Hook CPU splits have 10 ms
  resolution.
- S ran in an earlier pass on the same machine. The R rows of that pass were
  discarded: the R daemon starts with a cleared environment, so a census by
  `HOME` missed it. The rerun also matched the case path in the command line.
  Leftover clones of the first pass were idle in the background during the
  rerun.
- Setup trap: a release binary in `rust/target/release` resolves the runner
  host from `plugins/claude-code/dist` above the checkout
  (`squeal-cli/src/daemon/settings.rs:21-48`). Without it, Node resolves
  empty, and `squeal start` timed out with the daemon up. This is a probe
  setup fact, not a product finding about installs.
- Open: the cause of Q6; respawn correctness of history under a short bound;
  checkout removal while a clone runs; status and `squeal ps` presentation of
  the clone.

## Sources

- R6 `e35858de1b`: `rust/crates/squeal-daemon/src/service/{registry.rs:25-26,
  registry/history.rs:137-152, supervise.rs:43-62}`,
  `squeal-daemon/src/launch/spawn.rs`, `squeal-cli/src/daemon/settings.rs`,
  `squeal-cli/src/hook/mod.rs:73-84`.
- `squeal--v0.1.812`: `plugins/claude-code/{hooks/hooks.json, dist/}`.
- 011 C9 (2026-10-26 amendments), 032 D15 (decision 18549), D16;
  `research/beta-5-r6-stop-launch.md` (366),
  `research/beta-5-r6-stop-authority.md` (368).
