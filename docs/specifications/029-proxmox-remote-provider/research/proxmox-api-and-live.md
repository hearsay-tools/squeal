# Research: proxmox-api-and-live

Topic `proxmox-api-and-live` of `README.md` (row 029-01). Researcher c08c3c06, 2026-11-30 22:30 to 23:20 UTC. It extends `../../026-tiered-and-cloud-execution/research/agent37-sandboxes.md` and `boat-sandboxes.md` and reuses their probes unchanged (Squeal `62e4e3b56`, 0.1.611, Node 26.13.0), so the numbers compare directly. Repository read at `dc50298b3`. Lab host: Proxmox VE **9.2.2** (`pve-manager/9.2.2/b9984c6d90a4bd80`, kernel 7.0.2-6-pve), one node, AMD Ryzen 9 3900X (12 cores, 24 threads), 62.7 GiB, guest disks on LVM-thin, reached only through its management LXC. API schema: the lab host's own `/pve-docs/api-viewer/apidoc.js` (9.2.2) and pve.proxmox.com's (docs 9.3.1), both fetched 2026-11-30; source read: `qemu-server` `2f13e3478`, `pve-container` `44a1c931b` (git.proxmox.com `HEAD`, 2026-11-30). Guests made: 2 VMs and 1 LXC for the workloads and power checks, 1 LXC template, and 12 clones for clone, race, abort and boot checks. All destroyed, the temporary key deleted (`probes/proxmox-api-and-live/results/cleanup.txt`). Probes and raw output: `probes/proxmox-api-and-live/`. No other pool guest ran; the operator worked on guests outside the pool during the session.

Tags: **[exp]** verified by experiment, **[docs]** read in official docs, **[src]** read in source code, **[inf]** inferred.

**Verdict.** A Proxmox host is a fast runner host for Squeal: edit to verdict over a kept SSH connection through a jump host was 0.71 to 0.73 s for one Vitest file and 1.83 to 1.91 s for ten, on both an LXC and a VM, 0 false failures in the 50 + 10 + 3 files run per guest (the 3 `chmod` failures as root are expected, Q4), and every `dsync` write under 1.1 ms. The two guest types differ in lifecycle, not speed. A VM can hibernate (`suspend todisk=1`): 10 s to sleep, 3.9 s to wake, host RAM freed, and the warm runner host and its SSH session survive. An LXC cannot suspend (CRIU fails); it stops and starts in 4.5 to 5.8 s cold. Proxmox cannot inject SSH keys into an LXC clone through the API; it can into a VM clone through cloud-init.

## Questions answered

