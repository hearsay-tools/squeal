# Probes for `../../watch-count-after.md` (throwaway)

Throwaway scripts, kept as the record of how the numbers in `../../watch-count-after.md` were made. They ran only on one boat.dev sandbox (`bx_b964udpu`; `/home/user` is the sandbox's home), never on a development host. Do not run them anywhere else: they start and stop daemons, rewrite files in the probe's repository copy, add git worktrees and fill the user's inotify watches up to the limit.

They build on `../watch-count/` (pushed to the sandbox as `/home/user/wc`: `lib-wc.sh`, `waitrev.mjs`, `watches.mjs`) and `../watcher-cpu/` (as `/home/user/probe`: `env.sh`, `lib.sh`, `count.mjs`, `running.mjs`, `mmap-write.py`). The repository is `git archive` of the candidate `abe5eb0d53` as one commit. Tags: `bef` = the committed `plugins/claude-code` of `squeal--v0.1.735`; `aft` = the candidate's committed bundle at `abe5eb0d53` (0.1.736); `rep` = the repaired candidate's bundle at `1f190cc1d6` (0.1.736, review B1 to B3 repaired). A tag ending in `22` runs on Node 22.19.0, the others on 26.13.0.

- `setup.sh`: Node 22.19.0 and 26.13.0, the repository with `pnpm install`, `patch.mjs` on each plugin copy (`/home/user/plugin-<tag>`).
- `patch.mjs <dist/cli> <tag>`: writes `squeal-wc<tag>.mjs` with the WCPU lines of `../watcher-cpu/patch.mjs` (`pass`, `batch`) and `../watch-count/patch.mjs` (`watch`, `update`, `kept`), with anchors for both 0.1.735 and 0.1.736. On 0.1.736 the `watch` line also carries `scanCpuMs` (main-thread CPU spent inside the directory backend's scan steps, summed per step, so work that runs while the start queue yields is left out) and a `files` line logs the hard-linked files a pass hands to `watchFiles`.
- `lib-wca.sh`: `start_wc <tag> [root]` for these tags (the daemon as `ensure` spawns it, `count.mjs` preloaded).
- `prep.sh`: the probe area `docs/probe/` as `../watch-count/prep.sh` makes it, for tags `bef` and `aft` (no overflow files), and the worktree `/home/user/q1` at the commit before it.
- `q1.sh`: three rounds of starts on `/home/user/q1`, each `bef`, `aft`, `bef22`, `aft22`: the `watch` line, the first pass, `watches.mjs` 30 s later.
- `cases.sh <tag>`: `../watch-count/cases.sh` for these tags; the rename and delete cases need files `prep.sh` made per tag and are skipped for `rep`; `CASES=0` runs only the three rescan windows.
- `limit.sh <tag> [K]`: `../watch-count/limit.sh` plus three in-place writes alternately in the last worktree and in `wt1`. Its user-total line (`totals.json`) read 1 watch and 2 instances while 15 daemons ran: that loop failed and was not debugged; the per-daemon rows are the measure.
- `all.sh`: the driver (q1, cases `bef` then `aft`, rescan windows `aft22` then `bef22`, `limit.sh aft 14`). `rep.sh`: queued after it, for `1f190cc1d6`: three rounds of starts alternating `aft` and `rep` (`out/q1rep/`), then `cases.sh rep`. It ran from `/home/user/wca2` so the running `cases.sh` was not overwritten.
- `summary.mjs <out>`: the tables in `out/summary.md`.
- `out/`: the lines the scripts wrote; daemon logs are not kept, except `limit-aft/wt1-wcpu.txt` (the `wt1` daemon's batch and pass lines during the limit run's writes).
