# FAIL 5d00141ef0a9ac31d81b4e102184dacaf6164f89

Wave 9.5b, `cand/032w9.5b`, `9fc8624a56..5d00141ef0`, rows 032-294 through 032-296. **5 proven blockers, 1 should-fix, 0 nits.** A stale pnpm install can pass the clean install comparison. The new macOS fixture also fails before its first cache assertion.

## Verification

Clean candidate with `GIT_NO_REPLACE_OBJECTS=1`. Command and output excerpts:

```text
git rev-parse HEAD
5d00141ef0a9ac31d81b4e102184dacaf6164f89
git diff --stat 9fc8624a56..HEAD            57 files changed, 8956 insertions(+), 27 deletions(-)
pnpm install --frozen-lockfile             exit 0, pnpm 12.15.0
pnpm run lint                              exit 0, 5484 files, 3 warnings, 2 infos
pnpm run typecheck                         exit 0
pnpm run build                             exit 0
git status --short                         (empty)
cd rust                                    cargo 1.100.1
~/.cargo/bin/cargo fmt --check             exit 0
~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-remote --all-targets -- -D warnings    exit 0
~/.cargo/bin/cargo test --locked -j 2 -p squeal-remote --test remote
Node 26.13.0  real TMPDIR    173 passed; 0 failed; 0 ignored; 3.02s
Node 26.13.0  symlink        173 passed; 0 failed; 0 ignored; 2.95s
Node 22.19.0  real TMPDIR    173 passed; 0 failed; 0 ignored; 3.00s
Node 22.19.0  symlink        173 passed; 0 failed; 0 ignored; 2.93s
```

- Ran all three Cargo checks in each Linux cell under `squeal hold`, isolated HOME, symlink pointing at the real temp directory. The offline fixture returns early without a pnpm executable. Repeated the test command with `offline_pnpm` and `SQUEAL_TEST_PNPM` pointing to a standalone local pnpm 12.15.0 wrapper: `1 passed; 0 failed; 172 filtered out` in each cell.
- `squeal status --wait 60000 $(git diff --name-only 9fc8624a56..HEAD)` selected `test/policy/board-layout.test.ts`, current, 0 known failures. No verdict for Rust paths or for the review Markdown path at revision 13. Unfiltered wait at revision 12: 0 running, 0 queued, 1 of 2892 unknown (`test/checkout/left-under.test.ts`, unrelated, never run at its inputs). No local full suite. No benchmark: standalone library, not wired to the shipping daemon, scheduler, hooks or delivery.
- `gh run list --commit 5d00141ef0a9ac31d81b4e102184dacaf6164f89`, `gh run view 49537880703 --log-failed`: Private material 49537880707 passed. Rust 49537880703 passed Ubuntu x64 and ARM, failed macOS 26 (B2). Rust parity 49537880771 in progress, result **unverified**. No TypeScript CI listed.
- Independent Linux probes: `rustc --edition 2024` linking the candidate Cargo artifacts vs `node --import tsx` importing this checkout on both Node versions. Scratch git roots, homes, registry and fake SSH only. Rust paths below are relative to `rust/crates/squeal-remote/`, TS to `src/core/runner-host/remote/` unless qualified.

## Blockers

### B1 · proven · 032-294: one unrelated raw filename hides a stale pnpm graph

`src/blob_cache/installed.rs:66-79,176-180,202-208`. Start with the `.modules.yaml` and `.pnpm/lock.yaml` fixture in `tests/remote/bundle/cache.rs:61-69`. Add `node_modules/a/package.json` containing `{"name":"a","version":"1"}`. Then add an unrelated regular file `node_modules/.junk` with byte `ff` appended to its **name**. Compare `createInstalledFingerprintCache(root, () => 4e12).fingerprint()` with `InstalledFingerprintCache::fingerprint_at(4e12)` and `installed_fingerprint`. SHA-256 prefixes:

| State | TS 26 and 22 | Rust cached API and direct |
| --- | --- | --- |
| clean | `8993832f1c3d7404` | `8993832f1c3d7404` |
| unlisted a | `044926a5eb748c9f` | `044926a5eb748c9f` |
| unlisted a plus raw dotfile | `044926a5eb748c9f` | `8993832f1c3d7404` |

