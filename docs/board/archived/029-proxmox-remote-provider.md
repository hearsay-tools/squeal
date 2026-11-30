# Finished rows: Feature 029: Proxmox remote provider

Moved from `docs/board/active/029-proxmox-remote-provider.md` verbatim under their wave headings.

### Wave 0: research (`specifications/029-proxmox-remote-provider/research/README.md`, `tasks/wave-0.md`)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 029-01 Proxmox VE API and live LXC/QEMU benchmarks | done (`35fe724894`, researcher `c08c3c06`, 2026-12-01; all lab guests deleted, `check:private` ok) | Research Proxmox VE REST API clone-from-template lifecycle, TLS/auth/SSH key injection/IP discovery, and benchmark LXC vs QEMU on the lab Proxmox host (`proxmox-api-and-live`) | `research/proxmox-api-and-live.md` committed with tagged findings, live LXC+QEMU timings, all test guests deleted, `pnpm run check:private` passes |
| 029-02 Remote provider seam and shared bootstrap audit | done (`7abc85f268`, researcher `341b24dc`, 2026-12-01; `check:private` ok) | Audit `"agent37"` vendor coupling across `src/core/runner-host/remote/`, shared SSH bootstrap extraction, dynamic IP on `wake()`, pool/sleep/diskCheck fit, and test strategy (`provider-seam-and-bootstrap`) | `research/provider-seam-and-bootstrap.md` committed with tagged source citations at HEAD and `pnpm run check:private` passes |
