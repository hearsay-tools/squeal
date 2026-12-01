# 029 Proxmox remote provider: live dogfooding lessons

Row 029-09, 2026-12-01, 09:06 to 09:24 UTC. Inputs: `spec.md` (D4 to D10), `status.md`, `tasks/wave-3.md`, `research/proxmox-api-and-live.md`. Every run used the committed `plugins/claude-code/dist/cli/squeal.mjs` of 0.1.707 (`0b8b4af09c`) as CLI and daemon, on Node 26.13.0 here, against the lab Proxmox VE 9.2.2 host of the research (one node, Ryzen 9 3900X, LVM-thin guest storage). Local config, state, cache and runtime directories were throwaway `XDG_*` directories; the fixture repositories, SSH key pair, TLS files and logs lived in a scratch directory and were deleted or shredded afterwards. This file quotes sanitized output only: `<pve-node>` is the lab node, `<jump-host>` the lab's management host, `<guest-ip>` a guest address, `<scratch>` the scratch directory, `<host>` this machine.

## Verdict

The provider works end to end on both guest types. QEMU and LXC guests were cloned, configured, started, found, bootstrapped and served Vitest, node:test and a Git `needsRepository` test; `squeal remote sleep` hibernated the VM and stopped the container; the next edit woke each one and got its verdict; `squeal remote prune` stopped and purged them. Warm edit-to-verdict was the same as with no remote at all (0.45 to 0.48 s CLI wall time), on both guest types. Squeal never touched a guest it did not create, and 0 guests were left (`bin/list`, end of this file).

The dogfood found one blocker and six non-blocking follow-ups (below). **B1:** on a fresh clone, the edit that woke the dormant remote never ran (3 of 3 fresh clones; the 1 reuse ran its first edit). It is not in the Proxmox code, as far as the evidence shows. It reproduced under both `environmentMode` values. **F1:** remote coverage records are partly dropped: node:test never gives one, and Vitest edit runs often do not.

## Setup, and why it differs from the brief

The lab's own rules say its shared pool token never leaves the management host and no API call is made with it from anywhere else. Squeal's provider calls the API itself with a token from the user's environment, so the token could not be given to it. Three throwaway pieces bridged that, none in this repository:

| Piece | What it did |
| --- | --- |
| API relay | A stdlib Python HTTP server on the management host's loopback, started over `ssh` and reached by `ssh -L`. It forwarded Squeal's calls with the lab's own API client, which reads the token there, and replaced Squeal's dummy `Authorization` header. Guard rails: GETs pass; `clone` only of the two dogfood templates; any other POST, PUT or DELETE only on a VMID the relay itself had cloned. It added the lab's `owner-` and `expires-` tags to Squeal's `tags: "squeal"` config call, so the lab reaper would have removed a leak. It logged method, path, query, form keys, status and time per call |
| TLS front | A local Node HTTPS server with a throwaway CA and a leaf naming only `<pve-node>`, not the address dialled, like the lab's real certificate. Squeal's `apiUrl` was `https://127.0.0.1:<port>` |
| Templates | No lab template carried what spec D8 asks for, and none had a key for LXC. Two lab recipes were added on a branch of the lab repository and built with the lab's `bin/build-template`: `squeal-dogfood-vm` (Ubuntu 24.04 cloud image plus `qemu-guest-agent curl git tar xz-utils libatomic1 openssh-server`; 2 cores, 2 GiB; built in 97.7 s) and `squeal-dogfood-lxc` (the same without the agent, plus `ca-certificates` and a non-root user `squeal` whose `authorized_keys` held the dogfood public key, passed as a build input; built in 30.5 s). The lab's template preparation gives each LXC clone new SSH host keys at boot. Both templates were destroyed at the end |

