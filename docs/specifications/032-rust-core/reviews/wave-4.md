# Wave 4 review: FAIL

**FAIL 2c33c43f052b435ad40a5c25ef9fceedb5f0f73e**. Three proven blockers in 032-09, one plausible should-fix and one documentation nit. The 16 `corpusKey` cases pass. The three inputs below are outside those cases but inside D3: “every input of the environment hash, check key, dependency segment”. Two can leave an obsolete result reusable. None requires changing TypeScript or the frozen encoding.

`cand/032w4`, `9368075cf5..2c33c43f052b435ad40a5c25ef9fceedb5f0f73e`. Rows 032-09, 29 to 38, 41 and 42, plus quality slices 1 and 4. Review only.

## Verification

Clean candidate before and after the checks. Node 26.13.0, pnpm 12.15.0. Below, `cargo` is `~/.cargo/bin/cargo` from `rust/` and `squeal` is `~/.codex/plugins/data/squeal-hearsay/bin/squeal`.

| Command or exact-head check | Result |
| --- | --- |
| `git rev-parse HEAD`; `git status --short`; `git diff --stat 9368075cf5..HEAD`; `git diff --check 9368075cf5..HEAD` | Requested SHA; clean; 120 files, +7558/-1208; no whitespace errors. No `src/`, bundle, existing frozen fixture or gap edits. |
| `pnpm install --frozen-lockfile`; `pnpm run lint`; `pnpm run typecheck`; `pnpm run build` | Exit 0 each. 325 packages reused. Biome checked 5,364 files, three warnings and two infos in unchanged code. No build drift. |
| `squeal checks`; `squeal status --wait 60000 $(git diff --name-only 9368075cf5..HEAD -- test/contracts/) rust/crates/squeal-wire/src/client/mod.rs` | Revision 7: runner-errors and wire drift, ci-shard and version-sensitive all current, no known failures. Rust has no closure. Worktree 1,530 of 2,857 unknown, not a suite pass. |
| `cargo tree --locked -e normal -p squeal-presence --prefix none` | Local dependencies only json, keys and store, no upward edges. |
| `SQUEAL_NODE=$(command -v node) cargo test --locked -j 2 -p squeal-wire --lib -- --include-ignored` | 12 passed including the committed CLI host. |
| `SQUEAL_NODE=$HOME/.nvm/versions/node/v22.19.0/bin/node cargo test --locked -j 2 -p squeal-wire --lib client::bundle -- --ignored` | 2 passed: real run and refusal on the floor. |
| `cargo test --locked -j 2 -p squeal-wire --test contract --test tree_git --test tree_bounds --test framing -p squeal-keys --test vectors` | 3 + 4 + 1 + 5 + 8 passed. `cargo test --locked -j 2 -p squeal-keys --test vectors reproduces_every_vector -- --nocapture`: `118 vectors reproduced (16 corpusKey), 0 pending ({})`. |
| `node --import tsx --input-type=module` on both Node versions, external `rustc --edition=2024` probes linked to this candidate's `squeal_keys` | Scratch inputs only. Reproduced B1 to B3. Hashes below are hex prefixes. |
| `gh run list --commit $(git rev-parse HEAD)`; `gh run view` jobs and logs | Rust 49022102360 passed fmt, clippy and tests on Ubuntu x64/arm64 and macOS 26. Ubuntu job 150785936812 confirms the store, status and section cases below. Rust parity 49022102339 passed on Node 22.19: 258 parity tests, 4 host probes and 2 bundle tests. Private material 49022102266 passed. |
| CI 49022102294 | Node 24 and 26 passed. Node 22 shard 6 passed; shards 1 to 5 still in progress at inspection. Nightly and bundle bump skipped. |

After writing this report, `squeal status --wait 60000` returned on quiet at revision 8. The report selects no tests. Nothing running or queued, same unknown count.

Unverified, not findings: no local full suite, heavy run or live store. No `@scale` or `@contention` comparison yet. The Wave 4 brief defers these to the Rust launcher gate in D12. Running the unchanged shipped code against itself would measure neither change.

## Blockers

### B1 [proven] A patch under a linked directory disappears from both keys

`rust/crates/squeal-keys/src/packages/mod.rs:44-47,197-224`. `entries` supplies non-following kinds. `add_patches` descends only into `Directory`, then calls the file reader on the link. A reader following the link correctly returns `None` for a directory. `src/core/keys/files.ts:34-40` lists its children and `environment.ts:160-169` feeds their logical paths and bytes to both digests.

