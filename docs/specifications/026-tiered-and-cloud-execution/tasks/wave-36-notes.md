# Wave 36 worker notes (row 026-100)

Worker e591ff3d, 2026-12-02. Seam map and choices the spec did not settle, for the reviewer and whoever continues.

## Seam map

- `src/core/runner-host/remote/providers/proxy.ts`: the shared transport. `resolveProxy(host, port, choice, env)` is the one resolver; `connectThrough` is `CONNECT`; `proxyKeysProblem` is the load rule both providers' `CHECKS` call; `proxyChoiceOf` reads the keys with `null` as unset.
- `agent37/net.ts` keeps `apiKeyFor` and `openEndpoint`. `openEndpoint` now takes the resolved proxy (`URL | null`) from its caller, so the API client and the tunnel resolve once and use the same answer for the placeholder key and the connection.
- `agent37/index.ts` `tunnelProxyFlags` writes `--proxy`, `--proxy-env` or `--no-proxy` into the `ProxyCommand`; `src/cli/remote-tunnel.ts` parses them (per-flag setters in a `Map`).
- `proxmox/tls.ts`: `createEnvelopeCaller` resolves the proxy, then asks `credentials(proxied)` for the token, both before any connection. `openTrusted` runs `CONNECT` first when `route.proxy` is set, then the unchanged D5.2 handshake with `socket:`; the pin is checked on that inner socket.
- `proxmox/api.ts` `credentialsFor`: the placeholder rules of 029 D4.

## Choices the spec left open

