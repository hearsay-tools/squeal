# Research brief: an idle daemon's settled memory, measured the same way before and after Wave 16

Use /researcher. Shape: research (probe plus measurement). Model: claude opus high.

**Question.** How much memory does a Squeal daemon hold once it is idle and settled, on release `0.1.785` (the Wave 16 base), measured so that the same probe later measures the Wave 16 candidate in the same sandbox? This is the tuned TypeScript baseline the human compares against a Rust rewrite (spec 025 D17 to D20, `research/idle-daemon-ram.md`).

**Why a probe.** `bench/` records peak daemon RSS (`res.daemonRss.max`) and tree RSS during sessions, not settled idle memory, and its idle minute ends about when the 60 s idle GC (`src/core/daemon/idle-gc.ts`) fires.

**Build** `research/probes/idle-daemon-ram/` (a script plus a README), reusing `bench/gen-project.mjs` and `bench/lib.mjs` helpers rather than copying them:
- Installs a given ref (`--ref <tag-or-sha>`, as `bench/boat-run.sh` does) and runs its daemon on: (a) `bench/gen-project.mjs` `size-l`, warmed by the cell's edit session or an equivalent burst of edits; (b) `wt-3` (three worktrees of one repository); (c) a clone of Squeal's own repository at that ref, dormant (started, listed, no edits).
- After the work: waits for the idle GC plus 120 s, then reads per daemon process: PSS, RSS, `RssAnon` from `/proc/<pid>/smaps_rollup` and `status`; the anonymous mappings over 1 MiB by size; and, through the daemon log, the idle GC line. Reads again at +5 min to show what V8's own reducer later frees. Also the code store process (`store-process`) and per-worktree sum.
- Writes one JSON and one Markdown table per ref. Runs two refs in one sandbox, like `bench/boat-run.sh --ref A --ref B`, so a later run compares base and candidate on one machine.

**Run** on boat.dev only (read `~/projects/notes/topics/boat-dev.md` first; never on this host or the lab VM). Now: `--ref squeal--v0.1.785` twice in one sandbox, to show the probe's run-to-run spread. Note the sandbox's CPU class (BogoMIPS) and Node version.

**Deliver** `research/idle-ram-baseline.md`: method, the table per scenario (median and spread), what is native versus V8 heap where `smaps` tells them apart, and how to run the probe against a candidate (`--ref <base> --ref <cand-sha>`). Tag findings as `docs/process.md` asks. Commit the probe and the findings on your branch; do not edit `docs/board`. Do not change `src/` or `bench/`.