Scratch root: `node_modules/.package-lock.json` contains exactly `{"packages":{}}`. `patches/linked -> ../other` is a directory symlink within the root. Write one byte to `other/test.patch`. For each edit call `installedDependencies(root, root)`, then `dependencyKeys(d, {imports:[], builtins:[]})`. Compare `installed_dependencies(&source, "")` then `dependency_keys(Some(&RunnerPackages::default()))` on the same tree. The disk adapter used `read_dir` and `file_type`, following only for file reads. Both Node versions listed `linked/test.patch`.

| Reader and byte | patches | whole fingerprint | scoped environment |
| --- | --- | --- | --- |
| Node 22 and 26, `x` | `6f7caf72f730` | `fdfb8b3d309f` | `7b8251a16749` |
| Node 22 and 26, `y` | `8d848a197491` | `a759ee9767e7` | `863bb7806147` |
| Rust, either | `e3b0c44298fc` | `35a9955565c2` | `74d5a3b349d2` |

**Fix (one worker, small):** give the patch walk a source observation for linked directories or logical recursive entries. Preserve link spelling, file links, global UTF-16 sort and worktree isolation. Refuse an unsafe cycle rather than certifying an empty digest. Do not follow npm workspace links in the folder census. Pin all three outputs before and after the edit in `tests/vectors/packages.rs`.

### B2 [proven] A JS graph import cannot reach the segment reader losslessly

`rust/crates/squeal-keys/src/packages/segments.rs:7-11`, `npm.rs:216`, `pnpm/graph.rs:211-219`. `PackageImport.name: String` cannot carry a lone UTF-16 half. Converting to `JsString` after this boundary is too late. This is not a filesystem name. The unresolved specifier itself enters the `absent:` marker inside JSON, not a UTF-8 path lookup.

In scratch `a.mjs` write the literal source `import("bad-\ud800"); import("bad-\ufffd");`. Use `new ModuleTable(root, createResolver(readLoaderChain([]), root), false)` and `reach([file])`. Both Nodes returned two distinct imports with `from: ""`, no builtins and no incomplete reasons (`src/runners/js-graph/modules.ts:152-154`). JSON and the wire can represent both. On the trusted npm tree in B3, use a known empty environment and call `of({imports:[entry], builtins:[]})` separately:

- Node high half: `cd9beac7a048`. Node replacement: `8701237f7ace`.
- Rust replacement: `8701237f7ace`. The first entry cannot be constructed. Lossy conversion would return the second key, rejecting it would lose a legitimate graph input.

**Fix (one worker, small):** take `JsString` for the package name. Keep it through npm resolution, unresolved markers and sorting. For pnpm distinguish an unrepresentable lookup from the literal replacement name and build the absent marker losslessly. Test both entries via parsed JSON and pin both segment bytes. No engine or storage writer required.

### B3 [proven] A loadable file is classified as documentation, skipping the whole-install fallback

`rust/crates/squeal-keys/src/packages/scans.rs:73-98`. Splitting at the first dot or hyphen accepts any suffix. The documentation rule at `src/core/keys/package-scans.ts:15` uses `.*` without dot-all. A line terminator in that suffix changes the decision. Rust consequently stops at `@types-only` before the opaque scan, making even a version change invisible to this segment.

Create `node_modules/p/package.json` with `{}` and `node_modules/p/README-a\n.js` (one actual LF) with `require("child_process")`. Write `node_modules/.package-lock.json` last with `{"packages":{"node_modules/p":{"version":"1"}}}`. Use the same files in the Rust vector `Tree`, equal mtimes. Both readers have installed fingerprint `d42ab05e6b1c`. With an empty known environment and only `{from:"",name:"p"}` imported, no builtins, Node 22 and 26 return **`whole:d42ab05e6b1c…`**; Rust returns **`9fe6716d7446…`**.

**Fix (one worker, tiny):** match the suffix against the JS line-terminator set (LF, CR, U+2028, U+2029) in that rule only. Test the opaque segment above plus an ordinary README control. Keep the separate extension and declaration rules. B1 to B3 can share one repair dispatch if it owns the package test harness.

## Should-fix

