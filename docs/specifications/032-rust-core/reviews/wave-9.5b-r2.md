# FAIL 01f7e27a843dacc10ea6e83c9aa7ccdc43857ded

Wave 9.5b R2, `cand/032w9.5b`, rows 032-294 to 032-296. **1 proven blocker (B1), 0 should-fix, 1 test nit.** B2 through B5 and S1 closed. Rust still accepts an install as unchanged where TypeScript either refuses to fingerprint it or runs the install again.

## Verification

Clean candidate, `GIT_NO_REPLACE_OBJECTS=1`. Re-review against [R1](wave-9.5b.md) and [the repair brief](../tasks/wave-9.5b-repair.md). Command and output excerpts:

```text
git rev-parse HEAD                         01f7e27a843dacc10ea6e83c9aa7ccdc43857ded
git diff --stat 5d00141ef0..HEAD           18 files changed, 968 insertions(+), 142 deletions(-)
git diff --stat 9fc8624a56..HEAD           64 files changed, 9788 insertions(+), 33 deletions(-)
git diff --check 5d00141ef0..HEAD          exit 0
pnpm install --frozen-lockfile             Done in 201ms using pnpm v12.15.0
pnpm run lint                              Checked 5484 files. 3 warnings, 2 infos, exit 0
pnpm run typecheck                         exit 0
pnpm run build                             exit 0
git status --short                         (empty)
cd rust                                    cargo 1.100.1
~/.cargo/bin/cargo fmt --check             exit 0 in all four cells
~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-remote --all-targets -- -D warnings    exit 0 in all four
~/.cargo/bin/cargo test --locked -j 2 -p squeal-remote --test remote
Node 26.13.0  real TMPDIR    187 passed; 0 failed; 0 ignored; 3.08s
Node 26.13.0  symlink        187 passed; 0 failed; 0 ignored; 3.01s
Node 22.19.0  real TMPDIR    187 passed; 0 failed; 0 ignored; 2.92s
Node 22.19.0  symlink        187 passed; 0 failed; 0 ignored; 2.91s
```

- Linux, `squeal hold`, scratch HOME, `SQUEAL_TEST_PNPM` pointing to a local pnpm 12.15.0 wrapper. Differential probes: `rustc --edition 2024` linking the candidate artifacts, `node --import tsx --input-type=module` importing this checkout on both Node versions. Scratch trees, no-op managers, fake peers and isolated registries only. Rust paths below are under `rust/crates/squeal-remote/`.
- `squeal status --wait 60000 $(git diff --name-only 9fc8624a56..HEAD)` selected `test/policy/board-layout.test.ts`, current, 0 known failures. No Rust verdict or test covering the R2 Markdown file. Unfiltered wait at revision 8: 0 running, 0 queued, 1 of 2892 unknown (`test/checkout/left-under.test.ts`, unrelated). No local full suite. No process 6c benchmark: standalone remote crate, no shipping daemon, scheduler, store, hooks or delivery change.
- `gh run list --commit 01f7e27a843dacc10ea6e83c9aa7ccdc43857ded`, `gh run view 49543168418 --job 152537424673 --log`: Rust 49543168418 passed Ubuntu x64, ARM and macOS 26 (remote: `183 passed; 0 failed`, `racy_edits_retarget_and_evict ... ok`). Private material 49543168693 passed. Rust parity 49543168171 still running, outcome unverified. No TypeScript CI listed.

## Blocker

### R2-B1 · proven · 032-294: skipping every undecodable name loses install evidence

`src/blob_cache/installed.rs:184-211`, especially `196-198`; `tests/remote/bundle/cache.rs:270-295`. `Disk::list` keeps valid siblings and never opens a replacement alias, but discards a raw name even when it affects the key. D3 freezes key inputs. D15 protects uncertainty and side effects. The [row brief](../tasks/wave-9.5b.md) requires exact installed hashing and stale pnpm handling. There is no B1 ruling like B5's.

Reproduce on Linux. `<ff>` is one raw byte, `�` is literal U+FFFD. Use the `pnpm(root)` fixture at `tests/remote/bundle/cache.rs:74-85` with `pnpm-lock.yaml` containing `a`, or `bun.lock` containing `a`. Compare `installed_fingerprint` and `InstalledFingerprintCache::fingerprint_at(4e12)` against `installedDependencies(root,root)` and `createInstalledFingerprintCache(root,()=>4e12).fingerprint()`. Direct and cache probes agree within each implementation. Hash prefixes:

| State | TS 22.19 and 26.13 | Rust |
| --- | --- | --- |
| pnpm clean | `8993832f1c3d7404` | `8993832f1c3d7404` |
| pnpm clean + empty `node_modules/k<ff>/` | `ENOENT` on `lstat node_modules/k�` | `8993832f1c3d7404` |
| add `node_modules/k�/package.json` = `{"name":"a","version":"1"}` | `d11cacc77f60a487` | `ac53f4d75ec46cd3` |
| Bun + `patches/k<ff>` = `x` only | `572a2df0983268f8` | `572a2df0983268f8` |
| Bun + `patches/k�` = `y` only | `4cf287416c75e0e2` | `4cf287416c75e0e2` |
| Bun + both files | `8e42c0ed88ce8d4b` | `4cf287416c75e0e2` |

