# Open rows: Feature 030: manual command execution (`squeal exec`)

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/030-manual-exec.md`.

## Feature 030: manual command execution (`squeal exec`)

Spec folder `specifications/030-manual-exec/` (stage: approved, human 2026-12-07, task `282d7e4d`). Coordinator `282d7e4d`.

### Wave 1: capacity permits and remote dirty tree (`specifications/030-manual-exec/spec.md` D4, D5; `tasks/wave-1.md`)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 030-01 external local capacity permits and burst core control | running (worker `0bd61916`, `claude/opus/high`) | Add external CLI permit acquisition over `LockFilePool` (`src/core/capacity/`): separate `pool.mark.exec.<sha256(token)[:16]>` mark files that never overwrite daemon marks, initial assumed cores `Math.max(1, Math.floor(hostSlots / 2))` before first `TreeCpu.read()`, strict `cores < hostSlots` burst gate serialized against simultaneous starts, bounded `120 s` wait with status reporting and blocking-holder summary, `TreeCpu` refresh, and clean release on exit/signal/`SIGKILL`. | Unit tests in `test/capacity/` pass on Node 26 and Node 22.19 floor: external mark leaves daemon mark intact, 8 concurrent starts are throttled by initial assumed cores, real `TreeCpu` readings take over on refresh, `120 s` wait timeout reports blockers and clears mark, and `SIGKILL` frees the SQLite permit lock. |
| 030-02 remote `owner.json` `dirty` mark and crash-safe exec sweep | running (worker `eb20131d`, `claude/opus/high`) | Extend `src/core/runner-host/remote/tree-owner.ts` and `tree-host.ts` with `dirty?: true` on `owner.json` (ignored by `holds()`), pre-run `markDirty()`, eager `sweepDirty()` (sweeps untracked paths keeping `.git`/`node_modules`, empties `tmp/` keeping `KEPT_TMP`, reconciles `files.json`, preserves `installed.json`, clears `dirty`), same-worktree `dirty` crash recovery inside `handOverInTurn` preserving `installed.json`, and `envPath()` exposure on `TreeHost`. | Unit tests in `test/runner-host/remote/` pass on Node 26 and Node 22.19 floor: `dirty: true` keeps `holds()` true, normal `sweepDirty()` removes extras and clears `dirty` while keeping `installed.json`, simulated crash recovery on next `tree()` attach sweeps extras, reconciles `files.json`, and preserves `installed.json`. |

### Wave 2: daemon exec protocol and CLI (`specifications/030-manual-exec/spec.md` D1, D2, D3, D7)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 030-03 daemon `exec-begin`/`exec-end` socket protocol and `MachineShare` busy lane | planned | Add `exec-begin` and `exec-end` daemon socket requests (`src/core/daemon/socket-requests.ts`), `MachineShare` busy exec lane blocking idle sleep and lease release with heartbeat/hold-prune crash recovery, pool-stack resolution without waiting on `whenFull: "wait"`, `.git` + tree sync + `markDirty`/`sweepDirty` host RPCs, and `squeal start` preserving live remote `exec` holds (`CommandHoldEntry.placement` / `remoteMachineId`). | Unit tests pass on Node 26 and Node 22.19: `exec-begin` wakes dormant remote and blocks idle sleep, `exec-end` sweeps and unblocks idle sleep, dead CLI clears busy lane via heartbeat while leaving `dirty: true`, `whenFull: "wait"` returns prompt refusal or next pool, `squeal start` preserves live remote `exec` holds. |
| 030-04 `squeal exec` and permit-gated `squeal hold` CLI + SSH runner | planned | Expose `squeal exec [--max <duration>] -- <cmd> [args...]` sharing `src/cli/hold.ts` lifecycle; wire `exec-begin`/`exec-end` + SSH launch reusing `ControlMaster` with remote `envPath`, TTY `-t`, and signal forwarding; gate local `squeal exec` and `squeal hold` through `030-01` permits (`0` local permits for remote); handle dead/unresponsive daemon via `whenLost` (`local` vs exit `125` naming `squeal hold`). | CLI tests pass on Node 26 and Node 22.19: `squeal exec` follows remote stack (0 local permits) and local fallback (1 permit), `squeal hold` stays local with 1 permit, `whenLost: "not-run"` exits `125`, start line names placement/provenance, exit codes and signals pass through unchanged. |

### Wave 3: observability, telemetry, and harness docs (`specifications/030-manual-exec/spec.md` D6, D7)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 030-05 `squeal ps` held-command and external permit visibility | planned | Surface active `commandHold` entries and external `LockFilePool` permits in `squeal ps` text and `--json` (`Held commands` section with worktree, command, placement, PID, local CPU/RAM, permit index, remaining bound), include local trees in host totals, exclude them from orphan/leftover flags (`flags-processes.ts`), and keep default agent `squeal status` minimal. | `test/ps/` and `test/status/` tests pass: active `exec`/`hold` rows and external permits render cleanly, never flagged as leftovers, and default agent `squeal status` stays unchanged besides placement on `holds`. |
| 030-06 `005 D7` telemetry unwrap, `D8` exemption, and skill/help docs | planned | Confirm `005 D8` (`denyWhenCurrent`) exempts `squeal exec` and `squeal hold`, unwrap `squeal exec ... -- <cmd>` and `squeal hold ... -- <cmd>` in `005 D7` adoption telemetry, update `HELP`, `SKILL.md` step 7, and `references/commands.md` across harness plugins (including static shared SSH host caveat and known limits). | Adoption/hook tests pass (`denyWhenCurrent` exempts `exec`/`hold`, D7 counts wrapped test runs); docs and plugin skills pass lint/build checks. |

### Wave 4: end-to-end proof and dogfooding (`specifications/030-manual-exec/spec.md` Testing)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 030-07 loopback `sshd` E2E, crash recovery, burst proof, and live dogfooding | planned | Add loopback `sshd` E2E covering remote `squeal exec` with remote `PATH`, zero store writes, `SIGKILL` crash recovery, `squeal start` remote-hold preservation, `whenLost: "not-run"` refusal, and 8-way local burst throttling; run live dogfooding of an 8x parallel `-t` loop on a remote-configured repo and record findings in `lessons.md`. | E2E tests pass on Node 26 and Node 22.19; `lessons.md` records live dogfooding evidence with zero blockers; Spec 030 ready for `shipped`. |
