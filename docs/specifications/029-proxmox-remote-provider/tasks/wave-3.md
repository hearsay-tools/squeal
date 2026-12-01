# Spec 029 Wave 3: E2E, stacked pools, user docs, and live Proxmox dogfooding

Spec: `docs/specifications/029-proxmox-remote-provider/spec.md` (D8, D9, D10).
Wave 1 (`0.1.705`) and Wave 2 (`0.1.707`, `800cc22640`) are landed on `main` and reviewed (`reviews/0.1.705-r3.md` PASS, `reviews/0.1.707-r2.md` PASS).
Wave 3 has two parallel rows with strictly disjoint ownership: `029-08` (E2E + stacked pools + D8 user docs) and `029-09` (live Proxmox host dogfooding + `lessons.md`).

---

## Row 029-08: E2E loopback `sshd`, stacked pools, and user setup docs

**Standing model:** `claude` / `opus` / `high` (`/worker`).

### Owned files

Create:
- `test/e2e/spec-029-proxmox.test.ts` (and optional small fixture helper `test/e2e/spec-029-proxmox-fixture.ts` if needed to keep the test file readable)

Edit:
- `plugins/claude-code/skills/squeal/references/policy.md` (add Proxmox to the `provider`, `providerConfig`, and `pools` tables, plus a concise `### Proxmox VE` section covering D8)

Do **not** edit:
- `src/` (if a real product bug surfaces in E2E, stop and report it to the coordinator rather than widening ownership)
- `package.json`, `install.sh`, `plugins/codex/`, `plugins/*/dist/`, `docs/board/`, `docs/specifications/029-proxmox-remote-provider/lessons.md`, or `src/core/keys/key-format.ts` (`KEY_FORMAT_VERSION` stays 21).

### Requirements

