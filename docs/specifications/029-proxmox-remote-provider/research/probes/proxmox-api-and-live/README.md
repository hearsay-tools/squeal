# Probes for `proxmox-api-and-live` (throwaway)

Throwaway scripts of the 029 research topic `proxmox-api-and-live` (`../../proxmox-api-and-live.md`). Not product code, not maintained. Run on 2026-11-30 (UTC) against the lab Proxmox VE 9.2.2 host (one node, AMD Ryzen 9 3900X, 24 threads, 62.7 GiB, LVM-thin storage), reached only through its management LXC (`ssh pve2-ops`), with `PVE2_AGENT`-style ownership `squeal-research`.

Safety: every API call ran on the management LXC through the lab's own stdlib client (`lib/pve2api.py`), which reads the pool token itself; no script reads, prints or stores a token. The SSH key pair, the per-guest `known_hosts` files and the ControlMaster sockets lived under `$TMPDIR` and `/tmp/sq029`, and were deleted at the end. Every guest carried the lab's `owner-` and `expires-` tags, so the lab reaper would have removed a leak.

| File | What it does |
|---|---|
| `pve.py` | Runs on the management LXC (`python3 -` on ssh stdin). Executes a JSON list of API ops (`call` with UPID polling every 0.25 s, `nextid`, `ip` polling, `mem`, `race`, `abort`) and prints one JSON line per op with its wall time next to the API. |
| `px.sh` | Sends `pve.py` and one op list to the management LXC. |
| `ssh.sh` | ssh to a guest through the management LXC (`-J`), temporary key, per-guest `known_hosts`, kept ControlMaster. |
| `cycle.sh` | One power transition: the ops, then new ssh connections until one answers; reports a marker process and `/proc/uptime`. |
| `bootstrap.sh` | In a fresh guest: what minimal Ubuntu lacks (`apt-get`), Node 26.13.0 (`../../../../026-tiered-and-cloud-execution/research/probes/boat-sandboxes/setup-node.sh`), pnpm 12.15.0, `git clone` from a bundle of Squeal `62e4e3b56` (0.1.611, the commit 026's probes ran) and `pnpm install`. |
| `suite.sh` | The measurement set on one guest: 026's `dsync.sh`, 10 `test/capacity` files twice, the 3 Git files, the 2 `chmod` files, `driver.mjs` on the guest (coverage off and on, node:test), `compat.mjs` in the home and `/tmp`, `cpu.mjs` 30 s, a 50-file `test/scheduler` slice, `dsync.sh` again. 026's probes are copied unchanged to `/tmp`. |
| `caps.sh` | Capabilities for `remote.setup` and `requires.commands`: user namespaces, `/dev/fuse`, cgroup delegation, Docker (`docker.io`, `hello-world`), headless Chromium. |
| `tls-probe.mjs` | Local only: a private CA and a leaf that names `pve2` but not the address; each Node client way to reach it, on Node 22.19.0 and 26.13.0. |
| `hold.mjs` | 026's `driver.mjs`, holding the runner host and its ssh session between phases, for power transitions in between. |
| `drive-ssh.sh`, `rtt.sh` | `driver.mjs` from this host over one kept connection through the jump; ssh round trips. |
| `chrome.sh`, `chrome-cft.sh` | Headless Chromium after `caps.sh`: the Playwright download (its installer hung), then Chrome for Testing's headless shell. |
| `results/` | Raw output, with lab addresses, other agents' names, the token id and public keys replaced (`10.0.60.x`, `<other-agent>`, `<pool-token-id>`, `<redacted public key>`). `cleanup.txt` records the deletes and the final empty list. |