| # | Question | Answer |
|---|---|---|
| 1 | REST lifecycle, races, abort, privileges | Clone returns a UPID in 16 to 28 ms; the task runs on the node whatever the client does. Linked clone 1.0 to 1.8 s, full 5.4 to 17.8 s. Two clones of one LXC template at once: the second fails at once `CT is locked (disk)`; same `newid` on QEMU: `unable to create VM N: config file already exists`. `DELETE /tasks/{upid}` aborts a clone and leaves nothing. `destroy-unreferenced-disks=1` failed on a broken storage and left a config without its disk. Least privilege listed below **[exp][docs][src]** |
| 2 | TLS, SSH, key injection, IP discovery | `node:https` with `ca` and `servername` works on 22.19 and 26.13, no dependency; `fetch` cannot name the TLS host. SSH through `ProxyJump`: 382 to 394 ms new, 9 ms over a master. LXC clones copy the template's `authorized_keys` and SSH host keys; `ssh-public-keys` exists only on create. VM clones take `sshkeys` through cloud-init. IPs: LXC `/interfaces` 0.03 to 1.1 s after start, VM guest agent 8.9 to 10.7 s (50 s on a template that installs the agent at first boot); same IP after stop and start **[exp][docs]** |
| 3 | Timings A | LXC: create from an OS template 2.9 s, linked clone 1.0 s, start 1.5 to 1.8 s, to SSH about 6 s; bootstrap 42 s. VM: linked clone 1.5 s, start to SSH 12 to 16 s on a template with the agent; bootstrap 30 s. VM pause 0.28 s and resume 0.28 s (no RAM freed); hibernate 4.9 to 10.0 s, frees 2.3 to 5.25 GiB, resume 3.1 to 3.9 s, warm host survives. LXC suspend fails; stop/start 4.5 s, shutdown/start 5.8 s. Destroy of a stopped guest 0.26 to 0.78 s; a running one is refused (VM) or needs `force=1` (LXC, 1.8 s) **[exp]** |
| 4 | Workloads B | `dsync` 0.86 to 0.90 ms (LXC), 1.06 to 1.12 ms (VM). `test/capacity` 2.4 to 2.5 s, 72/72. Edit to verdict over SSH above; node:test 0.11 to 0.12 s. Root in the LXC fails the 3 `chmod` tests as on `agent37-ubuntu`; the VM's `ubuntu` user passes 22/22. Docker works in both; WAL, `fs.watch`, process groups, `nice` work. The default VM CPU model hides SHA-NI: SHA-256 3.8 times slower, Vitest unchanged **[exp]** |
| 5 | Config and defaults | A `proxmox` `providerConfig` with `guestType`, `node`, `template`, `clone: "linked"`, API URL, token id and secret env name, CA file or fingerprint, `sshJumpHost`, per-machine `known_hosts`; VM default sleep `hibernate`, LXC default `stop`; ownership in the description at clone time; `diskCheck` default `warn` **[inf]** |

## Findings

### Q1. API lifecycle

Endpoints, from the 9.2.2 schema and exercised live unless noted **[docs][exp]**:

| Step | Call | Notes |
|---|---|---|
| Inspect | `GET /nodes/{n}/{qemu\|lxc}/{id}/status/current`, `GET .../config` | `status` is `running` also when paused; `qmpstatus: "paused"` tells. A config with `lock: "suspended"` and `vmstate` is a hibernated VM |
| VMID | `GET /cluster/nextid`, `?vmid=N` asserts N is free | Returns the lowest free id, cluster-wide: it saw a VM outside the pool that the token cannot read (400 `VM 130 already exists`) |
| Clone | `POST /nodes/{n}/{qemu\|lxc}/{tpl}/clone` `newid, name\|hostname, pool, full, storage, description` | No `tags`. Returns a UPID string. `storage`/`format` only with `full=1` ("parameter 'storage' not allowed for linked clones") **[src]** |
| Configure | QEMU `POST .../config` (async, UPID) `cores, memory, tags, description, ciuser, sshkeys, ipconfig0, cpu`; LXC `PUT .../config` (sync, null) `cores, memory, swap, tags, description, hostname, nameserver, features` | `sshkeys` must be URL-encoded inside the form value. LXC `ssh-public-keys` exists only on `POST /nodes/{n}/lxc` (create); on `PUT` it is refused: "property is not defined in schema" **[exp]** |
| Resize | `PUT .../resize disk=scsi0\|rootfs size=40G` | Grow only **[docs]** |
| Power | `status/start`, `shutdown` (`timeout`, `forceStop`), `stop`; QEMU `suspend` (`todisk`, `statestorage`), `resume`; LXC `suspend` "experimental" | All return UPIDs |
| Destroy | `DELETE /nodes/{n}/{type}/{id}?purge=1` | A running guest is refused: `VM 117 is running - destroy failed`, `unable to destroy CT 120 - container is running`; LXC takes `force=1`, VM needs `stop` first **[exp][docs]**. `destroy-unreferenced-disks=1` scans every storage: on the lab's broken legacy storage it failed `no such logical volume ...` after removing the disk, leaving the config behind; a second `purge=1` removed it **[exp]** |
| Tasks | `GET /nodes/{n}/tasks/{upid}/status` until `status: "stopped"`, then `exitstatus` `OK` or the error text; `GET .../log` for lines; `DELETE .../tasks/{upid}` stops it | A token may read and stop its own tasks without `Sys.Audit`/`Sys.Modify` **[docs][exp]** |

