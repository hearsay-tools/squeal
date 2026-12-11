# Open rows: Feature 029: Proxmox remote provider

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/029-proxmox-remote-provider.md`.

## Feature 029: Proxmox remote provider

Spec folder `specifications/029-proxmox-remote-provider/` (stage: shipped). Row 029-11 taken by coordinator ee5e5c6c on the human's word, 2026-12-11.

### Wave 38 of spec 018: CI timing failures (2026-12-11; brief `specifications/018-ci-and-shared-results/tasks/wave-38.md`; coordinator ee5e5c6c)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 029-11 `discoverIp`'s deadline test expects one reason and gets the other on a slow runner (was Triage `proxmox-ip-test-timing`) | running (Wave 38; the human, 2026-12-11, to coordinator ee5e5c6c: "Fix all three") | Test only: `test/runner-host/remote/providers/proxmox-machine.test.ts` "fails at its deadline naming the guest and ipFilter" stops depending on whether the mock API's first poll answers within 60 ms (exact-main CI 48774877374, 2026-12-11; three earlier). | The test passes regardless of runner speed, still checks the reason, the guest, the ipFilter and the 60 ms; no product file changes. |
