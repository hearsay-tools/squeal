# Spec 030 Wave 4: End-to-end proof and dogfooding (`030-07`)

Coordinator: `282d7e4d`
Spec: `docs/specifications/030-manual-exec/spec.md` (Testing)
Status: `docs/specifications/030-manual-exec/status.md`
Prior waves landed on `main`:
- Wave 1 (`030-01`, `030-02`): `0.1.775` / released `0.1.776`
- Wave 2 (`030-03`, `030-04`): `0.1.777` (`9b04f4fe85`)
- Wave 3 (`030-05`, `030-06`): `0.1.778` (`4d9c1bf95e`)

---

## Row `030-07`: Loopback `sshd` E2E, crash recovery, burst proof, and live dogfooding

### Objective
Deliver the end-to-end verification suite (`test/e2e/spec-030-exec.test.ts` plus any focused E2E fixture helper under `test/e2e/`) and live dogfooding report (`docs/specifications/030-manual-exec/lessons.md`) required by `docs/specifications/030-manual-exec/spec.md` ("Testing" sections 2 and 3) so Spec 030 is ready to move to `Stage: shipped`.

### File ownership
- `test/e2e/spec-030-exec.test.ts` (and optional `test/e2e/spec-030-exec-fixture.ts` if helpful)
- `docs/specifications/030-manual-exec/lessons.md`
- If E2E or live dogfooding exposes a genuine product bug in Spec 030 code, fix the minimal root cause cleanly and note it in your summary and `lessons.md` (do NOT edit `package.json`, `install.sh`, `plugins/*/dist/`, or `docs/board/*`).

### Required E2E coverage (`test/e2e/spec-030-exec.test.ts`)
Use the real non-root loopback `sshd` harness in `test/e2e/remote-sshd.ts` (`startSshd`, `remoteSshdMissing`) — skip only the loopback `sshd` tests if `remoteSshdMissing()` returns a reason — and run real daemon + real CLI (`squeal exec`, `squeal hold`, `squeal start`, `squeal ps`, `squeal status`) processes (no fake SSH shims for the loopback tests):

1. **Remote `squeal exec` over loopback `sshd` (happy path + zero store writes + eager sweep):**
   - Run `squeal exec -- ...` over real loopback `sshd` against a live daemon serving a remote-configured fixture repo.
   - Verify remote `envPath` is first on `PATH`, stdout and stderr stream through, exact exit codes (`0` and non-zero, e.g. `7`) pass through unchanged, `store.sqlite` records zero new test results / unchanged revision, and 0 local host permits are taken.
   - Create an untracked file inside the remote tree during `<cmd>`; verify `exec-end` removes the untracked file and clears `dirty` while preserving `installed.json`, and a subsequent Squeal validation pass completes cleanly with zero `unsynced` refusals.
2. **Wrapper-only `SIGKILL` vs both-process `SIGKILL` crash recovery over loopback `sshd`:**
   - Start a long-running remote `squeal exec` over loopback `sshd` that writes a residue file inside the remote tree.
   - While active, verify `squeal ps --json` reports the active remote held command (`placement: "remote"`, `remoteMachineId` populated, local `cpuPct`/`privateBytes` null) and raises zero orphan / `foreign-permit` flags on wrapper or SSH child.
   - Send `SIGKILL` to **only** the `squeal exec` wrapper while the real `ssh` child remains alive: verify the hold stays live (`holderGone === false`) and is NOT pruned while `ssh` is still running.
   - Send `SIGKILL` to the surviving `ssh` child: verify the daemon's heartbeat prunes the hold, frees the busy lane, leaves `dirty: true` + residue on the remote tree, and the next Squeal validation run (or next `squeal exec`) attaches, sweeps the residue, reconciles `files.json`, preserves `installed.json`, and succeeds cleanly.
3. **`squeal start` live remote-hold preservation + concurrent second remote `exec` refusal:**
   - While a live remote `squeal exec` runs over loopback `sshd`, run `squeal start`: verify it prints the preserved-hold line and keeps the remote hold in the store until the command exits.
   - While that remote `squeal exec` is running, invoke a second concurrent `squeal exec` on the same worktree: verify the second exits `125` promptly (naming `squeal hold`), does not fall back locally, and does not sweep or disturb the first command's active files.
4. **Dead daemon `whenLost` handling (`"not-run"` vs `"local"`):**
   - With daemon stopped and `whenLost: "not-run"`: `squeal exec -- true` exits `125`, names `squeal hold` on stderr, makes zero SSH connections, and leaves no hold entry.
   - With daemon stopped and `whenLost: "local"`: `squeal exec -- ...` runs locally with 1 host permit, prints why it ran locally, exits with the command's exit code, and cleans up its hold and permit mark.
5. **8-way local burst throttling proof (non-sshd, runs everywhere):**
   - Configure a local-only (or `remote.allowed: false`) fixture repo with `capacity.hostSlots: 4` (initial assumed cores = `Math.max(1, Math.floor(4 / 2)) = 2`).
   - Spawn 8 simultaneous local `squeal exec` (or `squeal hold`) processes at once, each recording start/end timestamps to a shared log while running briefly (~400–600 ms).
   - Assert peak concurrent active commands stay within the burst cap (strictly `< 8`, bounded by the initial assumed-core gate before measured CPU takes over), all 8 exit `0`, and zero permit lock files or `pool.mark.exec.*` files remain after completion.
6. **Live `squeal ps --json` local held-command visibility & no `foreign-permit` flag:**
   - While a local `squeal hold` / `squeal exec` holds a real `LockFilePool` permit, run `squeal ps --json` and verify `heldCommands` shows `placement: "local"`, non-null `permitIndex`, non-null `remainingMs`, and zero `foreign-permit` / orphan flags.

### Required live dogfooding (`docs/specifications/030-manual-exec/lessons.md`)
- Run a real live dogfooding exercise (an 8x parallel `-t` Vitest flake loop through `squeal exec` against a remote-configured fixture over loopback `sshd`, plus an 8x local burst run) and record concrete observed metrics in `docs/specifications/030-manual-exec/lessons.md`:
  - Exact setup and commands run (sanitized: use `~` only, NEVER write `/home/<user>` paths or private host/repo names so `pnpm run check:private` stays clean!)
  - Host CPU / concurrency observed under both remote and local 8x loops
  - Daemon hold behavior (`squeal status`, `squeal ps`, `squeal start` during live remote exec)
  - Verification that the subsequent Squeal validation pass ran cleanly without `unsynced` refusals
  - Any rough edges, surprises, or follow-up observations (explicitly stating whether zero blockers remain).

### Verification
- Run `pnpm run typecheck`, `pnpm run lint`, `pnpm run check:private`.
- Run `test/e2e/spec-030-exec.test.ts` on **BOTH** Node 26 AND Node 22.19 floor (`PATH="$HOME/.nvm/versions/node/v22.19.0/bin:$PATH" pnpm exec vitest run test/e2e/spec-030-exec.test.ts`).
- Do **not** run a full test suite or park waiting on hundreds of transitive Squeal affected tests (human 2026-10-25 rule).
- Commit cleanly on your branch and report exact commit SHA, test timings/counts on both Node versions, and dogfooding summary.
