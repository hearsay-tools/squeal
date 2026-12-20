# Beta.5 follow-up: live managed remotes (Proxmox, Agent37)

2026-12-20, 22:47 to 23:06 UTC. Brief: `tasks/beta-5-remote.md`, managed part.
One task-owned guest at a time, Proxmox first, then Agent37. Both providers
passed every step of the brief. Neither produced a false verdict or ran tests
on this host. Each run left no task-owned guest, instance, key or local
process. One Proxmox attempt was blocked before any guest existed (B1). Agent37
needed three fresh instances to get one usable instance (O1).

## Package under test

| Item | Value |
| --- | --- |
| Dispatch commit | `6f326fb8652b40d28c030305910078032ebabfff` (`GIT_NO_REPLACE_OBJECTS=1`, worktree HEAD) |
| Workflow | Rust release bundles `50690513555`, job `Bundle (linux-x64)` passed (other platforms were still running when downloaded) |
| Artifact | `squeal-linux-x64` via `gh run download 50690513555 -n squeal-linux-x64` |
| Descriptor | `squeal-linux-x64.sha256.json`: version `0.1.812`, target `x86_64-unknown-linux-musl`, commit `6f326fb8…7fff`, tag field `squeal--v0.1.812` |
| Archive SHA-256 | `2e96513888aae0b1e225fd3932c41ef1773364f2a607348c12c2c038ab5436b3` (16,214,119 bytes), equal to the descriptor |
| `bin/squeal` SHA-256 | `a6a66b984736e0c761a396e4e2246990e49ad6c8ab7934940fdd12b6bb0c489f` (38,032,856 bytes), equal to `binarySha256` |
| `bundle.json` | commit `6f326fb8…7fff`; all 46 listed files match their SHA-256; no unlisted file |
| `squeal --version` | `0.1.812`; static-pie ELF |

The descriptor stamps the root package version `0.1.812`, not a beta. That is the stamp at this commit, not a mismatch.

## Isolation and safety

- Every Squeal command ran under `env -i` with `HOME`, `XDG_CONFIG_HOME`, `XDG_STATE_HOME`, `XDG_CACHE_HOME`, `XDG_DATA_HOME`, `XDG_RUNTIME_DIR`, `TMPDIR` and the npm cache in a fresh run directory under a scratch folder outside the repository (`<scratch>`). The only inherited values were `SQUEAL_PROXY`, the variable the existing pool profiles name in `proxyEnv`, and (from the second Proxmox attempt) `SSL_CERT_FILE`, a public CA bundle path. No proxy value, token or key was printed, copied or logged.
- The private `remote.json` held one pool, copied from the existing profile, under a unique key `b5m-<task>-<provider>`. It added `maxLeases: 1`, `keep: 0`, `planning: "remote"` and `whenLost: "not-run"`. One repository entry keyed by the fixture's own path had `stack: [<that pool>]`, `whenFull: "not-run"` and `start: "on-demand"`. The real `~/.config/squeal/remote.json` was only read.
- Before provisioning, `squeal pools list --json` showed the registry under the run's `XDG_STATE_HOME` with 0 machines and only the private pool. The daemon store sits in the fixture's own `.git/squeal`. Code reading confirmed this, along with points that matter for secrets:
  - no `SQUEAL_*` directory override;
  - environment values never cross the SSH wire, and the allowlist sends names only;
  - the Agent37 tunnel gets `--proxy-env SQUEAL_PROXY` by name;
  - the local `ssh` config forwards only `LANG` and `LC_*`.
- Cleanup path checked before provisioning: `keep: 0` releases the guest at daemon exit (`machine_share/exit.rs` → `ReleaseReason::Unused` → destroy), then `squeal pools prune` after moving the worktree away. A manual API delete was prepared only for a guest that was absent from the pre-run inventory and named for this run's repository hash. It was not needed.
- Read-only inventories, via the same proxy, before and after each run: the Proxmox pool members (VMID, type, name, status) and the Agent37 instances and SSH key names. No existing guest, instance, key, account setting, daemon or installation was changed. Squeal registers no SSH key (no `/v1/ssh-keys` write in the provider). The account's one key was there before and after.