`Disk::list` rejects the **whole directory** before dotfiles are filtered. `squeal-keys/src/packages/folders.rs:51-55` defaults a pnpm listing error to empty. Clearing `cacheable` cannot correct the key already returned. With matching locks, modules presence and the clean recorded key, `src/tree_install.rs:78-93` skips repair and `src/tree/install.rs:117` reports clean dependencies. D15 forbids confusing stale with current.

The same conversion also makes `bun.lock` containing `a` plus `patches/k<ff>` containing `x` return `non-UTF-8 entry in patches` instead of TS's `572a2df0983268f8…` (no replacement-name file). Handle unrepresentable entries individually, never by opening a replacement-character alias. Keep valid siblings. Retain hard observation errors through key construction as `squeal-engine/src/install/mod.rs` does with `finish`. Test cold, warm, direct and install-repair paths, including a real U+FFFD sibling.

### B2 · proven · 032-294: macOS cannot create the new cache fixture

`tests/remote/bundle/cache.rs:14-20`, Rust CI job 152518926671: `raw_paths_racy_edits_retarget_and_evict` panicked at `fs::write(&file, "one").unwrap()` for `b"a\xff"`. `Os { code: 92, kind: Uncategorized, message: "Illegal byte sequence" }`. Result: `171 passed; 1 failed`, exit 101. This is the new fixture, not evidence that the product rejected a valid macOS file. Keep the racy edit, retarget and eviction assertions portable. Run the raw byte case separately on Linux. Keep the one integration binary and require the macOS rerun.

### B3 · proven · 032-296: unexpected host exit loses the warning and changes run results

`src/connect/pump.rs:47-62,140-160`, `src/connect/channel.rs:133-141`, `src/connect/run.rs:40-42,65-75`, `src/connect/session.rs:228-230`. A protocol-1 fake SSH peer reported the bundle present, answered tree with no missing files, install with `ran:false`, and start with the matching version and node-test adapter. On `run([], {timeoutMs:1500})` it wrote `remote closed connection\n` to stderr and exited 255 without a reply. Submit again on that same host after the first result.

- TS: both calls returned `end:"crashed"`, empty results, completed files and file errors, `failure:"the node-test runner host exited (code 255): remote closed connection"`. One note appended `; a new one starts at the next call` to that reason.
- Rust: first `Run::wait` returned `crashed` with `failure:"runner host closed stdout: remote closed connection"`. No loss event or log. Next `RemoteHost::run` returned `Err(Lost)` before the report conversion. Polling `lost()` is not the notification.

`../channel.ts:198-205`, `../connection.ts:93-98,217-228` and `../proxy.ts:175-177,282-294` preserve cause, notify once and convert loss to a report. `daemon-lane.ts:752,868` forwards the note and `lane.ts:1272-1285` uses the failure. Collect exit status and the bounded diagnostic tail rather than letting EOF win. Preserve runner identity and provide one unexpected-loss callback after start, not on intentional close. Convert already-lost submission to the same crashed or timed-out report. Cover both calls, idle loss and normal close. Keep the bounded drain and leader-only cleanup when a shared master retains pipes.

### B4 · proven · 032-296: live prune reports collapse distinct UTF-16 names

`src/prune.rs:48-63,96-110`, `src/registry/sweep.rs:15-16,55-56,167-169,240-252`. Record a detached command machine with pool `"\ud800"` in an isolated v1 registry, no matching pool, then dry-run `prune_removed_worktrees`. TS `prune.ts:148,230,308-309` keeps `\ud800` inside `orphaned: pools.json has no pool "…" of its provider`. The new Rust callback and returned outcome contain U+FFFD. Independently `reattach` with provider `"\ud800"` and resolver returning none gives TS `no remote provider "\ud800" in this Squeal` vs Rust `no remote provider "�" in this Squeal` (JSON escapes shown).

The orphan formatter predates the wave, but the new report seam exposes its lossy `String` and the new reattachment path repeats it. `src/cli/remote.ts:222-230` consumes the reported reason. Keep `JsString` through interpolation, errors and both reporting surfaces until actual text output. Test high and low halves against literal U+FFFD. No provider changes needed.

### B5 · proven · 032-295: the 2 MiB limit can retain another project's logs on Node 22

