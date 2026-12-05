# Probes: status-wait-cpu (row 025-47)

Throwaway. Nothing here is product code or a test; `research/status-wait-cpu.md` cites the runs.

Setup, all in a scratch directory outside the repository (`$SCRATCH`):

1. `git clone --shared --no-checkout <repo> $SCRATCH/repo`, check out the source worktree's HEAD,
   symlink its `node_modules`, `mkdir -p $SCRATCH/repo/.git/squeal`.
2. `node copy-store.mjs <shared store.sqlite> $SCRATCH/repo <source worktree id>`: one backup
   step of the shared store (one read transaction, about 4 s for 1.9 GB), then the source
   worktree's rows move to the scratch clone's id. Its `meta` rows stay with the source id.
3. `heartbeat.mjs` keeps the scratch worktree's daemon record fresh, with a socket path no daemon
   listens on: the wait judges the daemon alive, its sync is `unsupported`, it asks and promotes
   nothing that arrives anywhere. No real daemon is started, stopped or asked.
4. Copy `plugins/claude-code/dist` and patch the copy's `cli/squeal.mjs`:
   `patch-sql-timing.mjs` (times `get`/`all` by SQL text; `SQL_STACK_MATCH` records callers),
   then `patch-option-a.mjs` or `patch-option-b.mjs` for the prototypes.
5. `SCRATCH=... WT_ID=... run-wait.sh <bundle> <outdir> <ms> <paths...>`; `reads.cjs <outdir>/sql.json`
   counts reads; `profile-summary.mjs <file.cpuprofile> fn1,fn2` splits a CPU profile.

Read-only probes on the shared store: `states-query-scaling.mjs` (run on the copy) and
`marker-rate.mjs` (two tiny reads a second on the shared store).

Delete `$SCRATCH` afterwards: the store copy is 1.9 GB.
