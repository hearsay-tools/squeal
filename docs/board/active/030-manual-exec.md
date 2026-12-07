# Open rows: Feature 030: manual command execution (`squeal exec`)

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/030-manual-exec.md`.

## Feature 030: manual command execution (`squeal exec`)

Spec folder `specifications/030-manual-exec/` (stage: approved, human 2026-12-07, task `282d7e4d`). Coordinator `282d7e4d`.

### Wave 4: end-to-end proof and dogfooding (`specifications/030-manual-exec/spec.md` Testing)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 030-07 loopback `sshd` E2E, crash recovery, burst proof, and live dogfooding | review (candidate `0.1.779`, worker `56da27fd`) | Add loopback `sshd` E2E covering remote `squeal exec` with remote `PATH`, zero store writes, `SIGKILL` crash recovery, `squeal start` remote-hold preservation, `whenLost: "not-run"` refusal, and 8-way local burst throttling; run live dogfooding of an 8x parallel `-t` loop on a remote-configured repo and record findings in `lessons.md`. | E2E tests pass on Node 26 and Node 22.19; `lessons.md` records live dogfooding evidence with zero blockers; Spec 030 ready for `shipped`. |
