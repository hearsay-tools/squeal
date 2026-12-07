# Open rows: Feature 030: manual command execution (`squeal exec`)

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/030-manual-exec.md`.

## Feature 030: manual command execution (`squeal exec`)

Spec folder `specifications/030-manual-exec/` (stage: approved, human 2026-12-07, task `282d7e4d`). Coordinator `282d7e4d`.

### Wave 3: observability, telemetry, and harness docs (`specifications/030-manual-exec/spec.md` D6, D7)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 030-05 `squeal ps` held-command and external permit visibility | review (candidate `0.1.778`, worker `487f5542`) | Surface active `commandHold` entries and external `LockFilePool` permits in `squeal ps` text and `--json` (`Held commands` section with worktree, command, placement, PID, local CPU/RAM, permit index, remaining bound), include local trees in host totals, exclude them from orphan/leftover flags (`flags-processes.ts`), and keep default agent `squeal status` minimal. | `test/ps/` and `test/status/` tests pass: active `exec`/`hold` rows and external permits render cleanly, never flagged as leftovers, and default agent `squeal status` stays unchanged besides placement on `holds`. |
| 030-06 `005 D7` telemetry unwrap, `D8` exemption, and skill/help docs | review (candidate `0.1.778`, worker `4974cb54`) | Confirm `005 D8` (`denyWhenCurrent`) exempts `squeal exec` and `squeal hold`, unwrap `squeal exec ... -- <cmd>` and `squeal hold ... -- <cmd>` in `005 D7` adoption telemetry, update `HELP`, `SKILL.md` step 7, and `references/commands.md` across harness plugins (including static shared SSH host caveat and known limits). | Adoption/hook tests pass (`denyWhenCurrent` exempts `exec`/`hold`, D7 counts wrapped test runs); docs and plugin skills pass lint/build checks. |

### Wave 4: end-to-end proof and dogfooding (`specifications/030-manual-exec/spec.md` Testing)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 030-07 loopback `sshd` E2E, crash recovery, burst proof, and live dogfooding | planned | Add loopback `sshd` E2E covering remote `squeal exec` with remote `PATH`, zero store writes, `SIGKILL` crash recovery, `squeal start` remote-hold preservation, `whenLost: "not-run"` refusal, and 8-way local burst throttling; run live dogfooding of an 8x parallel `-t` loop on a remote-configured repo and record findings in `lessons.md`. | E2E tests pass on Node 26 and Node 22.19; `lessons.md` records live dogfooding evidence with zero blockers; Spec 030 ready for `shipped`. |
