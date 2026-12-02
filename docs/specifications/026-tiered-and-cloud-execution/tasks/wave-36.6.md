# Spec 026 Wave 36.6: the trust cache keyed by file contents (row 026-100)

Coordinator e9b03072. Shape: **repair** on your branch `cez/e591ff3d` after `a4fcacc51b`. Read `reviews/0.1.740-r2.md` (B2). Use /worker.

**Decision (the human, 2026-12-02: "Trust cache: A. Key on file contents").** `trustedContext(env)` in `src/core/runner-host/remote/providers/proxy.ts` reads the files `NODE_EXTRA_CA_CERTS` and `SSL_CERT_FILE` name at each call and keys the cached `SecureContext` on a SHA-256 of their contents (with which variable each came from; an unset, empty or unreadable file keys as absent, as `trustedCa` treats it). No path, size, time or inode in the key. Keep the bounded map. The bytes read for the key are the bytes the context is built from (read once per call, never twice), so a file changing between the two reads cannot pair a key with other contents.

**Files.** `proxy.ts`, `test/runner-host/remote/providers/proxy.test.ts` (or a new test file beside it), your notes. Nothing else.

**Done when** (each a test, red on `a4fcacc51b` where it can be): the review's case, CA A replaced atomically by a same-size CA B with A's modification time kept, rebuilds: a fresh `system` connection trusts B and rejects A; an unchanged file reuses the same context object; two environments with different paths but identical contents may share one context; an unreadable file then readable rebuilds. One timing in the notes: one Proxmox `nextId` call with `system` trust, median of 200, on Node 26 and 22.19 (the previous figures were 1.11 and 1.03 ms). Runs: `timeout 600 pnpm exec vitest run <proxy and proxmox and agent37 test paths> --maxWorkers=2` on Node 26 and 22.19, lint, typecheck. Commit on your branch, append the notes.