## Fixture

A fresh Git repository per run: `src/core.ts` imported by 10 Vitest test files (`test/r01` to `r10`), plus `src/other.ts` and `test/other.test.ts`. Vitest `5.1.2` (npm, `package-lock.json`); `squeal.config.json` sets only `baseline.onStart: "lookup-only"`. The 10 readers are more than the edit tier, so a source wait on `src/core.ts` has to cover all of them. Breaking edit: `x * 2` to `x * 3` (all 10 fail); correction: back to `x * 2`.

Order per provider:
1. `squeal hook claude-code session-start` (hook-first start, no `squeal start`).
2. Breaking edit, then only read-only store reads until 10 current failures (no status, no run).
3. `squeal hook claude-code post-tool-use` (`PostToolBatch`).
4. `squeal status --wait 300000 src/core.ts`.
5. Correction and the same wait, then the post-tool hook.
6. A second warm break and fix, `squeal run --all --wait`, `squeal stop`, prune and inventory.

## Results

| Step | Proxmox LXC (`<pve-node>`, template from the existing profile, 6 GiB) | Agent37 EU `vm` 4/8/10, template from the existing profile |
| --- | --- | --- |
| Hook session-start (cold, starts daemon) | rc 0, 121 ms; "registered at revision 0" | rc 0, 116 ms |
| Remote state before the edit | `stack dormant: starts on first code edit or squeal run` | same |
| Edit to revision 1 | 0.55 s | 0.55 s |
| Edit to remote awake (clone or create, boot, SSH, Node v26.13.0, bundle, tree, `npm ci`) | 26.3 s, guest `proxmox:<pve-node>:lxc:<vmid>` | 135.2 s total: 2 failed fresh instances (O1), then `agent37:eu:vm:<instance>` awake 10.0 s after its acquire began |
| Edit to 10 current failures in the store, nothing requested | 27.9 s (3 runs: 4, 4, 2 files; 0.50, 0.41, 0.30 s each) | 140.5 s (3 runs; 1.49, 1.48, 1.29 s each) |
| First post-tool hook | rc 0, 51 ms; `10 checks changed (10 tests) at revision 1`, 10 `FAIL` with message and location | rc 0, 45 ms; same 10 `FAIL` |
| Source wait, broken | rc 1, 23 ms; 10 of 10 selected readers current fail at revision 1 | rc 1, 22 ms; same |
| Source wait after the correction | rc 0, 2.8 s; 10 of 10 current pass at revision 2 | rc 0, 6.7 s; same |
| Next hook | `FAIL -> PASS` for 10 tests | same |
| Second warm break / fix (source wait) | rc 1 in 2.9 s / rc 0 in 2.8 s | rc 1 in 6.8 s / rc 0 in 6.6 s |
| `squeal run --all --wait` | rc 0, 0.42 s; ran `test/other.test.ts`, checkpoint completed, all 11 current | rc 0, 1.33 s; ran 1 file, 10 already current |
| Stale counts | 0 stale at every wait; worktree "not current: 1 of 11 (1 unknown)" until `run --all` (`other.test.ts`, never queued under lookup-only, named in Outstanding) | same |
| Remote line in plain `status` | `pool b5m-…-proxmox: proxmox proxmox:<pve-node>:lxc:<vmid>: awake; background, edit, slow and group runs of vitest, node-test, pytest, jest; planning remote; environment remote-key (linux/x64, Node v26.13.0); proven at …` | same shape, `agent37 agent37:eu:vm:<instance>` |
| Local fallback | none: 0 Vitest processes on the host in 245 samples at 200 ms; the daemon's only child was `ssh` through `-J <jump-host>` | none: 0 runner processes in 825 samples (9 matches were another process's `gh api graphql` text); the daemon's only child was `ssh` with `squeal remote-tunnel agent37 <instance> --proxy-env SQUEAL_PROXY` |
| `squeal stop` to empty registry | under 4.7 s (read after a 2 s pause); guest destroyed by the `keep: 0` cap; known-hosts file removed | under 9.3 s; instance deleted |
| `squeal pools prune` | "No tracked remote machine has a removed worktree or is unused." | same |
| Provider check after | test guest absent from the pool; 0 cluster resources named `squeal-<repo>-*` | `GET /v1/instances/<id>` 404 for all three ids; instance list empty; SSH key names unchanged |

