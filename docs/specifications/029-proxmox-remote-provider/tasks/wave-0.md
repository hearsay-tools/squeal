# Wave 0 briefs (Spec 029: Proxmox remote provider research)

Both rows run in parallel with disjoint ownership. Standing researcher model (`docs/board.md`): `--runner claude --model opus --effort high`.

## Row 029-01: `proxmox-api-and-live`

- **Outcome:** Produce `docs/specifications/029-proxmox-remote-provider/research/proxmox-api-and-live.md` answering all 5 numbered questions for topic `proxmox-api-and-live` in `docs/specifications/029-proxmox-remote-provider/research/README.md`, backed by Proxmox VE official API docs, `/root/pve2-lab/` on `pve2-ops`, and live LXC + QEMU benchmarks on the lab Proxmox host.
- **Read first:** `docs/vision.md`, `docs/styleguide.md`, `docs/process.md`, `docs/specifications/029-proxmox-remote-provider/status.md`, `docs/specifications/029-proxmox-remote-provider/research/README.md` (topic `proxmox-api-and-live`), `docs/specifications/026-tiered-and-cloud-execution/research/agent37-sandboxes.md`, and `/root/pve2-lab/AGENTS.md` via `ssh pve2-ops`.
- **Shape:** research.
- **Starting seam:** Run `ssh pve2-ops 'cd /root/pve2-lab && cat AGENTS.md && bin/list --json'` to see the lab host rules, Proxmox version, and available templates, then inspect `/root/pve2-lab/bin/*` and run the live LXC and QEMU probes.
- **Ownership:** `docs/specifications/029-proxmox-remote-provider/research/proxmox-api-and-live.md` and `docs/specifications/029-proxmox-remote-provider/research/probes/proxmox-api-and-live/`. Leave sibling `provider-seam-and-bootstrap*`, `README.md`, `status.md`, `docs/board*`, `spec.md`, and all `src/`/`test/` files untouched.
- **Done when:** Every numbered question has a tagged answer (`verified by experiment`, `read in official docs`, `read in source code`, or `inferred`) or explicit "not determined, because"; every created test LXC/VM and temp SSH key is deleted (`bin/list` clean); `pnpm run check:private` passes with 0 problems; findings and throwaway probes are committed.
- **Role:** Use `/researcher`.

## Row 029-02: `provider-seam-and-bootstrap`

- **Outcome:** Produce `docs/specifications/029-proxmox-remote-provider/research/provider-seam-and-bootstrap.md` answering all 4 numbered questions for topic `provider-seam-and-bootstrap` in `docs/specifications/029-proxmox-remote-provider/research/README.md`, grounded in current `HEAD` source code.
- **Read first:** `docs/vision.md`, `docs/styleguide.md`, `docs/process.md`, `docs/specifications/029-proxmox-remote-provider/status.md`, `docs/specifications/029-proxmox-remote-provider/research/README.md` (topic `provider-seam-and-bootstrap`), and `docs/specifications/026-tiered-and-cloud-execution/spec.md` (Parts 2–5).
- **Shape:** research.
- **Starting seam:** Inspect `src/core/runner-host/remote/provider.ts`, `src/core/runner-host/remote/providers/index.ts`, `src/core/runner-host/remote/providers/agent37/bootstrap.ts`, and `src/core/runner-host/remote/machine-share.ts`.
- **Ownership:** `docs/specifications/029-proxmox-remote-provider/research/provider-seam-and-bootstrap.md` and `docs/specifications/029-proxmox-remote-provider/research/probes/provider-seam-and-bootstrap/` (if any). Leave sibling `proxmox-api-and-live*`, `README.md`, `status.md`, `docs/board*`, `spec.md`, and all `src/`/`test/` files untouched.
- **Done when:** Every numbered question has a tagged answer citing exact file paths, symbol names, and line numbers at current `HEAD`; `pnpm run check:private` passes with 0 problems; findings are committed.
- **Role:** Use `/researcher`.