I also ran `installTree` and `install_tree` twice with no-op executables, unchanged lock id `id`, `keepModules:false` and the same record. Start at clean pnpm or literal-only Bun. Add **only** the raw entry between calls. Both first installs ran. On call two:

```text
pnpm  TS ENOENT on lstat     Rust ran=false again=false
bun   TS ran=true again=true Rust ran=false again=false
```

`src/core/keys/pnpm-install.ts:158-170,205-241` sees a non-dot unlisted name, then cannot stat it in the stale walk. `src/core/keys/files.ts:34-41` and `environment.ts:161-169` retain both decoded patch entries and feed two copies of the literal sibling's header and bytes to the hash. The Rust test instead pins one copy. It adds the literal file **last**, so even the wrong key changes. `src/tree_install.rs:78-93` skips repair in the reverse order; `src/tree/install.rs:117` exports the same fingerprint.

**Repair:** one owner for raw entry handling and the cache probes. Preserve the dotfile exemption and valid siblings. Do not treat a relevant unobservable package as absent or a successful clean observation. Preserve decoded multiplicity for key construction separately from physical lookup: use only an independently enumerated valid sibling for reads, never open a path synthesized from raw bytes. Exercise both insertion orders and removal, direct, cold, warm and recorded-install decisions against both live Node versions. If a single contribution is desired instead, resolve the frozen-key and repair change explicitly before landing.

## Should-fix

None. R1 S1's completion path works.

## Nit

**N1 · proven · 032-296:** `tests/remote/connect/force.rs:11,25-28` sends the event unconditionally for a run without `beforeForce:true`. The real host (`src/core/runner-host/host.ts:291-300`) only sends it on opt-in. Unlike TS `proxy.ts:247-252`, Rust `src/connect/run.rs:18-42` takes wire options, not the callback. With a flag-checking peer and a configured hook I saw `no-hook` without the flag and a gated reading with it. Pass the flag in the test and require it in the peer. This is a caller prerequisite, not a failure of deferred acknowledgement.

## What fits

- **B1 partial:** the R1 unlisted `a` plus `.junk<ff>` case now matches `044926a5eb748c9f` and repairs. Raw-only Bun matches without error. `Disk::checked` retains hard failures through the forgiving graph readers; the looped importer and layout tests return errors rather than keys.
- **B2:** `tests/remote/bundle/cache.rs:17-70,195-196` uses `a` for racy edits, retarget and eviction on both platforms. Raw filename creation is Linux-only. The macOS 26 Cargo test step passed.
- **B3:** `src/connect/{exit,pump,channel,session}.rs` bounds drain at 200 ms and retains the last 2,000 UTF-16 units. Verified start arms the one-shot notification; intentional close disarms it. Loss is published before pending senders drop. Submitting another run converts the disconnected call in `Run::wait` too. Both TS proxies and the Rust exit-255 tests gave `the node-test runner host exited (code 255): remote closed connection` twice, `crashed` with all three arrays empty, and one note ending `; a new one starts at the next call`. Idle loss, normal close, delayed tail, surviving pipe holder and repeated timeout cases passed.
- **B4:** `src/prune.rs:45-84` and `src/registry/sweep.rs:11-47,77-86,270-276` preserve `JsString` through interpolation and recover `PruneError` at the boxed boundary. Live TS `reattach` and six isolated prune cases per Node matched the Rust checks: `\ud800`, `\udfff` and literal U+FFFD distinct in both callbacks and outcomes.
- **B5:** `status.md:151` explicitly selects sorted FIFO traversal. Writing `b` then `a` under `node-test/`, live `createTreeHost(...).logs` returned `a,b` then only `a` on Node 26 for one-byte then 2,097,152-byte files per project. Node 22 returned `b,a` then only `b`. `tests/remote/tree/host.rs:215-250` pins names and bytes for the canonical Node 26 choice. No assertion that Node 22 selects the same file.
- **S1:** the completion captures the run id and this channel's sender. Two blocked readings allowed `testFiles` through, with acknowledged ids `[]`, `[b]`, `[b,a]` as the second then first callback completed. Live TS gave `[]`, `[4]`, `[4,3]` on both runtimes. No new dependency, unsafe block, extra integration binary, TS or plugin edit in the repair. Largest touched Rust file: 296 lines.

## Inputs for the next wave

Repair B1 before landing. Retain R1's launch order and budgets. Wire `Launch::log` to carry unexpected-loss notes as well as startup diagnostics. Set `beforeForce:true` on runs requiring a reading and complete it even on failure. Keep `PruneError.0` as UTF-16 through machine output. No live provider or shipping integration claim.
