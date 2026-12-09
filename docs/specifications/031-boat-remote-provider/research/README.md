# Research brief for spec 031: boat.dev remote provider

Read `docs/vision.md`, `docs/styleguide.md`, `docs/process.md`, `docs/specifications/026-tiered-and-cloud-execution/spec.md` (Parts 2, 3, 4, and 5), `docs/specifications/029-proxmox-remote-provider/spec.md` (D1 to D5), and `../status.md` first.

The human, 2026-12-09, asked to start research for implementing a dedicated `boat.dev` remote provider alongside `agent37` and `proxmox`. Earlier research in Spec 026 (`../../026-tiered-and-cloud-execution/research/boat-sandboxes.md`, 2026-11-23) held off on a built-in provider because of a slow disk flush on one boat.dev machine class (Ryzen 7 9700X). On 2026-12-08, 51 fresh starts verified that the slow-disk bug is resolved (0 of 51 failed Squeal's 10 ms `O_DSYNC` check, 0 false failures across all 8 observed CPU classes; see `~/projects/notes/topics/boat-dev.md`). Meanwhile, Spec 029 (`029-proxmox-remote-provider`) refactored `RemoteMachineProvider` with static traits, extracted shared SSH bootstrap under `providers/bootstrap/`, added dynamic `SshTarget` returns from `wake()`, and row `026-100` added shared proxy support (`providers/proxy.ts`).

Two parallel researcher topics cover this work. Each topic writes `research/<topic>.md` in this folder and commits it with any throwaway probes under `research/probes/<topic>/`. Neither topic reads the other's file.

## Rules for findings documents

- Length: 1 to 4 pages. Structure: Questions answered (a table), Findings per question, Recommendation, Open questions for the human, Sources.
- Tag every finding `verified by experiment`, `read in official docs`, `read in source code`, or `inferred`. Name the commit you read source at and, for outside tools or boat.dev docs, the version and retrieval date.
- Sources: official boat.dev docs (`https://docs.boat.dev/`), the installed `boat` CLI (`~/.local/bin/boat`), this repository, `~/projects/notes/topics/boat-dev.md`, and bounded live experiments on boat.dev. Do not search the open web beyond boat.dev official documentation. Where a source does not answer a question, write "not determined, because".
- Private material rule (`docs/styleguide.md`): never commit absolute home paths (write `~`), recorded agent session logs or transcripts, credentials, API tokens, private organization or client names, or internal infrastructure secrets. Run `pnpm run check:private` before finishing.
- No em-dashes. Short sentences. Data over adjectives.
- Throwaway scripts live under `research/probes/<topic>/` with a `README.md` that marks them throwaway. Keep `node_modules` out of git.
- Do not design the full feature or edit `docs/board.md`, `docs/board/`, `spec.md`, or product code. Touch nothing outside `docs/specifications/031-boat-remote-provider/research/`.

---

## Topic: boat-api-and-live

Earlier files to read and extend (do not repeat):
- `../../026-tiered-and-cloud-execution/research/boat-sandboxes.md` and `../../026-tiered-and-cloud-execution/research/probes/boat-sandboxes/sshargs.sh`
- `../../026-tiered-and-cloud-execution/research/agent37-sandboxes.md`
- `~/projects/notes/topics/boat-dev.md` (2026-12-08 51-sandbox disk fix verification and per-class timings; cite those numbers instead of re-running a large survey)
- `bench/boat-run.sh`

**Safety, cost, and cleanup rules for live boat.dev experiments:**
- The account is signed in via `~/.local/bin/boat` and the local credential-injecting proxy (`BOAT_API_URL`, when set in the shell). Never run `boat login`. Never read, print, log, or commit any token, cookie, auth header, or credential file.
- Keep live spend minimal: aim for at most 5 sandbox starts total (`--no-env` on every create so no account secrets enter a sandbox).
- Never touch, reuse, stop, or delete any sandbox you did not create in this session (`boat list` first to record pre-existing sandboxes).
- Delete every sandbox you create before finishing, and verify `boat list` shows zero leftover research sandboxes.
- No full test suite and no `squeal run --all` in this repository's worktrees.

Questions to answer:

1. **boat.dev REST API vs `boat` CLI, authentication, and proxy/`BOAT_API_URL` behavior.**
   - Inspect official `docs.boat.dev` (`https://docs.boat.dev/llms.txt` and linked API/CLI/auth/sandbox/snapshot/SSH/limits docs) and the installed `boat` CLI (`~/.local/bin/boat --version`, `--help`, subcommand `--help` and `--json` outputs).
   - Document the exact public HTTP REST API surface (base URL, endpoints, methods, request/response JSON shapes, status codes, error formats, pagination/filtering) vs what only the `boat` CLI provides.
   - Compare **direct HTTP API** (Node built-in `node:https`/`node:http` + `providers/proxy.ts`, zero new runtime dependencies, matching `agent37` and `proxmox`) against **spawning the `boat` CLI** (subprocess overhead, PATH/version coupling, `--json` stability) or a hybrid approach. Name any capability gap that forces one choice over the other.
   - Document authentication (`BOAT_API_KEY` or equivalent header/token format, CLI session store) and verify how `BOAT_API_URL` (local HTTP credential-injecting reverse proxy) and standard `HTTPS_PROXY`/`proxy`/`proxyEnv` work. Test whether direct HTTP calls against `BOAT_API_URL` work with a placeholder Authorization header (never printing or reading any real secret), and record any endpoint differences (e.g., `boat status` 403 health check noted in `topics/boat-dev.md`).

2. **SSH connectivity, keys, host-key rotation, and `ControlMaster` behavior.**
   - How does plain `ssh` connect to a boat.dev sandbox without spawning `boat ssh` per command? Inspect `026/research/probes/boat-sandboxes/sshargs.sh`, official docs, API responses, and `boat` CLI behavior.
   - Does the API/CLI return an SSH host, port, login user, and ephemeral/sandbox key or cert, or accept a user-supplied SSH public key on create/account, or require a gateway/`ProxyCommand`?
   - How do SSH host, port, key/credentials, and host keys change across:
     - fresh create,
     - `stop` -> `resume` within 10 minutes (same machine kept),
     - `stop` -> `resume` after >10 minutes (new machine, new IP/endpoint, new host key; docs + prior evidence)?
   - Verify whether Squeal's `ssh` + `ControlMaster` + `ServerAliveInterval` connects cleanly, whether `StrictHostKeyChecking` should use per-machine `known_hosts` or `/dev/null` (`ephemeralHostKey`), and how an open `ControlMaster` behaves when the sandbox stops unexpectedly.
   - Record the SSH user (`uid`, `HOME`, `sudo`), preinstalled tools (`node`, `pnpm`, `git`, `curl`, `tar`, `xz`, `sha256sum`, `libatomic.so.1`, `python3`, `docker`, Chromium), and `chmod 0o555` / `EACCES` behavior for Squeal's permission tests (`remove.test.ts`, `stop-lock.test.ts`).

3. **Sandbox lifecycle, auto-stop TTL, filesystem persistence, snapshots/environments, ownership, and error/abort modes.**
   - Exact API/CLI parameters, response shapes, and state transitions for:
     - **Create:** sizes (`small`, `default`, `large`, `xlarge`), environment (`env` / `--no-env`), `ttl` / auto-stop, naming/labels/tags/metadata for Squeal ownership identification (`squeal-<repoHash8>-<rand6>`), and whether `fork` / custom snapshot / image selection exists in the API and belongs in v1 or later.
     - **Inspect and list:** status values (creating, running, stopping, stopped, deleted/404) and how Squeal distinguishes a stopped sandbox from a deleted/expired one (14-day disk retention).
     - **Stop and resume:** synchronous vs async completion, idempotency on already-stopped/running/404 sandboxes, billing boundary, and slow/failed resume recovery (note `topics/boat-dev.md` observed one 615 s resume on 2026-11-29).
     - **Delete:** from running and from stopped, idempotency on 404, and abort-during-create cleanup so a daemon exit mid-acquire never leaves a billing sandbox behind.
   - **Auto-stop (`ttl`) vs Squeal `idleSleepMinutes`:** boat.dev auto-stop is a wall-clock TTL from create or resume, not idle time (default 1 h). Check whether `ttl` can be set on create and on resume, what min/max/disabled values the API accepts, and what happens if TTL fires while a daemon holds a lease.
   - **Filesystem persistence across stop/resume (critical):** `boat-sandboxes.md` Q6 noted `~/.cache` is not saved and `.boatignore` controls snapshot exclusions. Verify by experiment what survives `stop` -> `resume` (`~/.squeal-remote`, `~/.local/bin`, `~/.cache/squeal`, `/tmp`, `.git`, `node_modules`) and whether any Squeal bootstrap or cache path is at risk of loss.
   - **Rate limits and quota errors:** exact HTTP status codes, headers, and error shapes for start limits (12/min, 60/h, 200/day on Standard), concurrency cap (100), quota exhaustion, invalid size/env, and transient proxy timeouts.

4. **Live smoke and timing experiments (<= 5 sandbox starts total, all deleted).**
   - Cite the 2026-12-08 51-sandbox disk/CPU numbers from `~/projects/notes/topics/boat-dev.md` rather than re-running a large survey.
   - Measure on current boat.dev:
     - create -> SSH-ready wall time on `small` and `default`,
     - preinstalled Node vs `ensureNode` (Node 26.13.0 and 22.19.0) and `chmod`/`EACCES` check,
     - `stop` -> `resume` wall time, SSH endpoint/key delta, and filesystem persistence (`~/.squeal-remote`, `~/.local/bin`, `~/.cache`, `/tmp`),
     - `delete` wall time (from running and from stopped),
     - end-to-end API probe through the chosen transport (create -> inspect -> SSH connect -> stop -> resume -> delete).

5. **Recommendation for `boat` provider config, traits, and defaults.**
   - Recommend the provider kind name (`"boat"` vs `"boat.dev"`), exact `providerConfig` schema and defaults, `RemoteMachineProvider` traits (`sharing`, `template()`, `defaults.start`, `defaults.onSlowDisk`, `replaceOnSlowDisk`), rate-limit/abort handling, and open questions for the human.

---

## Topic: provider-seam-and-integration

Read-only codebase audit at current `HEAD` (no live boat.dev calls needed, no edits to product code).

Earlier files to read:
- `../../026-tiered-and-cloud-execution/spec.md` (Parts 2, 3, 4, and 5)
- `../../029-proxmox-remote-provider/spec.md` (D1 to D10) and `../../029-proxmox-remote-provider/research/provider-seam-and-bootstrap.md`
- `src/core/runner-host/remote/` (especially `provider.ts`, `providers/index.ts`, `providers/proxy.ts`, `providers/bootstrap/*`, `providers/agent37/*`, `providers/proxmox/*`, `machine-share.ts`, `lane.ts`, `connect.ts`, `settings.ts`, `pools.ts`, `pool-router.ts`, `disk-check.ts`, `ssh.ts`, `exec-host.ts`)
- `src/cli/remote.ts`, `src/cli/remote-tunnel.ts`, `src/cli/pools.ts`, `src/cli/ps.ts`
- `test/runner-host/remote/` and `test/e2e/spec-029-proxmox.test.ts`

Questions to answer:

1. **Post-029/030 `RemoteMachineProvider` seam audit.**
   - Search `src/` and `test/` for every occurrence of `"agent37"`, `"proxmox"`, `"command"`, `"ssh"`, and `PROVIDER_KINDS`.
   - Confirm whether registering a 5th provider (`boat`) in `src/core/runner-host/remote/providers/index.ts` requires zero vendor branches in core (`provider.ts`, `settings.ts`, `pools.ts`, `pool-router.ts`, `machine-share.ts`, `lane.ts`, `prune.ts`, `prune-unused.ts`, `summary.ts`, `dormant-line.ts`, `cli/remote.ts`, `cli/pools.ts`, `cli/ps.ts`, `snapshot-shape.ts`, Spec 030 `exec-host.ts`, row `026-113` `createdByRun`).
   - List every remaining hardcoded provider list, boundary test (`provider-boundaries.test.ts`, `registry-compat.test.ts`), or seam gap that a `boat` provider must touch or extend.

2. **Shared bootstrap (`providers/bootstrap/`), `providers/proxy.ts`, and SSH transport fit.**
   - Audit `src/core/runner-host/remote/providers/bootstrap/*` and `src/core/runner-host/remote/disk-check.ts` for every remote path written (`~/.local`, `~/.squeal-remote`, `~/.cache`, `/tmp`, shell rc files). Flag any persistent file written under `~/.cache` or `/tmp` (because boat.dev excludes `~/.cache` from snapshots and `/tmp` resets on new-machine resume).
   - Audit `src/core/runner-host/remote/providers/proxy.ts` alongside `agent37/{api,net}.ts` and `proxmox/{api,tls}.ts`:
     - How does `proxy.ts` handle an `https:` API reached through `HTTPS_PROXY`/`proxy`/`proxyEnv` vs an `http://127.0.0.1:<port>` local credential-injecting reverse proxy (like `BOAT_API_URL`)?
     - What placeholder-credential rules (`agent37` vs `proxmox` row `026-100`) apply cleanly when `BOAT_API_URL` or a proxy supplies the real token?
     - Can `boat` reuse `providers/proxy.ts` as-is, or is a small shared helper needed?
   - Trace `machine-share.ts` `wake()` target swap (Spec 029 D3), `lost()` `ControlMaster` teardown, and `ssh.ts`:
     - Verify how `wake(): Promise<SshTarget | void>` updates both `destination` and `sshArgs` (including changing port, host, `-i` key path, or `UserKnownHostsFile`) and persists them to `remote-machines.json` and `squeal ps`.
     - Check whether `boat` needs anything in `src/cli/remote-tunnel.ts` if direct SSH works, or what changes if a tunnel/ProxyCommand were ever needed.

3. **Lifecycle, pooling, slow-disk policy, `squeal exec`, and docs/CLI fit.**
   - Trace `machine-share.ts`, `lane.ts`, `connect.ts`, `pool-router.ts`, `prune.ts`, and `prune-unused.ts`:
     - `sharing: "always"` and `template()` key design (which `providerConfig` fields define the sandbox shape vs transport-only fields like `apiBaseUrl`/`proxy`/`proxyEnv`/`apiKeyEnv` that must stay out of `template()`).
     - `defaults.onSlowDisk` and `replaceOnSlowDisk`: trace exact replacement behavior in `machine-share.ts` when a disk check refuses a machine (including how many replacements are attempted and how that interacts with boat.dev's 12/min, 60/h, 200/day start limits). Compare `agent37` (`refuse` + `replaceOnSlowDisk: true`) vs `proxmox` (`warn` + `replaceOnSlowDisk: false`).
     - Unexpected mid-idle or mid-run stop (e.g. boat.dev's wall-clock auto-stop TTL firing): trace `lost()` -> reconnect -> `wake()` -> `syncGit` to confirm recovery behavior and whether any stale state or false failure can occur.
     - Stacked pools (`local -> proxmox -> boat`, `local -> boat -> agent37`) and Spec 030 `squeal exec` dirty-tree sweep.
   - Inventory every doc, skill reference, setup command, and config/pool help text that enumerates built-in remote providers.

4. **Test strategy, `KEY_FORMAT_VERSION`, and bundle impact.**
   - Map the exact unit, mock-API integration, loopback `sshd` E2E (modeled on `test/e2e/spec-029-proxmox.test.ts`), stacked-pool, `registry-compat.test.ts`, and `provider-boundaries.test.ts` tests needed for `boat`.
   - List the shared test helpers already extracted under `test/runner-host/remote/` by Spec 029 (`fakeSshAt`, `startSshd`, etc.) that `boat` tests can reuse directly.
   - Confirm whether `KEY_FORMAT_VERSION` (`test/keys/key-format.test.ts`) or `test/version-sensitive.txt` is affected by adding a new provider.