1. **Built-bundle E2E against mock HTTPS PVE API + real loopback `sshd` (`test/e2e/spec-029-proxmox.test.ts`, D10.3):**
   - Reuse `test/e2e/remote-sshd.ts` (`startSshd`, `remoteSshdMissing`), `test/e2e/spec-026-build.ts` (`buildPluginDist`), `test/e2e/spec-026-remote-fixture.ts`, and `test/runner-host/remote/providers/proxmox-api-mock.ts` (`ProxmoxMock`).
   - Run the real built plugin CLI/daemon against `ProxmoxMock` (with TLS CA+`serverName` or fingerprint pin) and loopback `sshd` (note: wrap `ssh` on `PATH` as `spec-026-agent37-world.ts` does so non-root loopback `sshd` accepts the test login user and port while keeping Proxmox's real SSH args including `UserKnownHostsFile`, `StrictHostKeyChecking=accept-new`, `ServerAliveInterval`, `ServerAliveCountMax`, and destination IP).
   - Cover end to end:
     a. **Acquire + edit-to-verdict + CLI reporting:** Dormant on start (`start: "on-demand"` default), first edit clones guest, starts it, discovers IP (`127.0.0.1`), passes SSH/Node/Git bootstrap, runs Vitest on the remote, `squeal status` and `squeal ps` show `proxmox:pve2:qemu:<vmid>`, and `squeal remote list` shows the machine cleanly.
     b. **Sleep + dynamic IP change on `wake()` (`127.0.0.1 -> 127.0.0.2`):** Run `squeal remote sleep` (hibernating the guest via Proxmox API), change the mock guest's reported IP from `127.0.0.1` to `127.0.0.2` (listening on loopback `127.0.0.2` or mapping both `127.0.0.1` and `127.0.0.2` to loopback `sshd` via the test `ssh` wrapper while asserting the real `ssh` invocation target changed to `<user>@127.0.0.2`), make another edit, wait for verdict: verify the daemon wakes the guest, closes the old ControlMaster, persists the new `127.0.0.2` destination in `remote-machines.json`, and returns a passing verdict without re-cloning.
     c. **Prune:** Remove the worktree (or stop daemon and remove worktree), run `squeal remote prune`, verify `POST .../status/stop` + `DELETE ?purge=1` (never `destroy-unreferenced-disks`), guest gone from `ProxmoxMock`, and per-machine `known_hosts` removed.
   - **Stacked pool spillover (`local -> proxmox -> agent37`, D9, D10.3):**
     - Following `test/e2e/spec-026-slice2-walk.test.ts` / `spec-026-slice2-fixture.ts`, configure a 3-tier stack `["local", "proxmox", "agent37"]` with `local` (`maxLeases: 1`), `proxmox` (`maxLeases: 1`), `agent37` (`maxLeases: 2`).
     - Drive 3 worktrees concurrently (or sequentially holding leases): verify worktree 1 binds `local`, worktree 2 spills to `proxmox` (`local full 1/1`), and worktree 3 spills to `agent37` (`local full 1/1, proxmox full 1/1`), with `squeal remote list` grouping leases and machines cleanly by pool and zero extra Proxmox clones beyond `maxLeases: 1`.
     - Verify `proxmox` pool respects `whenFull` and releases its lease when sleeping/pruned.

2. **D8 user setup docs (`plugins/claude-code/skills/squeal/references/policy.md`):**
   - Update the `provider`, `providerConfig`, and `pools` table entries in `policy.md` to include `"proxmox"` (matching the exact config keys in `src/core/runner-host/remote/providers/proxmox/config.ts`: `apiUrl`, `pveNode`, `tokenId`, `tokenSecretEnv`, `tls`, `guestType`, `template`, `pool`, `clone`, `storage`, `cores`, `memoryMb`, `diskGb`, `cpu`, `sshUser`, `sshKeyPath`, `sshPublicKeyPath`, `sshJumpHost`, `ipFilter`, `sleep`, `bootstrap`).
   - Add a concise `### Proxmox VE` section in `policy.md` covering all 4 D8 items:
     - Minimal `PVEAPIToken` privileges (`/vms/<template>`, `/pool/<pool>`, `/storage/<guest-storage>`, `/sdn/zones/<zone>/<bridge>`).
     - QEMU template prerequisites (`qemu-guest-agent`, `curl`, `git`, `tar`, `xz-utils`, `libatomic1`, `openssh-server`, non-root `ubuntu` user; cloud-init `sshkeys` injected automatically from `sshPublicKeyPath` or `<sshKeyPath>.pub`).
     - LXC template prerequisites (pre-baked SSH public key because the Proxmox API cannot inject keys into LXC clones, `curl`, `git`, `tar`, `xz-utils`, `libatomic1`, `ca-certificates`, `openssh-server`, `nesting=1` if Docker is needed, non-root user recommended).
     - Example stacked pool config (`local -> proxmox -> agent37`).
   - Do **not** edit any other `plugins/*` copy of `policy.md`; the coordinator runs `pnpm run build` at integration to mirror `plugins/claude-code/skills/squeal/` across runtimes.

### Verification

- Run `pnpm run lint`, `pnpm run typecheck`, `pnpm run check:private`.
- Run `test/e2e/spec-029-proxmox.test.ts` and `test/keys/key-format.test.ts` on BOTH Node 26 and floor Node 22.19 (`PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH pnpm exec vitest run ...`).
- Do **not** run a full local test suite or commit `plugins/*/dist/` builds.

---

## Row 029-09: Live Proxmox host dogfooding and `lessons.md`

**Standing model:** `claude` / `opus` / `high` (`/worker`; per `docs/board.md`, dogfooding workers stay on Opus).

### Owned files

Create:
- `docs/specifications/029-proxmox-remote-provider/lessons.md`

Do **not** edit:
- Any `src/`, `test/`, `plugins/`, `package.json`, `install.sh`, `docs/board/`, or `spec.md` file. (If dogfooding uncovers a product bug, document it clearly as a blocker in `lessons.md` and report it to the coordinator.)

### Requirements

1. **Lab host safety (mandatory; read before touching the host):**
   - Inspect `/root/pve2-lab/AGENTS.md` via `ssh pve2-ops 'cat /root/pve2-lab/AGENTS.md'` and follow every rule strictly (including `PVE2_AGENT=squeal-dogfood`, allowed VMID/pool/storage/template rules, and cleanup).
   - Check `ssh pve2-ops 'cd /root/pve2-lab && bin/list'` before starting and AFTER finishing.
   - Never touch guests owned by any other agent; never modify templates or host config.
   - Put all local Squeal config/state for the dogfood in an isolated scratch directory (`XDG_CONFIG_HOME`, `XDG_STATE_HOME`, temporary fixture repo) so the host's own Squeal daemons and `~/.config/squeal/` are never touched.
   - Destroy every test guest created during dogfooding (via `squeal remote prune`, falling back to lab cleanup only if prune fails, and record any failure honestly!) and verify `bin/list` shows **zero** leftover `squeal-dogfood` guests before finishing.

2. **Live end-to-end runs using the built `0.1.707` bundle (`plugins/claude-code/dist/cli/squeal.mjs`):**
   - Build a realistic small fixture repo (or clone a small test repo with Vitest, `node:test`, a Git `needsRepository` test, and coverage enabled) so every runner/feature is exercised live.
   - **QEMU VM run (`guestType: "qemu"`, `clone: "linked"`, `sleep: "hibernate"`):**
     - Start daemon with `provider: "proxmox"`, `start: "on-demand"`, `runners: ["vitest", "node-test"]`, `lanes: "all"`, `coverage: "remote"`.
     - Verify dormant start -> edit triggers linked clone + cloud-init SSH key + IP discovery + `waitForSsh` + `ensureNode` + `ensureGitTree` -> measure cold acquire-to-verdict time and warm edit-to-verdict time for Vitest, `node:test`, Git (`needsRepository`), and coverage.
     - Run `squeal status`, `squeal ps`, and `squeal remote list` and capture real sanitized outputs.
     - Run `squeal remote sleep` -> verify VM hibernates (`todisk=1`, `lock: suspended`, RAM freed) -> measure sleep time.
     - Make another edit -> measure wake-from-hibernate + edit-to-verdict time (and confirm whether IP stayed or changed and worked cleanly).
     - Stop daemon, remove test worktree, run `squeal remote prune` -> verify VM purged (`purge=1`) and `known_hosts` removed.
   - **LXC container run (`guestType: "lxc"`, `clone: "linked"`, `sleep: "stop"`):**
     - Repeat end-to-end flow on an LXC template (pre-baked key): cold acquire-to-verdict, warm edit-to-verdict (Vitest + `node:test` + Git), `squeal remote list`, `squeal remote sleep` (stop), edit + wake-from-stop + verdict, and `squeal remote prune` -> verify CT purged and `known_hosts` removed.
   - **TLS verification:** Exercise real CA + `serverName` or SHA-256 `fingerprint` pin against the live Proxmox API (confirm zero `insecure` needed if cert/pin is available).

3. **Write `docs/specifications/029-proxmox-remote-provider/lessons.md`:**
   - Record real measured timings (table comparing QEMU VM vs LXC cold acquire, warm edit-to-verdict, sleep, wake-to-verdict, prune), real sanitized CLI outputs (`status`, `ps`, `remote list`), what worked smoothly, any rough edges or bugs found (clearly labeled **blocker** vs **non-blocking follow-up**), resolution of open questions with live evidence, and confirmation that `bin/list` showed zero leftover guests.
   - **Privacy rule (strict):** Never commit private hostnames, real private/tailscale/LAN IPs, real usernames, token secrets, or absolute home paths (use placeholders like `<pve-host>`, `<jump-host>`, `<guest-ip>`). Run `pnpm run check:private` before committing!

### Verification

- Verify `ssh pve2-ops 'cd /root/pve2-lab && bin/list'` has zero leftover guests.
- Run `pnpm run check:private` and `git diff --check`.
- Commit ONLY `docs/specifications/029-proxmox-remote-provider/lessons.md`.