Measured times (API side, `results/*.jsonl`) **[exp]**:

| Operation | LXC | QEMU |
|---|---|---|
| Linked clone | 1.04 s (8 GiB) | 1.5 s (base, 40 GiB), 1.3 to 1.8 s (`squeal-e2e`) |
| Full clone | 5.4 s (8 GiB, 0.6 GiB used) | 13.7 s (base, 2.2 GiB used), 17.8 s (`squeal-e2e`) |
| Create from OS template (`ostemplate`) | 2.9 s (16 GiB), 9.8 s under load | not applicable |
| Config | 21 to 27 ms | 0.26 to 0.30 s |
| Destroy, stopped | 0.26 s | 0.52 to 0.78 s |
| Destroy, running | `force=1` 1.80 s; or stop 1.29 s + 0.26 s | stop 0.26 s + 0.52 s |

**Races.** Same `newid` twice on QEMU: one wins, the other gets HTTP 500 `unable to create VM 128: config file already exists` within 49 ms, at the call, not in the task. Two QEMU linked clones of one template with different ids both succeed. Two LXC clones of one template, same or different ids: the second fails at once with HTTP 500 `CT is locked (disk)`, because the clone locks the source container **[exp]**. The lab's own client retries on `already exists` and `can't lock file`, with a random 0.2 to 1.5 s pause and a jumped `nextid` (`lib/guests.py` `allocate`), and 7 parallel creates all succeeded **[src]**. A retry loop must therefore cover three texts, and an LXC provider must serialize clones per template or retry `is locked` **[inf]**.

**Abort and leaks.** The clone POST returned in 16 to 28 ms; the clone itself took 1 to 18 s on the node, so a daemon that exits mid-clone leaves a task that finishes without it **[exp]**. `DELETE /tasks/{upid}` 1.5 s into a full LXC clone ended it `clone failed: interrupted by signal`; the task removed its volume and no config remained **[exp]**. A guest appears with `name` and `description` but without `tags` until the next call, and creating an LXC with `tags` is refused for a pool-scoped token (`403 Permission check failed (/vms/120, VM.Config.Options)`, since `/vms/<new id>` gains the pool's rights only once the guest exists) **[exp]**. So the ownership marker a sweep can trust is the `description` set in the clone call; `tags` follow **[inf]**. A missing VMID answers 403, not 404, for a pool token (`GET /nodes/pve2/lxc/125/config` after the abort) **[exp]**.

**Storage constraints** **[docs]** (storage chapter, 9.3.1): linked clones need a storage with the clone feature: LVM-thin, ZFS, Ceph RBD, and qcow2 images on directory, NFS and CIFS storages; plain LVM ("LVM does not support linked clones"), iSCSI and NVMe-oF have none. A linked clone stays on the template's storage ("It is not possible to change the Target storage for linked clones"). The error text is `Linked clone feature is not supported for '<volid>' (scsi0)` on QEMU and `Linked clone feature for '<volid>' is not available` on LXC **[src]** (`Qemu.pm` around line 4843, `LXC.pm` line 2293); not reproduced, since the lab has only LVM-thin. The cloud-init drive of a linked VM clone is created on the template's storage: on the lab, `local-zfs`, a storage the token has no right on **[exp]**. The docs say "You cannot delete an original template while linked clones exist" **[docs]**; the lab's notes say LVM-thin clones survive their template. On LVM-thin the lab is right: deleting the LXC template with three linked clones present succeeded in 0.52 s, and the running clones stopped and were destroyed normally afterwards (`results/cleanup.txt`) **[exp]**. Other storages not tried.

**Least privilege**, from the lab token's effective rights (`GET /access/permissions`), which every call above used, checked against each endpoint's `permissions` in the schema **[exp][docs]**:

| Path | Privileges | Why |
|---|---|---|
| `/vms/<template>` | `VM.Clone`, `VM.Audit` | clone; read its config and type |
| `/pool/<pool>` (propagates to members) | `VM.Allocate`, `VM.Audit`, `VM.PowerMgmt`, `VM.Config.CPU`, `VM.Config.Memory`, `VM.Config.Disk`, `VM.Config.Options`, `VM.Config.Cloudinit` (QEMU), `VM.Config.Network` (LXC create), `VM.GuestAgent.Audit` (QEMU IP), `Pool.Audit` | clone into the pool, destroy; size, tags, description, resize, `suspend todisk` (needs `VM.Config.Disk`), cloud-init keys; power; IP; list members |
| `/storage/<guest storage>` | `Datastore.AllocateSpace`, `Datastore.Audit` | disks, full clones, the hibernation state volume |
| `/storage/<ostemplate storage>` | `Datastore.Audit` | LXC create from a `vztmpl` (sufficed on the lab) |
| `/sdn/zones/<zone>/<bridge>` | `SDN.Use` | attach the NIC |
| `/nodes/<node>` | `Sys.Audit` (optional) | node memory and capacity checks only |

Not needed: `Sys.Modify` (own tasks can be stopped), `VM.Console`, `VM.Migrate`, `VM.Backup`, `VM.Snapshot`. The lab token also held these; that they are not needed is read in the schema, not tested by removing them **[docs]**.

### Q2. TLS, SSH, keys, IPs

**TLS.** The node's default certificate is signed by the cluster CA and lists 127.0.0.1, ::1, `localhost`, one older node address and the host names, but not the address agents dial **[exp]** (`openssl s_client`). `tls-probe.mjs` rebuilt that case locally (CA plus a leaf naming only `pve2`, served on 127.0.0.1) on Node 22.19.0 and 26.13.0, same results on both **[exp]**:

| Client | Result |
|---|---|
| `fetch`, default trust | `UNABLE_TO_VERIFY_LEAF_SIGNATURE` |
| `https.request({ ca })` | `ERR_TLS_CERT_ALTNAME_INVALID` (address not in SAN) |
| `https.request({ ca, servername: "pve2" })` | 401 (works) |
| `https.request({ ca, checkServerIdentity: (h, c) => tls.checkServerIdentity("pve2", c) })` | works |
| `ca` set to the leaf itself | fails (`UNABLE_TO_VERIFY_LEAF_SIGNATURE`) |
| `tls.connect({ rejectUnauthorized: false })`, compare `getPeerX509Certificate().fingerprint256`, then `https.request({ createConnection })` | works; the token header is sent only after the pin matched |
| `tls.setDefaultCACertificates([...default, ca])` then `fetch` | CA accepted, still `ERR_TLS_CERT_ALTNAME_INVALID`; `fetch` has no `servername` |

`node:https` is the clean choice: no runtime dependency, works on both versions, takes a CA file plus a TLS name or a SHA-256 fingerprint pin. `fetch` would need `undici`'s dispatcher, which Node does not expose without the package **[inf]**.

**SSH reachability.** Lab guests are reachable only through the management LXC; `ssh -J` worked for every call. New connection through the jump 382 to 394 ms (the jump alone 219 to 227 ms), a command over a kept ControlMaster 9 ms; Agent37 EU: 739 to 922 ms and 99 to 141 ms **[exp]** (`results/rtt.txt`). DHCP gave each guest the same address after shutdown/start and stop/start (4 cycles VM, 2 LXC), because the MAC is fixed in the config **[exp]**; IPs are reused after a guest is destroyed (lab `AGENTS.md`) **[docs]**. Host keys: a VM clone gets new ones from cloud-init; an LXC clone keeps the template's. Two clones of one LXC template (linked and full) showed the same ED25519 host key `SHA256:AwCq...` as their template, with different `machine-id`s **[exp]**. A per-machine `known_hosts` with `StrictHostKeyChecking=accept-new`, deleted with the machine, handles reused addresses; for LXC it cannot tell clones apart, so it proves only "a clone of that template" **[inf]**.

**Key injection (critical).** QEMU: `sshkeys` (URL-encoded) and `ciuser` on the clone's config, applied by cloud-init on first boot; worked on every VM clone **[exp]**. LXC: the clone call has no key parameter, `PUT /lxc/{id}/config` rejects `ssh-public-keys`, and the clone carries the template's `/root/.ssh/authorized_keys` (the `# --- BEGIN PVE ---` block written at the template's create) **[exp][docs]**. The lab's `docs/host.md` says the same ("Proxmox cannot set keys on an LXC clone") and works around it with a bootstrap key baked into every LXC template that `bin/new-lxc` replaces over SSH **[src]**. With the API alone, an LXC provider has two ways: (a) bake Squeal's public key into the LXC template, which every clone then trusts, or (b) skip cloning and create each LXC from an OS template with `ssh-public-keys`, 2.9 s plus a full bootstrap **[exp]**. LXC has no cloud-init and no guest agent `exec` **[docs]**.

