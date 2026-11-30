# Open rows: Feature 029: Proxmox remote provider

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/029-proxmox-remote-provider.md`.

## Feature 029: Proxmox remote provider

Spec folder `specifications/029-proxmox-remote-provider/` (stage: research, human 2026-11-30: built-in Proxmox VE remote provider supporting both LXC and QEMU clone-from-template lifecycle, starting with live research and a spec). Coordinator `de6dc156`.

### Wave 0: research (`specifications/029-proxmox-remote-provider/research/README.md`, `tasks/wave-0.md`)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 029-01 Proxmox VE API and live LXC/QEMU benchmarks | running (researcher `c08c3c06`, `claude` `opus` `high`) | Research Proxmox VE REST API clone-from-template lifecycle, TLS/auth/SSH key injection/IP discovery, and benchmark LXC vs QEMU on the lab Proxmox host (`proxmox-api-and-live`) | `research/proxmox-api-and-live.md` committed with tagged findings, live LXC+QEMU timings, all test guests deleted, `pnpm run check:private` passes |
| 029-02 Remote provider seam and shared bootstrap audit | running (researcher `341b24dc`, `claude` `opus` `high`) | Audit `"agent37"` vendor coupling across `src/core/runner-host/remote/`, shared SSH bootstrap extraction, dynamic IP on `wake()`, pool/sleep/diskCheck fit, and test strategy (`provider-seam-and-bootstrap`) | `research/provider-seam-and-bootstrap.md` committed with tagged source citations at HEAD and `pnpm run check:private` passes |