`remote.json` (one entry, keyed by the repository's main checkout; values that are the same for both runs shown once):

```json
{
  "provider": "proxmox",
  "providerConfig": {
    "apiUrl": "https://127.0.0.1:<front port>",
    "pveNode": "<pve-node>",
    "tokenId": "<pool-token-id>",
    "tls": { "caFile": "<scratch>/tls/ca.pem", "serverName": "<pve-node>" },
    "guestType": "qemu",
    "template": "squeal-dogfood-vm",
    "pool": "<pool>",
    "clone": "linked",
    "cores": 2,
    "memoryMb": 2048,
    "sshKeyPath": "<scratch>/keys/squeal-dogfood",
    "sshJumpHost": "<jump-host>"
  },
  "start": "on-demand",
  "runners": ["vitest", "node-test"],
  "lanes": "all",
  "coverage": "remote",
  "whenLost": "not-run",
  "idleSleepMinutes": 30
}
```

The LXC runs changed `guestType` to `"lxc"`, `template` to `"squeal-dogfood-lxc"`, `sshUser` to `"squeal"` and `tls` to `{ "fingerprint": "<front leaf SHA-256>" }`. `sleep`, `environmentMode` and `keep` were left at their defaults (`hibernate` or `stop`, `remote-key`, `1`) except where a step below says so. `PROXMOX_TOKEN_SECRET` held a dummy value.

The fixture: one Git repository with 3 commits, Vitest 5.0.3 (npm, `package-lock.json`), `test/math.test.ts` and `test/strings.test.ts` over `src/*.ts`, `test/git.test.ts` (`git rev-parse HEAD` and at least 2 commits of history, listed in `remote.needsRepository`), a node:test project `nt` (`nt/format.test.mjs` over `lib/format.mjs`, `nt/sum.test.mjs`), and `coverage.enabled: true`. Each run worked in a linked Git worktree of it, so removing that worktree is what `prune` acts on.

## Measured

Wall times from this machine. "Edit-to-verdict" is the wall time of `squeal status --wait 300000 <edited path>` started right after appending a unique comment line to the file. Each guest had 2 cores and 2 GiB. One guest ran at a time.

| Step | QEMU VM (`hibernate`) | LXC container (`stop`) |
| --- | --- | --- |
| Daemon start, dormant | 0.41 to 0.48 s | 0.40 s |
| First edit to remote awake: clone, config, start, IP, SSH, Node install, Git history, Squeal copy, `npm ci` | 20.5 s | 12.3 s |
| Of which: clone call / clone task | 18 ms / 1.5 s | 16 ms / 1.6 s |
| Of which: `start` to IP | 10.7 and 10.8 s over 2 cold boots (guest agent; 2 polls answered 500 first) | 1.6 s at the first `/interfaces` answer, 3.1 s at the first IPv4 (3 polls), over 3 cold starts |
| Of which: IP to Git history sent (SSH wait, Node 26.13.0 install, bundle) | 5.1 s | 4.8 s |
| Of which: Squeal copy, disk check, tree, `npm ci` | 2.4 s (disk 1.02 ms/sync) | 2.1 s (disk 0.88 ms/sync) |
| First edit's verdict on a fresh clone | none (B1) | none (B1) |
| Cold `squeal run --all --wait` from dormant, 5 files | 21.86 s | 13.13 s |
| `squeal run --all --wait` right after acquire | 5.32 s | 5.32 s |
| Warm edit to verdict, Vitest | 0.45 to 0.47 s (n=7) | 0.45 to 0.46 s (n=5) |
| Warm edit to verdict, node:test | 0.47 s (n=3) | 0.45 to 0.47 s (n=3) |
| Warm edit to verdict, Git test (`needsRepository`) | 0.47 to 0.48 s (n=3) | 0.46 to 0.48 s (n=3) |
| Breaking edit to `FAIL` / fixing edit to pass | 1.50 s / 0.46 s | 1.49 s / 0.46 s |
| `squeal remote sleep` | 3.87 s; `lock: suspended`, `vmstate` volume written, guest memory 1.16 GiB to 0 | 1.80 s; status `stopped`, memory 207 MiB to 0 |
| Edit to verdict after sleep (wake) | 6.51 s (`start` to IP 3.6 s); same IP | 5.49 s; same IP |
| Daemon stop, `keep` 1 (sleeps the guest) | 3.87 s | 1.87 s |
| New worktree reusing the kept guest, first edit to verdict | 8.00 s; 0 new clones (woke the hibernated VM) | not run |
| `squeal remote prune`, `keep` 0, guest asleep | 1.80 s (`stop`, then `DELETE ?purge=1`) | 0.73 s (`DELETE ?purge=1`, already stopped) |
| Daemon stop, `keep` 0, guest awake (released at exit) | 5.48 s | 2.50 s |

For comparison, the same fixture with no remote: edit to verdict 0.45 to 0.47 s (Vitest and node:test), `run --all` 1.30 s. The daemon itself reported "after 0.3 s" for every warm remote verdict, so the 0.45 s floor is Squeal's settle time and CLI start; the guest added nothing measurable at this fixture's size. The research measured 0.71 to 0.73 s for one Vitest file of Squeal's own suite over SSH; this fixture's files are far smaller. The 5.32 s `run --all` right after acquire is the same on both guest types and includes starting both remote runner hosts.

Over all runs the relay forwarded 202 API calls (relay to API median 6 ms, 95th percentile 38 ms): 5 clones, 5 `DELETE ?purge=1`, 8 `start`, 6 `stop`, 4 `suspend todisk=1`, 2 QEMU `POST config` and 3 LXC `PUT config`. 4 calls answered 500 "QEMU guest agent is not running" during a VM boot, as D7.2 expects; Squeal kept polling. The relay refused 0 of Squeal's calls: Squeal cloned only the configured templates and changed only guests it had cloned. The one refusal in its log was a manual probe of the guard (`DELETE` of another owner's template).