**S1 [plausible] Late child exit can leave a zombie.** `rust/crates/squeal-wire/src/client/pump.rs:246-259` kills the direct host and polls for 200 ms, then drops `Child` even if `try_wait` still reports `None`. A child delayed in kernel I/O past that window could exit later without anyone left to reap it in the long-lived daemon. Not reproduced. The bounded return required here works. Small follow-up: hand an unreaped child to a background waiter as the tree git collector does, with a delayed-reap test. Do not lengthen the caller wait or use the CLI signal collector.

## Nits

**N1 [proven] The handoff still describes the pre-wave failure API.** `rust/crates/squeal-keys/NOTES.md:22,26,32` calls the VT choice open and `CheckError` string-only. This wave's `failure.rs:34-40` and `failure/projection.rs` supersede that guidance. Tiny docs follow-up: point to D14 and the ordered-error API, remove the obsolete future work.

## What fits

- **032-41, 42, 30:** 36 independent golden lines cover 22 methods, both notices, five replies and seven events. Compact marker/LF bytes, ordered payloads, split Unicode, 16 MiB in fragments, noise, malformed input and a 128-container read limit are exercised. `Client::start` checks protocol 1 and the package build's version (0.1.806) before returning host identity. Real `node:test` discovered, ran, emitted events, stopped a second run and closed with explicit cwd, temp and replaced environment. Real host rejected bad starts; scripted peers proved reciprocal refusal, correlation, forced acknowledgement, loss, stderr, blocked pipes and bounded shutdown. The error pair survives frames, projection and failure-text hashing. SQLite TEXT conversion is tested separately in memory, including cause/path and a split emoji. Stored fingerprints win.
- **032-29:** literal pathspecs up to 256 names and 16 KiB, then whole-tree listing. Raw membership precedes decoding. Scratch git distinguishes invalid UTF-8 from literal U+FFFD across both limits. First sync includes clean tracked and untracked entries, omits undecodable names and checks disk mode. Attribute lists go on stdin. Git has a per-invocation deadline including pipe collection.
- **032-31 to 35:** scoped policies drop after success and error. Root and peer load separately, then reload on a new read. Quality slice 4 settles and extracts raw flags from one `read_config`. `HostEnv::from_env` receives the request and home fallback. Alternating slot requests, XDG fallbacks, presence and ps goldens passed. One stored-reason codec preserves missing versus null, ordered parts and legacy UTF-16. `worktree_exits` honors explicit defaults.
- **032-36 to 38:** `notice/wal.rs:13` stops git at a barrier. The second connection changes rows and resets the WAL (`TRUNCATE` returns `(0,0,0)`), retaining the revision-zero baseline for comparison with the later HEAD and disk. `snapshot/queries.rs:68` injects BUSY after a concurrent write into the real retry loop. Expanded SQL shows one grouped and one notable read plus one ordered five-column key list per worktree per attempt. Attempt two sees revision 2 and the new unknown reason. The peer and cross-worktree claimant lookups stay separate. Nulls, bad pending, store row byte round trips, states, imports and sections goldens passed in CI. Quality slice 1 takes `KEY_FORMAT_VERSION` from keys, including shared-ref refusal.

## Wave 5 inputs

1. Capture environment, home fallback, worktree cwd, absolute executables and temp root per engine. Start the bundled host before computing JS environment keys. Use only `client.started().host` for Node version, platform and arch. Keep native identity in the existing version slot for the intentional one-time rekey. Do not infer either from PATH. The pinned-Node mismatch path in D10 still needs its caller.
2. After B1 to B3, use one `InstallSource` per project and observation. Save note and patches before consuming `installed_dependencies` via `dependency_keys`. Use `.environment` for the environment, `.of(...)` per file and `.installed` for whole-install comparisons. Unknown packages are not an empty list. Discard scans on a new observation.
3. Set deadlines at submission. Drain events while calls are open, send `Forced(run)` after the hook, and distinguish signal/stop acknowledgement from the run's partial report. A missed deadline loses the host. Budget close for a reply and another timeout for exit, plus bounded caller guards (1 s each for reply fallback and channel drop). Use `describe_runner_failure` with the supplied temp roots and fixed `Node24_21`, then `failure_text` with the original ordered errors before TEXT binding.
4. Keep policy per read, states and keys per snapshot attempt. Retry busy reads within 5 s. End transactions before external waits. Apply `worktree_exits` to one worktree only (ordinary 60/30 minutes, fully deferred implicit 2/2). No clone shutdown rule follows. Watcher, revision scheduling and 032-43 promoted remote tiers (remote grant, no local lease, half-timeout estimate) remain Wave 5 work.
