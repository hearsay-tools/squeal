# file-symlink-blob a file replaced by a symlink with the same blob keeps every key

## Triage

| Task | Status | Scope | Done when |
|---|---|---|---|
| file-symlink-blob a file replaced by a symlink whose target string equals its bytes keeps every key | proposed (coordinator 33aa2760, 2026-12-03, from `reviews/0.1.742-r4.md` B1, which the human accepted as a known limitation of row 026-101; human decision needed) | `hashFile` (`src/core/hash/blob.ts`) hashes a symlink as the git blob of its target string and a regular file as the blob of its bytes, with no entry kind, and `diffCandidates` (`src/core/revision/reconcile.ts`) drops an equal hash. So a regular file whose bytes equal `T`, replaced by a symlink to `T`, makes no content change: every test file whose closure names that path keeps its key and its result although it now reads `T`'s bytes, and a dormant adopted runtime reader (026 D28.3) keeps its pin. Owner: spec 011 (hashing, reconciliation). Not reproduced outside the review's scheduler probe. Decision: whether entry kind joins the stat diff (no key format change) or the key (a `KEY_FORMAT_VERSION` raise). | A file-to-same-blob-symlink edit re-keys the closure readers of that path (or a test shows why not), and the dormant runtime reader drops its pin; `test/keys/key-format.test.ts` passes. |