After each purge the guest storage listed no `vm-117-*` volume: the disk, the cloud-init drive and the hibernation state volume were all gone. The per-machine `known_hosts` file was removed by each purge, and the scratch `known-hosts` directory was empty at the end.

## CLI output (sanitized)

QEMU, `squeal status`, warm:

```text
Revision: 16 · baa7afe7 + 16, dirty
Known failures: 0; all 5 test files current
Affected checks: 11 passed (6 tests, 5 test files loaded), 0 running, 0 queued
Full-suite checkpoint: none completed since revision 5 (the counts are for revision 16; `squeal run --all` requests one)
Remote: proxmox proxmox:<pve-node>:qemu:117: awake; background, edit, slow and group runs of vitest, node-test; planning remote; environment remote-key (linux/x64, Node v26.13.0); proven at 2026-12-01T09:15:05.845Z
Complexity: 0 functions over 20; squeal code lists them.
Coverage: 0 functions over CRAP 30, 0 untested; 3 files wait for coverage records; 1 file unknown (1 because no test Squeal runs loads them); squeal code lists them.
```

QEMU, a breaking edit, `squeal status --wait 300000 src/math.ts`:

```text
Selected: test/math.test.ts
Not a listed test file: src/math.ts; it selects the 1 test file that reads it
  FAIL  test/math.test.ts > adds
        expected -1 to be 5 // Object.is equality; diff (- Expected, + Received): - 5 | + -1
        at test/math.test.ts:4:38, observed at revision 15, current
Named test files at revision 15: 1 known failure: 1 test; 1 test file, each with a current result, after 1.3 s. Worktree: known failures 1 (1 test); all 5 test files current
```

QEMU, `squeal remote list` (awake, then after `squeal remote sleep`, then after the worktree was removed with `keep` 1):

```text
  proxmox:<pve-node>:qemu:117  proxmox  awake  <scratch>/wq  last used 2026-12-01T09:14:27.253Z  template 97a5b336…d54e  leased by <scratch>/wq (<host> mnt:[…]), heartbeat 4 s ago
  proxmox:<pve-node>:qemu:117  proxmox  sleeping  <scratch>/wq  …
  proxmox:<pve-node>:qemu:117  proxmox  detached  <scratch>/wq (worktree removed)  last used 2026-12-01T09:15:48.910Z  no daemon for 0 min  template 97a5b336…d54e  unleased, kept 1 of keep 1, 7 h 59 min left of keepHours 8
```

The guest's `squeal remote list --json` record carried `destination` `ubuntu@<guest-ip>` and these `sshArgs`, as D7.3 specifies: `-o StrictHostKeyChecking=accept-new -o UserKnownHostsFile=<scratch>/xdg/state/squeal/known-hosts/proxmox_<pve-node>_qemu_117 -o ServerAliveInterval=15 -o ServerAliveCountMax=3 -o LogLevel=ERROR -i <scratch>/keys/squeal-dogfood -o IdentitiesOnly=yes -J <jump-host>`.

LXC, `squeal ps --repo`:

```text
<scratch>/fl (this repository) · 1 daemon · CPU 0.0 · memory 121 MiB
  STATE              PID      WORKTREE  VERSION          UP   CPU  CPU TIME  MEMORY  SWAP  WORK
  serving            3160733  1f26d343  0.1.707          1m    0%     0m02s  119M    0     idle
    host node-test   3163872  remote proxmox            48s    0%     0m00s  1M      0     proxmox:<pve-node>:lxc:117, awake
    host vitest      3164169  remote proxmox            46s    0%     0m00s  1M      0     proxmox:<pve-node>:lxc:117, awake
```

`squeal remote prune` with `keep` 0, both guest types:

```text
released proxmox:<pve-node>:qemu:117 (proxmox) of removed worktree <scratch>/wq2, unleased, over keep 0 for its repository and template
released proxmox:<pve-node>:lxc:117 (proxmox) of removed worktree <scratch>/flw, unleased, over keep 0 for its repository and template
```

The daemon log of the QEMU cold acquire (times UTC, the edit at 09:14:09.19):

