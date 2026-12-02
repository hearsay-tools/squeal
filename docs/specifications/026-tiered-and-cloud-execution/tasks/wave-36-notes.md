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