**IP discovery** **[exp]**: LXC `GET /lxc/{id}/interfaces` answers `[{name, hwaddr, inet: "a.b.c.d/24", inet6}]` 0.03 to 1.1 s after `start`. QEMU `GET /qemu/{id}/agent/network-get-interfaces` answers `{result: [{name, "ip-addresses": [{ip-address-type, ip-address, prefix}]}]}`, and HTTP 500 `QEMU guest agent is not running` until the agent is up: 8.9 to 10.7 s after start on templates with the agent, 50 s on the lab base template, which installs it on first boot. Filter: drop `lo`, 127.0.0.0/8, ::1, link-local `fe80::/10`, and bridge names (`docker0`, `br-*`, `veth*`); prefer IPv4 on the configured NIC (`net0`'s name). A user-supplied CIDR filter is what the lab's client does (`startswith(subnet)`) **[src]**.

### Q3. Experiment A: lifecycle timings

Templates on the lab: VM `squeal-e2e` (Node 24.22.3, pnpm, Squeal 0.1.627 checkout with dependencies), VM `squeal-real-cli`, the base VM template (Ubuntu 24.04 cloud image: `curl`, `xz`, `git`, guest agent installed at first boot), and the LXC OS template `ubuntu-24.04-standard` (no `curl`, no `git`, no `ca-certificates`). Both lack `libatomic1`, which Node 26 needs ("error while loading shared libraries: libatomic.so.1"), and Node 26's tarball has no `corepack`, so pnpm came from `npm install -g pnpm@12.15.0` **[exp]**.

| Step | LXC (4 cores, 8 GiB, from OS template) | VM (4 cores, 8 GiB, full clone of base) |
|---|---|---|
| Create or clone | 2.9 s (create) | 13.7 s (full); linked 1.5 s |
| Start task | 1.5 to 1.8 s | 1.0 to 1.3 s |
| Start to IP | 0.03 to 1.1 s | 50 s first boot; 8.9 to 10.7 s after |
| IP to SSH answer | 0.5 to 0.6 s | 0.45 to 1.1 s |
| `apt-get` missing tools | 6.2 s (`curl git`), 2.1 s (`libatomic1`) | 2.8 s (`libatomic1`) |
| Node 26.13.0 / pnpm | 3.6 / 1.3 s | 2.4 / 1.4 s |
| 170 MB bundle upload / `git clone` (343 tags) / `pnpm install` | 3.0 / 19.9 / 6.1 s | 3.0 / 16.7 / 3.7 s |
| Bootstrap total | about 42 s | about 30 s |

A linked clone of `squeal-e2e` reached SSH 13 s after `start` (IP at 10.7 s); clone to SSH about 15 s **[exp]**.

Sleep and wake **[exp]**:

| Transition | Sleep | Host RAM freed | Wake to SSH | State kept |
|---|---|---|---|---|
| VM `suspend todisk=0` / `resume` | 0.28 s | none (QEMU still resident) | 0.28 s + 0.46 s | yes; uptime advanced 1 s over 20 s |
| VM `suspend todisk=1` / `start`, idle guest (1.7 GiB resident) | 4.9 s | 2.3 GiB | 3.1 s + 0.45 s | yes |
| same, warm runner host (4.5 GiB resident) | 10.0 s | 5.25 GiB | 3.9 s | runner host pid and the held SSH session survived; next edits 0.68 to 0.72 s |
| VM `shutdown` / `start` | 4.4 s | 2.2 GiB | 1.0 + 9.4 + 0.87 s = 16.0 s total | no (reboot) |
| VM `stop` / `start` | 0.28 s | about 0.7 GiB at that point | 12.9 s total | no |
| LXC `suspend` | fails: `lxc-checkpoint ... failed: exit code 1` (CRIU), container keeps running | | | |
| LXC `shutdown` / `start` | 2.1 s | 0.56 GiB with a warm runner host (container 652 MiB) | 5.8 s total | no; the held SSH session ended (EOF) |
| LXC `stop` / `start` | 1.3 s | | 4.5 s total | no |

Hibernation writes a `vm-<id>-state-suspend-<date>` volume on the VM's storage and removes it on resume ("Resumed VM, removing state"). After a VM `stop` with an SSH session held, the next request hung with no error for the 46 s observed: no TCP reset comes back from a powered-off guest, so a lane needs `ServerAliveInterval` or a request timeout **[exp]**. Once, a `stop` issued about 1 s after a guest-agent IP poll waited 10 s on the config lock and failed (`can't lock file '/var/lock/qemu-server/lock-115.conf' - got timeout`); the start that followed found the VM running; a later `stop` took 0.28 s **[exp]**. Cause not determined.

### Q4. Experiment B: workloads

Same probes as 026. The two suites ran one after the other; the VM 115 power checks ran during the LXC suite and the LXC template clones during the VM's 50-file slice. The over-SSH rows ran with no other workload in the pool **[exp]**:

| | LXC (root) | VM (`ubuntu`) | Agent37 EU vm | boat.dev 9950X |
|---|---|---|---|---|
| `dsync`, ms per 4 KiB write, home (start, end) | 0.89, 0.86 | 1.06, 1.08 | 0.37, 0.24 | 1.1 |
| 10 `test/capacity` files, 2 runs | 2.5, 2.5 s; 72/72 | 2.4, 2.4 s; 72/72 | 1.7, 1.7 s | 1.9, 2.0 s |
| 3 Git files | 7.2 s; 27/27 | 5.2 s; 27/27 | 4.6 s | 6.5 s |
| 50 `test/scheduler` files, 4 workers | 158 s; 197/197 | 153 s; 197/197 | 189 s | |
| Edit to verdict on the guest, 1 / 10 / source file | 0.59 / 1.85 / 0.61 s | 0.70 / 1.83 / 0.71 s | 0.33 / 1.20 / 0.41 s | |
| Over SSH via the jump, coverage off | **0.73 / 1.91** / 0.63 s | **0.71 / 1.83** / 0.72 s | 0.61 / 1.50 / 0.71 s | 1.12 / 2.9 to 3.2 s |
| Over SSH, coverage on | 0.68 / 2.04 / 0.67 s | 0.74 / 1.98 / 0.76 s | 0.70 / 1.67 / 0.71 s | |
| node:test, 1 file, over SSH | 0.12 s | 0.11 s | 0.21 s | 0.19 to 0.23 s |
| First `affected` (cold host) | 7.5 s | 7.8 s | 7.7 s | 6.7 to 9.7 s |
| SHA-256, 1 thread / 4 threads per 5 s | 2,019 / 39,500 MB | 543 / 10,800 MB (`x86-64-v3`); 2,056 / 40,200 MB (`cpu=host`) | 1,796 / 34,000 MB | |

Medians of 5 (1 file), 3 (10 files), 2 (source), 4 (node:test). All runs passed. The base template's CPU model `x86-64-v3` does not expose `sha_ni`; with `cpu=host` the guest saw it, SHA-256 got 3.8 times faster, and edit to verdict stayed the same (0.68 / 1.84 s) **[exp]**. The Proxmox guests' per-file Vitest time on the guest (430 to 600 ms for 16 tests) is about 0.25 s slower than Agent37's, so the gap is the host, not the jump: SSH adds 9 ms per call **[exp][inf]**.

**Root.** `test/cli/remove.test.ts` and `stop-lock.test.ts` failed 3 of 22 in the LXC as root (`ENOENT ... chmod`, `expected { state: 'held' }` to be `unchecked`), the same 3 as on `agent37-ubuntu` (026 `status.md`, 2026-11-25), and passed 22 of 22 in the VM as `ubuntu` **[exp]**. An LXC is root unless its template adds a user **[docs]** (lab `AGENTS.md`).

**Capabilities** (`caps.sh`, `compat.mjs`) **[exp]**: in both, `nice` read back 10, a process-group kill ended the grandchild, SQLite WAL across two processes had 0 read errors (FULL commit 0.88 to 1.07 ms), `fs.watch` saw own writes in 0 to 0.2 ms, `realpath` resolved a two-link chain. Docker (`apt-get install docker.io` 6.0 to 6.6 s) ran `hello-world` and pulled `alpine` in both, including the unprivileged LXC with `nesting=1`. The LXC has no `/dev/fuse`, user namespaces work, and it sees the host's `/dev/shm` size (32 GiB) and inotify limits (4,194,304 watches). The VM has `/dev/fuse`, a 3.9 GiB `/dev/shm`, 61,656 watches, and Ubuntu 24.04's `apparmor_restrict_unprivileged_userns=1`, which makes an unprivileged `unshare --user` fail. Headless Chromium: Playwright 1.57.0's installer hung after its download in both guests (left only 2 files); Chrome for Testing's `chrome-headless-shell` 158.0.8127.88 downloaded and unpacked in 5.8 s and rendered a page with `--no-sandbox` in 0.15 to 0.17 s in both. With the sandbox it refused in both: "Running as root without --no-sandbox is not supported" (LXC) and "No usable sandbox!" from the AppArmor rule above (VM).

### Q5. Recommended `providerConfig` and defaults

**[inf]** from Q1 to Q4 and the shape of `providers/agent37/config.ts` (`AGENT37_DEFAULTS`):

```jsonc
{
  "provider": "proxmox",
  "providerConfig": {
    "apiUrl": "https://pve.example:8006",      // required
    "node": "pve1",                             // required; the clone target
    "tokenId": "squeal@pve!runner",             // required, not secret
    "tokenSecretEnv": "PROXMOX_TOKEN_SECRET",   // a variable name, never the value
    "tls": { "caFile": "~/.config/squeal/pve-root-ca.pem", "serverName": "pve1" },
                                                // or { "fingerprint": "AB:CD:..." }, or { "insecure": true }
    "guestType": "qemu",                        // "qemu" | "lxc"
    "template": 9000,                           // VMID or template name
    "clone": "linked",                          // "linked" | "full"
    "pool": "squeal",                           // required: the token's scope
    "storage": null,                            // full clones only
    "cores": 4, "memoryMb": 8192, "diskGb": null,
    "sshUser": null,                            // default "ubuntu"-style ciuser for qemu, "root" for lxc
    "sshKeyPath": null,                         // qemu: injected by cloud-init; lxc: its .pub must be in the template
    "sshJumpHost": null,                        // ProxyJump, e.g. "user@bastion"
    "ipFilter": null,                           // CIDR; default: first IPv4 on net0, not lo/link-local/bridges
    "sleep": "hibernate",                       // qemu: "hibernate" | "pause" | "stop"; lxc: "stop" only
    "bootstrap": "git-bundle"
  }
}
```

Defaults: `guestType: "qemu"` (key injection, hibernation, a non-root user); `clone: "linked"` (1.0 to 1.8 s against 5 to 18 s); VM sleep `hibernate` (frees RAM, keeps the warm host, 3.9 s wake), `pause` only when RAM is plentiful (0.3 s each way, frees nothing); LXC sleep `stop` (no suspend). Ownership: a `description` line written in the clone call (`squeal: <repositoryKey> <machine id>`), then `tags` `squeal` and `squeal-<short id>`; sweeps match the description. `diskCheck` default `warn`, not `refuse`: one host's storage, so a replacement clone lands on the same disk **[inf]**. Retries: `nextid` plus jitter on `already exists`, `can't lock file`, `is locked`; one clone at a time per LXC template. Abort: keep the UPID, `DELETE` it on exit, then destroy by description match. Destroy: `stop` then `DELETE ?purge=1`, never `destroy-unreferenced-disks` by default. TLS: `node:https` with `ca` plus `servername`, or a fingerprint pin. SSH: per-machine `known_hosts`, `accept-new`, `ServerAliveInterval` so a stopped guest fails fast, re-read the IP on every wake.

## Open questions for the human

1. LXC key injection: bake Squeal's public key into the user's LXC template (every clone trusts it, every clone shares the template's host keys), or create each LXC from an OS template (2.9 s, then a full 42 s bootstrap)? Or support QEMU only first?
2. Should the provider set `cpu=host` on its clones? It brought SHA-NI (3.8 times faster hashing) but no Vitest change here, and it ties the VM to the host CPU.
3. Is `hibernate` the default sleep for VMs, given it writes a RAM-sized state volume to the guest storage each time?
4. Is a token with `VM.Allocate` on one pool acceptable on each developer machine? It can destroy every guest in that pool.

Not determined: the `full=0` error on a storage without linked clones (read in source only); whether DHCP keeps the address after a long stop (lease expiry); the cause of the one 10 s config-lock timeout; RAM freed by an LXC stop beyond its own resident memory; behaviour on a multi-node cluster (`target`, shared storage).

## Sources

- Experiments: `probes/proxmox-api-and-live/` (`pve.py`, `px.sh`, `ssh.sh`, `cycle.sh`, `bootstrap.sh`, `suite.sh`, `hold.mjs`, `drive-ssh.sh`, `rtt.sh`, `caps.sh`, `tls-probe.mjs`, `results/`), with 026's `boat-sandboxes/{dsync.sh,run-tests.sh,setup-node.sh}` and `agent37-sandboxes/{driver.mjs,compat.mjs,cpu.mjs,nt-fixture.sh}` unchanged.
- Proxmox VE API schema 9.2.2, the lab host's `/pve-docs/api-viewer/apidoc.js`, and https://pve.proxmox.com/pve-docs/api-viewer/apidoc.js, fetched 2026-11-30.
- Proxmox VE docs 9.3.1, fetched 2026-11-30: https://pve.proxmox.com/pve-docs/chapter-qm.html (Linked Clone), chapter-pct.html, chapter-pvesm.html (storage feature tables), chapter-pveum.html (privileges).
- Source, git.proxmox.com `HEAD` on 2026-11-30: `qemu-server` `src/PVE/API2/Qemu.pm` (`clone_vm`), `pve-container` `src/PVE/API2/LXC.pm` (`clone_vm`).
- Lab: `/root/pve2-lab` at `ff1ff51` on the management LXC: `AGENTS.md`, `docs/host.md`, `bin/*`, `lib/guests.py`, `lib/pve2api.py`, `lib/prepare-template.sh`, `projects/squeal/README.md`.
- Earlier: `../../026-tiered-and-cloud-execution/research/agent37-sandboxes.md`, `boat-sandboxes.md`; this repository at `dc50298b3` (`src/core/runner-host/remote/settings.ts` `diskCheckDefaults`, `providers/agent37/config.ts`).