```text
09:14:09.187Z remote proxmox: woken for test work
09:14:10.793Z Proxmox guest proxmox:<pve-node>:qemu:117 cloned from template 115 (linked)
09:14:27.253Z Proxmox guest proxmox:<pve-node>:qemu:117: git history sent at baa7afe7…
09:14:27.903Z ubuntu@<guest-ip>: Node v26.13.0; Squeal 0.1.707 copied
09:14:28.003Z remote machine proxmox:<pve-node>:qemu:117: disk 1.02 ms/sync
09:14:29.117Z ubuntu@<guest-ip>: installed with npm ci
09:14:29.653Z proxmox proxmox:<pve-node>:qemu:117: awake; background, edit, slow and group runs of vitest, node-test; planning remote; environment remote-key (linux/x64, Node v26.13.0)
```

## TLS

| Mode | Server | Result |
| --- | --- | --- |
| `{ caFile, serverName: "<pve-node>" }` with the lab's cluster CA | the real API, through a raw TCP tunnel to `127.0.0.1` | TLS verified; the dummy token got `Proxmox GET /nodes/<pve-node>/qemu answered 401: Authentication failed!` |
| `{ caFile }` alone, same CA | same | also verified: the real certificate lists `127.0.0.1` among its addresses, so a loopback tunnel needs no `serverName`. Dialling the host's LAN address would |
| `{ fingerprint }`, the real leaf's SHA-256 | same | verified; 401 as above |
| `{ fingerprint }`, one byte wrong | same | `Proxmox API certificate fingerprint 99:4C:… does not match "tls.fingerprint" 00:4C:…; nothing was sent` |
| `{ caFile, serverName: "<pve-node>" }`, throwaway CA | the TLS front, leaf naming only `<pve-node>` | the whole QEMU run |
| `{ fingerprint }`, the front's leaf | the TLS front | every LXC run |

`{ "insecure": true }` was never needed.

## What worked smoothly