Provider identity: Proxmox guest name `squeal-<repo>-<nonce>` with description marker `squeal-managed: id=proxmox:<pve-node>:lxc:<vmid> repo=<repo>`, test VMID absent from the pre-run inventory. Agent37 instance name `squeal-<repo>-<nonce>`. The registry record named the private pool, the fixture path as repository key, the template digest and, for Proxmox, the guest's pool, VMID and a known-hosts path inside the run's state directory.

Warm edit-to-verdict times cover 10 files in 3 sequential runs (Agent37 runs took about 1.3 to 1.5 s each). They are not comparable with the one-file 0.45 s (Proxmox, 029) or 1.47 s (Agent37, 026) TypeScript figures. One run each, on a shared host (load 0.9 to 6.2), so no timing conclusion.

## Findings

No correctness failure. No result was reported for a revision it did not test, and no check ran locally.

| Id | Kind | What | Evidence |
| --- | --- | --- | --- |
| B1 | setup limit (not a Squeal defect) | With the environment cleared, the native client did not trust the certificate the credential-injecting proxy presents. Every attempt said `b5m-…-proxmox unreachable (Proxmox GET /nodes/<pve-node>/lxc: untrusted certificate (CERT_UNTRUSTED))` and retried each minute. No clone was attempted. Adding the host's existing `SSL_CERT_FILE` (public CA bundle path) fixed it. Sessions that inherit the host environment carry that variable already | First attempt 22:52 to 23:00 UTC, 6 min; registry 0 machines; no new VMID |
| O1 | observation, provider readiness | 2 of 3 fresh Agent37 instances failed bootstrap 2.6 s after creation: `could not provide Node v26.13.0 on node@<id>.agent37.app: squeal remote-tunnel: tunnel to <id>-22022.agent37.app: refused: HTTP 502`. Squeal deleted each one at once (both 404 afterwards). It then waited the one-minute retry interval before the next acquire, so the first verdict came 140 s after the edit instead of about 15 s. The Agent37 path calls no SSH readiness wait before `ensure_node`. Proxmox does (`wait_for_ssh`, `providers/proxmox/machine.rs:121`). TypeScript has the same split (`bootstrap/ssh-ready.ts` used by Proxmox only), so this is parity, not a Rust regression. Whether a short tunnel-readiness retry inside `acquire` would remove it was not tested | Store notes of the run; inventories |
| O2 | observation (wording) | While the stack is dormant after a failed acquire, plain `status` lists under Outstanding "the daemon is still listing this worktree's test files; `squeal status --wait 60000` waits for it". The Remote line and the first status line correctly name the unreachable pool and `whenFull "not-run"`. Like 029 F2, a certificate rejection reads as an outage that may heal | B1 run, `squeal status` |
| O3 | observation | A break and fix between two post-tool hooks gave the second hook no transition text, since the told state (pass) had not changed. This matches "silence is a feature" | Proxmox second warm cycle |

## Not covered

- Sleep, wake, idle sleep, claimed reuse and QEMU guests (one LXC and one `vm`, each released at daemon exit by `keep: 0`).
- node:test, pytest and Jest on these remotes; coverage records (`squeal code`); the `command` and SSH providers (sibling row).
- A large repository; repeated measurements; Agent37 regions other than EU.
- Antigravity and Codex hooks: only Claude Code `session-start` and `post-tool-use` were exercised.
- The Darwin and Linux arm64 bundles of the same run.

## Retest

The scratch driver lives outside the repository (`<scratch>/driver`).
- `setup.sh <proxmox|agent37>` makes the fixture and private config.
- `step.sh <run> <step>` covers the hooks, edits, waits, sampler and stop.
- `poll-fail.sh` reads the store read-only until N failures.
- `inventory.sh` is read-only.
- `cleanup.sh` stops, prunes and inventories.

It holds no secret. It passes `SQUEAL_PROXY` from the calling shell.
