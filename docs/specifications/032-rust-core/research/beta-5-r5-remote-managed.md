# Beta.5 R5: live managed remotes (Proxmox, Agent37)

2026-12-21, 03:39 to 03:49 UTC. Brief: `tasks/beta-5-r5-verify.md`, "Remote checks", managed part, following `tasks/beta-5-remote.md`. This repeats the R4 cases in `research/beta-5-remote-managed.md` (unchanged) on the R5 bundle. One task-owned guest at a time: Proxmox first, then Agent37.

Both providers passed every step. Neither gave a false verdict, and no test ran on this host. Each run left no task-owned guest, instance, key or local process. No acquisition failed this time. R4's B1 (certificate) did not recur because the driver passes `SSL_CERT_FILE` from the start. R4's O1 (Agent37 bootstrap 502) did not recur: the first fresh instance came up.

## Package under test

| Item | Value |
| --- | --- |
| Dispatch commit | `ac1358675531409db6b34b2889a8a7c0e4ba419e` (`GIT_NO_REPLACE_OBJECTS=1`, worktree HEAD) |
| Workflow | Rust release bundles `50722575084`, event `push`, head SHA equal to the dispatch commit; run `completed`/`success`, all four bundle jobs passed, including `Bundle (linux-x64)` |
| Artifact | `squeal-linux-x64`, id `17405405929`, 16,177,455 bytes, GitHub digest `sha256:2bfd30c449bbc9fde49657f2604b91d9bfa456d1477550e81f79633ee7dcb034`. The zip fetched from the artifact API hashes to the same value, and its archive is byte-equal to the one `gh run download` produced |
| Descriptor | `squeal-linux-x64.sha256.json`: version `0.1.812`, target `x86_64-unknown-linux-musl`, commit `ac135867…419e`, tag field `squeal--v0.1.812` |
| Archive SHA-256 | `abd36bc1462026fd36bd6c393e204a0c6e36b27cfa5fae2e304e9e2b5feb3eaa` (16,213,330 bytes), equal to the descriptor |
| `bin/squeal` SHA-256 | `c5a8929fa633c45d6b459d4d34acea56a78dfe67be61f8e4b1ba860821043c70` (38,032,856 bytes), equal to `binarySha256` |
| `bundle.json` | commit `ac135867…419e`; all 46 listed files match their SHA-256; no unlisted file |
| `squeal --version` | `0.1.812`; static-pie ELF |

As in R4, the descriptor stamps the root package version `0.1.812`. That is the stamp at this commit, not a mismatch.

## Isolation and safety

Same setup as R4 (see that report for the code reading behind it). Points specific to this run:

- A fresh scratch folder outside the repository (`<scratch>`) holds the driver. The driver is R4's scripts copied and adapted only in paths and in the pool key (`b5r5-<task>-<provider>`). No earlier run directory, guest, lease, registry or state was read or reused.
- Every Squeal command ran under `env -i`. `HOME`, all `XDG_*` directories, `TMPDIR` and the npm cache sat in a fresh run directory. The only inherited values were `SQUEAL_PROXY` (named by the existing profiles' `proxyEnv`) and `SSL_CERT_FILE` (CA bundle path). No proxy value, token or key was printed, copied or logged.
- The private `remote.json` held one pool copied from the existing profile with `maxLeases: 1`, `keep: 0`, `planning: "remote"`, `whenLost: "not-run"`. It had one repository entry for the fixture path with `whenFull: "not-run"` and `start: "on-demand"`. Before each run, `squeal pools list --json` showed 0 machines. The real `~/.config/squeal/remote.json` was only read.
- The driver took read-only inventories through the proxy: once at the start, before and after each run, and once at the end. They covered Proxmox pool members, Agent37 instances and Agent37 SSH key names. The inventory also listed guests and instances of other tasks. None was touched. The final inventory's id set equals the initial one.
- No live installation, configuration, daemon, account setting, existing guest or key was changed.

## Fixture and order

The fixture is R4's: `src/core.ts` read by 10 Vitest test files, plus `src/other.ts` and `test/other.test.ts`. It uses Vitest `5.1.2` and `baseline.onStart: "lookup-only"`. Order per provider: hook `session-start` (hook-first start), breaking edit, read-only store polling until 10 current failures, hook `post-tool-use` (`PostToolBatch`), `status --wait 300000 src/core.ts`, correction and the same wait, hook again, a second warm break/fix with waits and a hook, `run --all --wait`, then `squeal stop`, prune and inventory.

## Results

| Step | Proxmox LXC (`<pve-node>`, template from the existing profile) | Agent37 EU `vm`, template from the existing profile |
| --- | --- | --- |
| Hook session-start (cold, starts daemon) | rc 0, 121 ms; "registered at revision 0" | rc 0, 145 ms (text not kept, see Limitations) |
| Remote state before the edit | `stack dormant: starts on first code edit or squeal run` | same |
| Edit to revision 1 | 0.56 s | 0.58 s |
| Edit to remote awake | 12.7 s, guest `proxmox:<pve-node>:lxc:<vmid>`, VMID absent from the pre-run inventory | 10.3 s, `agent37:eu:vm:<instance>`, first instance, no failed acquire |
| Edit to 10 current failures in the store, nothing requested | 14.3 s (3 runs: 0.58, 0.46, 0.33 s) | 15.2 s (3 runs: 1.49, 1.42, 1.24 s) |
| First post-tool hook | rc 0, 51 ms; `10 checks changed (10 tests) at revision 1`, 10 `FAIL` with message and location | rc 0, 133 ms; same 10 `FAIL` |
| Source wait, broken | rc 1, 24 ms; 10 of 10 selected readers current fail at revision 1 | rc 1, 71 ms; same |
| Source wait after the correction | rc 0, 2.1 s; 10 of 10 current pass at revision 2 | rc 0, 8.0 s; same |
| Next hook | `PASS 10 checks recovered (FAIL -> PASS): 10 tests; still failing: 0` | same |
| Second warm break / fix (source wait) | rc 1 in 2.1 s / rc 0 in 3.1 s | rc 1 in 8.1 s / rc 0 in 9.0 s |
| Hook after the second break and fix | rc 0, empty (told state unchanged, as R4 O3) | rc 0, empty |
| `squeal run --all --wait` | rc 0, 0.42 s; checkpoint completed at revision 4, all 11 current | rc 0, 1.36 s; ran only `test/other.test.ts`, all 11 current |
| Stale counts | 0 stale at every wait and status. Worktree "not current: 1 of 11 (1 unknown)" until `run --all`. That is `other.test.ts`, never queued under lookup-only and named in Outstanding | same |
| Remote line in plain `status` | `pool b5r5-…-proxmox: proxmox proxmox:<pve-node>:lxc:<vmid>: awake; background, edit, slow and group runs of vitest, node-test, pytest, jest; planning remote; environment remote-key (linux/x64, Node v26.13.0); proven at …` | same shape, `agent37 agent37:eu:vm:<instance>` |
| Local fallback | none: 0 Vitest processes on the host in 226 samples at 200 ms; the daemon's only child was `ssh` with a known-hosts file inside the run's state directory | none: 0 in 261 samples; the daemon's only child was `ssh` with `ProxyCommand=… squeal remote-tunnel agent37 <instance> --proxy-env SQUEAL_PROXY`, running remote `node` under `nice -n 10` |
| `squeal stop` to empty registry | rc 0; registry empty when read 4.8 s after stop began, including a 2 s pause; guest destroyed by the `keep: 0` cap; known-hosts directory empty | rc 0; registry empty when read 10.9 s after stop began, including a 2 s pause |
| `squeal pools prune` | rc 0, "No tracked remote machine has a removed worktree or is unused." | same |
| Provider check after | test VMID absent from the pool and from cluster resources (`type=vm`); pool member set equal to before | `GET /v1/instances/<id>` 404; instance id set equal to before; SSH key names unchanged |

Host load during the runs: 1-minute load average 14.1 (Proxmox start), 8.6 (Agent37 start) and 19.3 at the end, on 16 vCPUs. Hook and wait times include it.

## Comparison with R4

These are single runs at different times under different host load, so they support no timing conclusion. The correctness results match R4 step for step.

- Edit to awake was shorter: 12.7 s on Proxmox (R4 26.3 s) and 10.3 s on Agent37 (R4 10.0 s after the third acquire, 135.2 s in total).
- On Proxmox, source waits after a correction took 2.1 to 3.1 s (R4 2.8 to 2.9 s).
- On Agent37 they took 8.0 to 9.0 s (R4 6.6 to 6.8 s). The store shows why. Each Agent37 revision had one remote run of 4.7 to 4.9 s, next to runs of 1.4 to 1.6 s. In R4 all runs took 1.3 to 1.5 s. The slower remote runs account for part of the observed wait; this comparison does not isolate a cause.
- Following edits that were still being checked, named waits returned 0.3 to 1.05 s after the last run of its revision ended (store `ended_at` against the wait's exit). That fits R5's once-a-second wait passes (`b5ebe999f3`, `df7d66725f`, `9a8f23c8fc`). The cause was not isolated.

## Findings

No correctness failure. No result was reported for a revision it did not test, and no check ran locally.

| Id | Kind | What |
| --- | --- | --- |
| R4-B1 | not reproduced | With `SSL_CERT_FILE` passed from the first command, Proxmox was reachable at once. The cleared-environment certificate rejection was not retested |
| R4-O1 | not reproduced | Agent37's first fresh instance bootstrapped. R5 changes no remote or provider code: the Rust delta from `6f326fb8652b` touches only the CLI status wait and hook deadline plus tests. This success does not establish that the earlier bootstrap problem is fixed |
| R4-O3 | reproduced, as designed | A break and fix between two hooks gives the second hook no text |
| N1 | observation | Some Agent37 remote runs took 4.7 to 4.9 s, against 1.2 to 1.6 s for the others. Their order differs from R4. The cause (guest, network or host) is unknown |

## Limitations

- The Agent37 `session-start` hook text was not kept. A `| head -1` in the driver's caller cut the log's `tee`. The hook exited 0 in 145 ms and started the daemon: the next `status` showed revision 0 with the remote dormant.
- One run per provider, LXC and Agent37 `vm` only, Claude Code hooks only. R4's "Not covered" list still applies: sleep, wake, claimed reuse, QEMU, other runners, coverage, other Agent37 regions, other platforms' bundles.
- The Proxmox guest was named for this run's repository and absent from the pre-run inventory. After cleanup, no guest with its VMID existed anywhere in the cluster. The cluster has other `squeal-*` guests from other tasks, so this run did not count names.

## Retest

The adapted driver lives in `<scratch>/driver`, outside the repository. It holds no secret. It is R4's driver with new paths, plus an SSH key name read in `inventory.sh`.
