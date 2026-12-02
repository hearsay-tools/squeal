# Spec 026 Wave 36.5: repair of row 026-100 after review 0.1.740

Coordinator e9b03072. Shape: **repair** on your branch `cez/e591ff3d` (candidate `cand/0.1.740` is your five commits plus the coordinator's build commit; do not build). Read `reviews/0.1.740.md` (B1, N1, the inherited SNI limitation, the CI failure, "Inputs for the repair wave"). Use /worker.

## Decisions

1. **B1 (required).** On a proxied Proxmox call, no text the peer sent reaches a printable error: not the reason phrase, the JSON `message` or `errors`, a task's `exitstatus` or log tail, or a transport or parser message. The error says the method, path, HTTP status and a local classification only (for example `Proxmox POST /nodes/pve2/qemu/9000/clone answered 403 through proxy proxy.example:3128; Proxmox's text is withheld on proxied calls`). The retry classes `isRetryableRace` needs (`already exists`, `is locked`, `can't lock file`) are read from the peer text and kept as local words, never the text itself. Direct calls keep today's diagnostics. Every enumerable field of the error counts as printable.
2. **CI failure.** `test/runner-host/remote/providers/proxmox-machine.test.ts:195` failed on CI's Node 22 shard 5 (`the API did not answer in time` within its 60 ms). Find out whether this row made each Proxmox call slower (for example `trustedCa(env)` copying and parsing every root certificate on every `system` call): measure one call at base `b8975524e9` and at your head. If it did, build the trust once per distinct `NODE_EXTRA_CA_CERTS`/`SSL_CERT_FILE` pair (a cached `ca` list or `SecureContext`) for both providers. If not, say what you measured and leave the test.
3. **N1.** Keep the approved trust (roots + `NODE_EXTRA_CA_CERTS` + `SSL_CERT_FILE`) and say it plainly in `policy.md`: `system` means Node's bundled roots plus those two files, not the operating system's store; a user on `--use-system-ca` or `--use-openssl-ca` sets `SSL_CERT_FILE`.
4. **SNI.** The `https:` proxy's own TLS sends `servername` when the proxy host is a name, not an address. One test with an SNI-only proxy certificate.
5. N2 (Agent37 `reattach` keeps recorded SSH flags) stays as it is; no change.

## Files

Yours from wave 36, plus `proxmox/api.ts` task-failure text. Not `docs/board*`, `spec.md`, `status.md`, `package.json`, bundles.

## Done when

The review's inspecting-proxy probe as a test (independent synthetic proxy password and injected token reflected in reason, body `message`, `errors` and a task log; asserted absent from `message`, `stack`, `String(error)` and `JSON.stringify(error)`), red before the fix; race classification kept, proxied and direct; existing proxmox and proxy tests green; decision 2's measurement in the notes. Runs: `timeout 600 pnpm exec vitest run <paths> --maxWorkers=2` on Node 26 and 22.19, lint, typecheck. Commit on your branch and append the notes.
