# Wave 0 briefs (Spec 031: boat.dev remote provider research)

Both rows run in parallel with disjoint ownership. Standing researcher model (`docs/board.md`): `--runner claude --model opus --effort high`.

## Row 031-01: `boat-api-and-live`

- **Outcome:** Produce `docs/specifications/031-boat-remote-provider/research/boat-api-and-live.md` answering all 5 numbered questions for topic `boat-api-and-live` in `docs/specifications/031-boat-remote-provider/research/README.md`, backed by official `docs.boat.dev` docs, the installed `boat` CLI (`~/.local/bin/boat`), `~/projects/notes/topics/boat-dev.md`, and bounded live experiments (<= 5 sandbox starts, all deleted).
- **Read first:** `docs/vision.md`, `docs/styleguide.md`, `docs/process.md`, `docs/specifications/031-boat-remote-provider/status.md`, `docs/specifications/031-boat-remote-provider/research/README.md` (topic `boat-api-and-live`), `docs/specifications/026-tiered-and-cloud-execution/research/boat-sandboxes.md`, `docs/specifications/026-tiered-and-cloud-execution/research/probes/boat-sandboxes/sshargs.sh`, `~/projects/notes/topics/boat-dev.md`, and `bench/boat-run.sh`.
- **Shape:** research.
- **Starting seam:** Fetch `https://docs.boat.dev/llms.txt` and linked API/CLI/SSH/snapshot/auto-stop docs, run `~/.local/bin/boat --version`, `~/.local/bin/boat --help`, and `~/.local/bin/boat list` (to record any pre-existing sandboxes), then plan and execute the bounded live probes.
- **Ownership:** `docs/specifications/031-boat-remote-provider/research/boat-api-and-live.md` and `docs/specifications/031-boat-remote-provider/research/probes/boat-api-and-live/`. Leave sibling `provider-seam-and-integration*`, `README.md`, `status.md`, `docs/board*`, `spec.md`, and all `src/`/`test/` files untouched.
- **Done when:** Every numbered question has a tagged answer (`verified by experiment`, `read in official docs`, `read in source code`, or `inferred`) or explicit "not determined, because"; every created research sandbox is deleted (`boat list` shows zero leftover research sandboxes); no secret, token, or absolute home path is printed or committed; `pnpm run check:private` passes with 0 problems; findings and throwaway probes are committed.
- **Role:** Use `/researcher`.

## Row 031-02: `provider-seam-and-integration`

- **Outcome:** Produce `docs/specifications/031-boat-remote-provider/research/provider-seam-and-integration.md` answering all 4 numbered questions for topic `provider-seam-and-integration` in `docs/specifications/031-boat-remote-provider/research/README.md`, grounded in current `HEAD` source code.
- **Read first:** `docs/vision.md`, `docs/styleguide.md`, `docs/process.md`, `docs/specifications/031-boat-remote-provider/status.md`, `docs/specifications/031-boat-remote-provider/research/README.md` (topic `provider-seam-and-integration`), `docs/specifications/026-tiered-and-cloud-execution/spec.md` (Parts 2 to 5), and `docs/specifications/029-proxmox-remote-provider/spec.md` (D1 to D10).
- **Shape:** research.
- **Starting seam:** Inspect `src/core/runner-host/remote/provider.ts`, `src/core/runner-host/remote/providers/index.ts`, `src/core/runner-host/remote/providers/proxy.ts`, `src/core/runner-host/remote/providers/bootstrap/`, `src/core/runner-host/remote/machine-share.ts`, and `test/e2e/spec-029-proxmox.test.ts`.
- **Ownership:** `docs/specifications/031-boat-remote-provider/research/provider-seam-and-integration.md` and `docs/specifications/031-boat-remote-provider/research/probes/provider-seam-and-integration/` (if any). Leave sibling `boat-api-and-live*`, `README.md`, `status.md`, `docs/board*`, `spec.md`, and all `src/`/`test/` files untouched.
- **Done when:** Every numbered question has a tagged answer citing exact file paths, symbol names, and line numbers at current `HEAD`; no absolute home path or private material appears; `pnpm run check:private` passes with 0 problems; findings are committed.
- **Role:** Use `/researcher`.
