# Spec 026 Wave 36: proxy support for `agent37` and `proxmox` (row 026-100)

Coordinator e9b03072. Shape: **slice**. Approved by the human 2026-12-02 (task 77eaa876). Use /worker.

**Outcome.** Both remote providers reach their API through any standard HTTP/HTTPS proxy (corporate, bastion, TLS-inspecting or credential-injecting), chosen by two identical `providerConfig` keys, with one shared transport module. Nothing in Squeal names a particular proxy product.

**Read.** Spec 026 D7.3.1 and D7.3.2 (the 2026-12-02 amendments); spec 029 D4 (`tokenId`, `tokenSecretEnv`, `proxy`, `proxyEnv`) and D5.6; both `status.md` last lines.

**Seam and first edit.** Move `HTTPS_PROXY`/`NO_PROXY`, `CONNECT`, `proxyName`, `safeReason`, `LocalError` and `trustedCa` out of `src/core/runner-host/remote/providers/agent37/net.ts` into `providers/proxy.ts`, with one resolver: `(host, port, choice: {proxy?: string | false | null, proxyEnv?: string}, env) -> URL | null`, which throws (naming the variable, never its value) when `proxyEnv` is unset or empty. `agent37/net.ts` keeps only what is Agent37's (`apiKeyFor`, `openEndpoint` on top of the shared pieces). Then `proxmox/tls.ts`: when proxied, `CONNECT` first, then the existing TLS handshake with `socket:` over the tunnel; `system` trust passes `ca: trustedCa(env)`; the fingerprint check stays on the inner socket before any HTTP byte.

**Rules that are easy to miss.**
- `proxy` URL with a user name or password: load error (as `apiUrl`/`apiBaseUrl`). `proxy` and `proxyEnv` together: load error. `proxyEnv` checked as `ENV_NAME`.
- Explicit `proxy` and `proxyEnv` ignore `NO_PROXY`. `http:` API targets (loopback mocks) stay direct.
- Proxmox: `tokenId` optional at load unless `"proxy": false`; at call time omitted + proxied sends `proxy@pve!placeholder`, omitted + direct throws naming `tokenId` before connecting; `tokenSecretEnv` unset + proxied sends a placeholder, + direct throws naming it and that a proxy may supply it.
- `reattach` never throws (`squeal remote sleep` calls it outside its error handling): a `proxyEnv` failure surfaces at the call.
- `proxy`/`proxyEnv` stay out of both providers' template keys.
- `agent37Ssh` passes `--proxy <url>`, `--proxy-env <NAME>` or `--no-proxy` to `squeal remote-tunnel agent37` (`src/cli/remote-tunnel.ts`; `--no-proxy` takes no value; usage text updated). No credential ever in `argv`, a log or an error.
- Proxmox SSH to the guest is unchanged.

**Files you own.** `src/core/runner-host/remote/providers/{proxy.ts,agent37/*,proxmox/*}`, `src/cli/remote-tunnel.ts`, their tests under `test/` (new `test/runner-host/remote/providers/proxy.test.ts`), the four identical `plugins/*/skills/squeal/references/policy.md` (agent37 row and the Proxmox VE table: the two keys, the placeholder rules), your notes. Leave `docs/board*`, `spec.md`, `status.md`, `package.json` and every bundle alone (no `pnpm run build`). Do not touch `~/.config/squeal/remote.json`.

**Done when** (each a test, red without the change): mock proxy (a local `CONNECT` server) for both providers with `HTTPS_PROXY` + `NO_PROXY`; `proxy: false` with `HTTPS_PROXY` set goes direct; literal `proxy` URL used and `NO_PROXY` ignored; credentials in a literal `proxy` rejected at load; `proxyEnv` with Basic auth (header seen by the mock) and fail-closed when unset; `https:` proxy; `CONNECT` timeout and abort; proxmox over `CONNECT` with `fingerprint` (match, and mismatch sends nothing: the mock target sees no HTTP bytes), `caFile`/`serverName`, and `system` + `SSL_CERT_FILE`; proxmox omitted `tokenId` and unset secret, proxied vs direct; `remote-tunnel` flags parsed and passed by `agent37Ssh`; a proxy credential and a 407 reason/body absent from every error. Existing agent37 and proxmox tests stay green.

**Checks.** Lint, typecheck, `squeal status --wait 60000 <changed paths>`; the touched tests directly with `timeout 600 pnpm exec vitest run <paths> --maxWorkers=2` on Node 26 and on `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH`. Commit on your branch; the final message lists decisions the spec did not settle and any exported type change.