1. A proxied Proxmox TLS failure is named by `safeReason` (`untrusted certificate (ERR_...)`), not Node's message, since a TLS-inspecting proxy writes the certificate the message quotes. A direct call keeps Node's message, as before.
2. `system` trust passes `ca: trustedCa(env)` on direct calls too (D5.6 says `system` "now uses" it). This replaces Node's default store, so a user who relies on `--use-system-ca` or `--use-openssl-ca` for the Proxmox API loses it; `SSL_CERT_FILE` or `NODE_EXTRA_CA_CERTS` gives it back.
3. A literal `proxy` URL must also have no path, query or fragment, and must name its scheme. `HTTPS_PROXY` without a scheme is still read as `http://`, as before.
4. The tunnel takes at most one of `--proxy`, `--proxy-env`, `--no-proxy`; a second, or `--proxy` with a credential, is a usage error that echoes nothing.
5. An abort during a Proxmox `CONNECT` rejects with the signal's reason, as an abort of the direct handshake does.
6. The placeholder secret is `placeholder` (Agent37's placeholder key is the same word).
7. Agent37 `reattach` still uses the record's stored `sshArgs`: a machine recorded before a proxy change keeps the old tunnel flags until the next `acquire` rewrites the record. The API calls of `reattach` read the current keys.

## Not done here

- `test/e2e/spec-029-proxmox.test.ts` and the spec 026 e2e files run the built bundle; no `pnpm run build` in this row, so they still exercise the old code until the coordinator builds.
- No benchmark: the row changes the providers' transport, not the store, daemon, scheduler, hooks or delivery.

## Repair wave 36.5 (review 0.1.740)

**B1.** `proxmox/peer-text.ts` holds the rule: on a proxied call no text the peer sent enters an error. `createEnvelopeCaller` (`tls.ts`) turns a refusal into `ProxmoxError(method, path, status, classOf(text), via)`, where `classOf` keeps only local words (`already exists`, `is locked`, `can't lock file`, `not running`) and `via` is the proxy as `host:port`; a transport or parser failure becomes `safeReason`; a task id in the path becomes `{upid}`. `waitTask` (`api.ts`) builds `ProxmoxTaskError("{upid}", <class or "failed">, [withheld])` from the task's `exitstatus` and log, so `isRetryableRace` still sees the race. "Answered no status" and "still <status>" drop the peer's task id and status when proxied. `exchange` and `openTrusted` timeouts are `LocalError`s, so they keep their text through `safeReason`. Direct calls are unchanged. Regression: `test/runner-host/remote/providers/proxmox-inspecting-proxy.test.ts`, red before the fix on all four original cases.

**Decision 2, measured.** One `nextId` call against the mock, 20 warm-up calls then 200 timed, sequential, loopback, at base `b8975524e9` (a detached worktree) and at head `a664a769ac` (host load about 4 to 5 on 16 CPUs):

| Node | Trust | Base median / p90 | Head median / p90 | After the repair |
| --- | --- | --- | --- | --- |
| 26.13.0 | fingerprint | 1.84 / 2.41 ms | 1.94 / 2.70 ms | 1.73 / 2.14 ms |
| 26.13.0 | insecure | 1.60 / 2.10 ms | 1.75 / 2.23 ms | 1.58 / 1.91 ms |
| 26.13.0 | system | 1.21 / 1.43 ms | 7.00 / 8.67 ms | 1.11 / 1.51 ms |
| 22.19.0 | fingerprint | 1.68 / 2.11 ms | 1.73 / 2.23 ms | 1.76 / 2.15 ms |
| 22.19.0 | insecure | 1.57 / 1.68 ms | 1.58 / 1.66 ms | 1.59 / 1.75 ms |
| 22.19.0 | system | 1.13 / 1.19 ms | 18.11 / 19.46 ms | 1.03 / 1.27 ms |

(`system` against the mock's private CA ends in a verification failure, so its times are to that failure; it includes the context build, which is the cost measured.) The row made every `system` call 6 to 16 times slower: `trustedCa(env)` handed some 150 root PEMs to each connection's TLS context. `trustedContext(env)` in `providers/proxy.ts` now builds one `SecureContext` per pair of `NODE_EXTRA_CA_CERTS`/`SSL_CERT_FILE` files (keyed by path, size and change time; at most 8 kept), used by Agent37, the Proxmox `system` mode and an `https:` proxy. The failing CI test, `proxmox-machine.test.ts:195`, uses `fingerprint` trust, whose cost did not change (within 0.1 ms), so this row did not slow that test's calls; its 60 ms deadline under CI load is left as it is.

**N1.** `policy.md` now says the default trust is Node's bundled roots plus the two files, not the operating system's store, and that `--use-system-ca` or `--use-openssl-ca` users set `SSL_CERT_FILE`.

**SNI.** `connectThrough` sends `servername` to an `https:` proxy named by host. Test: an SNI-only proxy certificate in `proxy.test.ts`, red (`EPROTO`) without the line.

## Repair wave 36.6 (review 0.1.740-r2 B2)

**Trust cache keyed by contents** (the human: "Trust cache: A. Key on file contents"). `trustedContext(env)` in `providers/proxy.ts` reads the files `NODE_EXTRA_CA_CERTS` and `SSL_CERT_FILE` name at each call, once each, and keys the cached `SecureContext` on `NODE_EXTRA_CA_CERTS=<sha256>` and `SSL_CERT_FILE=<sha256>` of their text; an unset, empty or unreadable file keys as `<name>=` and adds nothing. No path, size, time or inode is in the key. The context is built from the same text the key hashed, so a file changing between two reads cannot pair a key with other contents. The map stays bounded at 8. `trustedCa` and `fileStamp` are gone.

Tests, `test/runner-host/remote/providers/trust-cache.test.ts`, red on `a4fcacc51b` except the reuse case: a same-size CA B renamed over CA A with A's modification time is trusted by the next connection and A is rejected; the same for an in-place rewrite; an unchanged file reuses the same context object; two paths with identical contents share one context; a missing, then unreadable (mode 000, skipped as root), then readable file keys as absent and then rebuilds.

**Timing.** One Proxmox `nextId` with `system` trust against the mock, 20 warm-up then 200 timed, host load about 3 on 16 CPUs:

| Node | No trust files: median / p90 | `SSL_CERT_FILE` set: median / p90 |
| --- | --- | --- |
| 26.13.0 | 1.09 / 1.33 ms | 1.18 / 1.25 ms |
| 22.19.0 | 0.98 / 1.08 ms | 1.26 / 1.53 ms |

Wave 36.5 measured 1.11 and 1.03 ms without trust files; reading and hashing one small CA file at each call adds about 0.1 to 0.3 ms.
