# Wave 11: oxlint timeouts under load (row 017-41, gh-140)

Coordinator 0faa0e61 (2026-12-05). One row, in two steps: W1 diagnosis, then a timeout and recovery policy the human picks, then W2 builds it (brief added after the decision). Workers never edit `docs/board*`, never run `pnpm run build` or a full suite.

## W1: research, why a 1-file oxlint part passes the 5 s guard under load

Use /researcher. Shape: research, bounded to about 90 minutes.

Outcome: one findings file, `research/issue-140-diagnosis.md`, that names which oxlint child times out under load, why, and two or three timeout and recovery policies with their measured cost. Probes under `research/probes/issue-140-diagnosis/`.

Read: row 017-41 in `docs/board/active/017-lint-checks.md`; `research/issue-140.md` (the 0.1.392 probe, reuse it); spec D3, D7, D9, D11; #140's comments since 2026-11-12 (`gh issue view 140 --comments`): 1 to 16 files time out at load 21 to 46 on 16 cores while direct oxlint takes 304 ms.

Seams: `src/core/lint/provider/oxlint/{provider,run,spawn,cache,configs}.ts` (every child: part, `--debug files`, `--print-config` takes `guardMs` 5,000 wall-clock), the failure window in `provider.ts` `failed`.

Questions, each tagged as `research/README.md` requires:
1. Which children start per part and per keying, at what nice level, and what each costs in CPU and wall time with a real JS plugin (`jsPlugins`, the `--import` preload on).
2. Hypotheses to confirm or rule out: the child runs niced and starves behind normal-priority load; the daemon's event loop is blocked, so the timer fires before the exit is read; several guarded children run back to back for one part; the preload's observation is slow.
3. Real evidence: daemon logs and stores of this host's worktrees (read only) that show a timed-out child, its argv, path count, elapsed time, version and load. Say what the log does not record.
4. A cold pass and a config re-key that reproduce the timeout. Starve the child with a CPU limit (`systemd-run --user --scope -p CPUQuota=`, `taskset`) or block the parent's loop on purpose; never make CPU load on this host. A run that needs real contention goes to a boat.dev sandbox (`~/projects/notes/topics/boat-dev.md`).
5. Policies, each with a fixture result: guard on the child's CPU time with a long wall ceiling; a load- or size-scaled wall guard; timeouts that leave files pending and do not count toward 3-in-10-minutes. For each: a genuine stall (a plugin that loops, one that blocks without CPU) still ends, within what bound; unknown never counts as a pass.

Owns: the findings file and its probes only. No product code, spec or board edit. Check `cat /proc/loadavg` before each measurement and state it.

Done when: the findings file answers 1 to 5 with commands and output, and ends with the decision the human must take.