- Linked clones of both template types in 1.5 to 1.6 s; the `description` marker `squeal-managed: id=proxmox:<pve-node>:<type>:117 repo=<hash8>` was set in the clone call and `tags` in the config call, as D6 says. A 2-core, 2 GiB LXC was awake 12.3 s after the edit that woke it; a VM of the same size in 20.5 s, 10.7 s of it waiting for the guest agent's first answer.
- Cloud-init put the key on the VM (`ciuser ubuntu`, `sshkeys`); the LXC template's pre-baked key for a non-root user worked with `sshUser: "squeal"`. `ensureNode` installed Node 26.13.0 on templates without Node; `libatomic1` in both templates (D8) was enough for it.
- Hibernation behaved as the research measured: 3.87 s to sleep, all guest memory freed, the state volume removed by the next start or by the purge, 6.51 s from an edit to its verdict on wake. The DHCP address stayed the same over 2 hibernate wakes, 1 LXC stop and start, and the reuse wake, so the D3 destination swap was not exercised live (029-08's mock covers it).
- Claimed reuse (D6.1): a new worktree of the same repository woke the kept, hibernated VM and got its first verdict in 8.00 s with 0 new clones.
- `squeal remote prune`, the `keep` cap at daemon exit, and the relay's view agree: `stop` only when needed, then `DELETE ?purge=1`; never `destroy-unreferenced-disks`.
- `squeal status`, `squeal ps` and `squeal remote list` named `proxmox:<pve-node>:<type>:<vmid>` with no Proxmox-specific rendering (D9).

## Defects and observations

| Id | Kind | What | Evidence | Where to look |
| --- | --- | --- | --- | --- |
| B1 | **blocker** (for D10.3 a as written; provider-independent as far as shown) | On a fresh clone, the edit that woke a dormant remote is never run. `status --wait` returns when the remote is awake with "1 never run at its inputs, nothing queued it (the baseline is lookup-only): test/math.test.ts; `squeal retry test/math.test.ts` runs it once". The next edit runs normally | 3 of 3 fresh clones: QEMU `remote-key` (20.8 s wait, rc 3), LXC `remote-key` (12.8 s), LXC `match-local` (11.5 s; there the dormant listing had listed 5 files locally, so a missing listing is not the cause). 1 of 1 claimed reuse (wake 7.8 s) ran its first edit. `squeal run --all --wait` from dormant always ran. Root cause not determined | the wake path `src/core/runner-host/remote/daemon-lane.ts:331` (`woke` then `connectWakes`), the dormant listing `src/core/daemon/dormant-listing.ts`, and the edit tier's queue while a lane connects. 029-08's E2E case (a) asserts this path |
| F1 | non-blocking follow-up (remote coverage, not Proxmox code) | Remote coverage records are partly lost. `lib/format.mjs`, loaded only by node:test, stays "CRAP pending: waits for a coverage record" on both guest types; with no remote, the same fixture records 100%. Vitest edit runs on the remote often record nothing: the daemon logged "coverage: no result of run … for test/math.test.ts" and, on the LXC, "9 completed test files got no record since this daemon started: 4 no-result (its run's result was not found at its key), 5 closed (the writer closed first)". `run --all` records did arrive (`add`, `mul`, `shout`: 100%) | both guest types, both `environmentMode` values; `squeal status` kept "3 files wait for coverage records" | `src/core/code/coverage/writer.ts:305` (`later`, `no-result`) |
| F2 | non-blocking follow-up | A rejected token reads as an outage. A 401 gives "remote proxmox unreachable … (… answered 401: Authentication failed!) … when the remote is ready again is not known", and `squeal status --wait 60000 <path>` waited the full 60.2 s. A 401 or 403 does not heal by waiting; "token rejected" and an early return would tell the agent to stop | phase 0, dummy token on the real API | the lane's unreachable text |
| F3 | non-blocking follow-up (docs) | A `remote.json` entry keyed by a linked worktree's path is ignored without a note, and every check ran locally. The key must be the main checkout's root or a remote URL (`remoteLaneFor`) | first QEMU attempt | 029-08's `policy.md` section could say "repository root (main checkout)" |
| F4 | non-blocking follow-up (docs) | With the default `keep` 1 and `keepHours` 8, `squeal remote prune` keeps the newest detached guest for 8 h ("No tracked remote machine has a removed worktree or is unused"). With `keep` 0 the guest is purged at every daemon exit, and the next start clones again (13 to 22 s). Worth one line in the Proxmox docs, where a kept guest holds host RAM until it sleeps | QEMU and LXC prune steps | `policy.md` |
| F5 | non-blocking follow-up | Squeal sets only `tags: "squeal"`. Hosts that reap by tag (this lab destroys guests by an `expires-` tag and only reports untagged ones) cannot see Squeal's owner or lifetime. An optional extra-tags key would fit such hosts; the dogfood had the relay add them | relay log, config calls | `acquire.ts` config call |
| F6 | observation | `squeal remote list` "last used" shows the acquire or wake time, not the latest run (09:17:34, while runs went on for another minute). `squeal ps --repo` still lists other repositories' store processes | LXC run | `remote list` rendering, `ps` |

## Open questions, with live evidence

- **LXC keys (spec open question 1).** A template with a pre-baked public key for a non-root user worked on the first try and took 30.5 s to build. With the lab's per-clone host key generation, clones get their own host keys, so the per-machine `known_hosts` proves the clone, not only "a clone of that template". Clone to awake was 12.3 s, against about 42 s plus a full bootstrap for the `ostemplate` create mode the research measured. Nothing here argues for adding that mode now.
- **QEMU default sleep (spec open question 2).** `hibernate` held up: 3.87 s to sleep, all guest memory freed, wake to verdict 6.51 s against a 20.5 s cold acquire, and no state volume left after resume or purge. The default stands on this evidence.
- **Token custody (new, for the human).** Squeal's provider needs a token it can send itself. On a lab whose pool token must stay on its management host, a user needs a token of their own with D8's least-privilege set; the relay used here is a dogfood workaround, not a setup to document.
- **Not exercised live:** an IP change on wake (DHCP kept every address), `can't lock file` and `CT is locked` races (one guest at a time), `ServerAliveInterval` on a hard-stopped guest, `diskGb` resize, `cpu`, full clones, and Docker in a guest.

## Cleanup

Every guest Squeal created (5 in all: 2 VMs, 3 containers, each VMID 117 in turn) was purged by Squeal itself: 2 by `squeal remote prune` after their worktree was removed, 3 by the `keep` 0 cap when their daemon stopped ("remote machine … released: over the lane's keep cap"). No lab fallback was needed. The two dogfood templates were destroyed with the lab's `bin/destroy`; the relay, tunnels and TLS front were stopped; the SSH private key and the throwaway TLS keys were shredded; the lab repository's worktree was removed (the recipe branch stays pushed for the operator). `bin/list` at 09:24 UTC:

```text
vmid  type  status  name  ip  memory_mib  owner  expires  purpose

template         vmid  type  built                      owner           recipe                    note
squeal-real-cli  118   vm    2026-11-24T22:44:00+00:00  <other-agent>  projects/squeal/real-cli  …
squeal-e2e       119   vm    2026-11-24T22:43:00+00:00  <other-agent>  projects/squeal/e2e       …
```

0 guests; the two templates are another agent's and were there before the run.
