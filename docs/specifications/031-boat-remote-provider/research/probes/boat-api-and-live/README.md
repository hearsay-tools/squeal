# Throwaway probes: boat-api-and-live

Throwaway. Written for spec 031 research topic `boat-api-and-live` on 2026-12-09 and not maintained. Nothing in `src/` or `test/` imports them. Do not run them as a check: each create or resume is a billed boat.dev start.

They need Node 22+ and `ssh`, and no packages. `BOAT_API_URL` is the API origin without `/api/v1` (default `https://boat.dev`). `BOAT_API_KEY` is the bearer. On the research host both point at the local credential-injecting proxy, and the key is the placeholder that proxy replaces. No script prints a request header. Results redact emails, URLs, subdomains, creator ids, and hash IP addresses, SSH endpoints and host keys.

| File | What it does |
|---|---|
| `api.mjs` | One API call through `node:http`/`node:https`. Prints status, time, rate-limit headers and the redacted body |
| `wait.mjs` | Polls `GET /sandboxes/{id}` each second and prints each change of state, stop status, hydration and health |
| `sshkey.mjs` | `POST /sandboxes/{id}/sshkey` with a local public key. Pins the returned host key in a per-sandbox `known_hosts` file with `HostKeyAlias=<id>` and writes the plain `ssh` arguments |
| `acquire.sh` | Create with an `Idempotency-Key`, retry with the same key, retry with another body, then `sshkey` and plain `ssh` until it answers. Prints seconds since the create |
| `abort-create.mjs` | A create whose client drops the socket 150 ms after sending, as a daemon killed mid-acquire would |
| `remote-env.sh` | Runs on the sandbox: login user, sudo, image tools, CPU class, `chmod 0555` check, `dd oflag=dsync` |
| `ensure-node.sh` | The download, checksum and extract steps of Squeal's `NODE_SCRIPT`, timed |
| `markers.sh` | `write` leaves a marker in each place a bootstrap could write; `check` reports which ones survived a stop and resume |

`results/` holds the raw output, numbered in run order. All four sandboxes (`bx_avap4nfp`, `bx_cu6szdet`, `bx_2q57jnva`, `bx_tneykbq8`) were deleted. `results/13-cleanup.txt` shows each one answering 404 afterwards.