`src/tree/runs.rs:42-65` walks sorted directories FIFO. Create `node-test/{a,b}/events-0.ndjson`, each exactly 2,097,152 bytes, and ask `TreeHost::logs` and `createTreeHost(...).logs` for the parent directory. Rust and Node 26 returned only `node-test/a/events-0.ndjson`. Node 22.19.0 returned only `node-test/b/events-0.ndjson`. This is a different file, not just enumeration order. `tree-host.ts:355-367` spends the cap in recursive readdir order. `../host.ts:314` returns those bytes and `connect.ts:545-552` writes only that selection. The layout is used by `src/runners/node-test/adapter-project.ts:198` and `src/runners/node-test/run/run.ts:144`.

Preserve the reference traversal for the producing runtime, with fixtures above and below the cap in both Node cells, or resolve the cross-version contract explicitly before relying on one fixed order. D15 protects a lost path. This is the Rust host helper, not a claim that today's still-bundled JS host changed.

## Should-fix

**S1 · plausible · 032-296: queued work may acknowledge `beforeForce` too early.** `src/connect/mod.rs:104-106` tells the event hook to enqueue without blocking. `src/connect/pump.rs:202-207` sends `forced` immediately on return. `../proxy.ts:357-363` waits for the hook to finish; `src/core/daemon/outlived.ts:198-205` takes an asynchronous reading. The next lane could therefore acknowledge before capturing evidence, or block the whole pump while doing so. No Rust daemon consumer demonstrated yet. Give that hook a completion/notice path keyed by run. Gate a fake reading and prove that other traffic advances but `forced` waits for completion.

## Nits

None.

## What fits

- Range limited to docs and Rust. No TS, plugin or unsafe edits. Workspace denies unsafe. Lock diff adds only the existing `miniz_oxide` dependency to `squeal-remote`. One `tests/remote.rs` binary. Recursive provider guard passed. Largest changed Rust file: 284 lines. No live user store needed.
- Five ustar cases including multibyte names and 155/100-byte prefix/name yielded identical archive SHA-256 `d8687963fa6b990a85d5a7cc4d54546ea25bffcf3252ff93c74dfaffb833f03a`. Rust decoded Node's gzip for `abc` repeated 30,510 times, tree SHA-1 `87da2b36fc1163e3a1e8d38e29546516a8ea780c`. Coverage matched four long-source hashes, UTF-16 path ordering including a lone half, unread indices `[0,1]`. Transfer uses SHA-1; coverage tests include both object formats. Invalid paths and malformed records have dedicated refusal/drop tests.
- Independent git fixture: dirty tracked `file`, untracked `new`, ignored `ignored` and `bad-�`, untracked `bad-<ff>`. Identical manifests and membership `["file","new"]` with 4 and 274 queries. Rust's required 100-path/16 KiB bound falls back to full listing, still comparing exact bytes. Attributes and batch materialization use stdin. Tests cover ownership, stale locks, untracked copies, holds and handover.
- Bundle transfer and setup tests exercise verification, marks, lock and refusal classification. The real bundled node-test host over fake SSH refused stale proof and changed pass to fail after invalidation. Admission, cancellation, child reaping with inherited pipes, exec reservation/sweep and prune cancellation tests passed locally. No live provider verification.

## Inputs for the next wave

- `start_remote_host`: ensure bundle, disk check, probe commands before opening unless setup is configured. Attach tree, write missing files in 8 MiB batches (oversize alone), setup if configured, deferred command probe, install, exact-version start. Defaults: SSH/call 120 s, setup 900 s plus 60 s margin, install 1,800 s, start 300 s, alive 30 s, close 30 s. Use `started.host` for identity. Keep refusal distinct from transport loss.
- Pin declared inputs by run through planning and resend. `tests/remote/tree/host.rs:121` supplies the selection manually; still exercise the scheduling boundary from `declared-selection.test.ts`. Refresh policy before requests, carry the admission token, check ownership and blob proof before accepting results, then filter and share only accepted coverage records. `RemoteCoverage::take` needs the real mapper when replacing the Node host.
- Supply `MachineShare` to `ExecLanes`. Reserve before exposure, mark dirty before command execution, sweep and close before idle, reconcile abandoned tokens. Resolve prune providers per claimed record outside registry locks. Do not forget a cancelled claim on late provider completion.
