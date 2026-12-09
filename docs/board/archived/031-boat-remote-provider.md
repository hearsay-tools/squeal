# Finished rows: Feature 031: boat.dev remote provider

Moved from `docs/board/active/031-boat-remote-provider.md` verbatim under their wave headings.

Spec folder `specifications/031-boat-remote-provider/` (stage: research; human 2026-12-09: start research for implementing a dedicated `boat.dev` remote provider). Coordinator `652c1707`.

### Wave 0: research (`specifications/031-boat-remote-provider/research/README.md`, `tasks/wave-0.md`)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 031-01 boat.dev API, SSH, lifecycle, and live probes | done (`032c46f4e9`, researcher `68820ea9`, 2026-12-09; 5 starts, all 4 sandboxes deleted, `boat list` clean, `check:private` ok) | Research boat.dev REST API vs `boat` CLI, auth/proxy/`BOAT_API_URL`, SSH connectivity/key/host-key rotation, stop/resume/TTL/persistence/limits, and bounded live probes (<= 5 starts) (`boat-api-and-live`) | `research/boat-api-and-live.md` committed with tagged findings, all research sandboxes deleted (`boat list` clean), `pnpm run check:private` passes |
| 031-02 Remote provider seam and integration audit | done (`2742c73c68`, researcher `6d6d5623`, 2026-12-09; `check:private` ok) | Audit post-029/030 `RemoteMachineProvider` seam, shared bootstrap paths (`~/.cache` / `/tmp`), `providers/proxy.ts` + `BOAT_API_URL`, `wake()` dynamic target swap, pooling/slow-disk/`squeal exec` fit, docs inventory, and test strategy (`provider-seam-and-integration`) | `research/provider-seam-and-integration.md` committed with tagged source citations at HEAD and `pnpm run check:private` passes |
