# Row 032-559 — packed once, beta.35

PASS `7fbbeced24498111450293b62484170929887cfa` — **0 proven blockers**, 0 should-fix findings. Reviewed range `69b936421f57d6a88d6f72989f9aa3243bfb9547..7fbbeced24498111450293b62484170929887cfa`. Product commit `8dc5818e7bac1720de46d7746963f57547172f7b`, followed by the version stamp. Local review HEAD matched the exact supplied candidate with replacement objects disabled. The author's `7176f08251` and the composed product commit have the same stable patch ID, `20ea453ba60be6a68627853b9924ba07f1b01d87`.

## Verification

Heavy work ran in the resumed owned boat.dev sandbox `bx_cqm5khku`, at most four Cargo jobs and one Rust test thread. No full suite, live store or installation was used. No product file was edited in this worktree. The sandbox was checked against **37,985 exact-candidate Git blobs and modes**. No validating project daemon was attached there, so relevant checks ran directly; there is no claimed Squeal affected-test result. No benchmark was requested: the parent explicitly assigned the timings to the author.

| Check | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | PASS |
| `pnpm run lint` | PASS; 3 warnings, 2 infos, no fixes |
| `pnpm run typecheck`; `pnpm run build`; `git diff --exit-code` | PASS; no tracked build drift |
| `cargo test --locked -j 4 -p squeal-engine --lib keying:: -- --test-threads=1` | 2 passed |
| Same crate, `--test keying` | 52 passed; 3 ignored initially; both host-backed cases separately passed with `--include-ignored`; only the timing probe was left unrun |
| Same crate, `--test assembly globs:: -- --include-ignored --test-threads=1` | 21 passed, including all eight first-look cases; 149.48 s |
| Same target, `edit_first::` | 6 passed on Node 26.13.0; 6 passed on Node 22.19.0 |
| Same target, `remote::` | 105 passed; 311.37 s, including capacity, loss, return, regrow, listing and width cases |
| `cargo test --locked -j 4 -p squeal-remote --test remote lane:: -- --test-threads=1` | 45 passed |
| `cargo test --locked -j 4 -p squeal-daemon --features daemon-allocator --lib inventory::tests:: -- --test-threads=1` | 35 passed on isolated stores, including matching result-inventory tests |
| Independent graph/cold/release probe; independent remote-selection/import-graph probe | 1 passed each |
| Independent changed-policy dispatch probe | 1 passed on Node 26; 1 passed on Node 22 |
| `pnpm exec vitest run test/harness/antigravity/plugin-version.test.ts test/harness/antigravity/plugin-schema.test.ts test/harness/codex/packaging/runtime-version.test.ts` | 38 passed on Node 22; 38 passed on Node 26 |
| Without-product control: transplant the three `graphs::` assertions onto pre-product source, retaining only beta.35 stamp data | **2 fail as expected** (glob and `.git`); plain graph passes |

The first job exited 101 because my initial daemon inventory command omitted the required `daemon-allocator` test feature; the corrected invocation passed. The second job completed its graph and floor checks, then exited 101 on my temporary policy fixture's invalid `Object` indexing; the corrected fixture uses `get` and passed on both Nodes. These are harness-invocation/fixture errors, not candidate findings. The last job captured the expected without-product exit 101, restored the candidate and verified every blob/mode and a clean diff; its final exit was 0. No temporary probe was committed. All jobs finished, and the owned sandbox was stopped.

[Independent probes, exact commands and complete decoded outputs](/p/squeal/tasks/0ee4f82a-2d86-4e62-99f1-edf992919f2f/files?artifact=b1c2be8c-dc59-41d0-8a93-aa597716ee5f).

Latest exact-head CI inspection: [CI 51494144880](https://github.com/hearsay-tools/squeal/actions/runs/51494144880), [Rust 51494144503](https://github.com/hearsay-tools/squeal/actions/runs/51494144503) and [parity 51494144811](https://github.com/hearsay-tools/squeal/actions/runs/51494144811) were still **in progress**. [Bundles 51494144616](https://github.com/hearsay-tools/squeal/actions/runs/51494144616) **passed**. All four report the reviewed SHA. Full CI remains a release gate; this is the independent candidate review, not release approval.

## Packed graphs and keys

`keying/reads/memo.rs` separates graph lifetime from file-key memo eligibility. `Graphs::keep` is indexed by the complete test reference (project and path), removes the preceding entry, and reuses its `Pack` only when `Option<Arc<[Imports]>>` compares equal. That equality includes every source path and ordered static/dynamic edge; it distinguishes no report from an empty report. SHA-1 proof of the current source bytes still runs before reuse. Environment, file/listing/runtime segments, glob views and remote machine keys are computed through their previous paths. No key input, serialized graph format, schema or protocol changed.

Path IDs are never recycled within a registration (`paths.rs:26`). A new engine creates both a new ledger and new `Keying`; graph caches do not cross that boundary. A host restart inside an engine keeps the ledger, and newly observed imports still have to compare equal. Reusing the compressed representation therefore does not assert a key is current or bypass a listing/import proof.

The independent ten-transition probe compares each warmed key, closure list and serialized import vector with a fresh `Keying` over the same ledger and observation. It exercises new bytes with unchanged edges, glob addition/rename/deletion, a shrinking closure/graph, no imports versus an empty report, Git HEAD movement and graph restoration. Its `Pack` callback stores canonical graph JSON and the normal walk hash: every cached value must match the current graph, and equal graphs must retain the same packed object. All comparisons passed. This probe checks cached graph content, not deflate itself; actual compressed storage is covered separately below.

A second independent private-completion probe uses a nonempty `FileImports` report while remote machine selection appears, changes identity and disappears, input policy changes and `.git` becomes a gitfile. After releasing inventory closure lists, warm and cold keys/imports remain equal and the pack persists for the same graph. It passed. The bundled-host invalidation case and real glob restart/second-session cases also passed.

The author's three reuse assertions pass on the candidate. With the complete product delta removed while retaining stamp data and those assertions, glob and `.git` cases fail at the unchanged-pass check (`two` instead of `one`); the plain case passes. Thus the red control discriminates the removed repeated packing. It does not claim that beta.34's extra packing produced wrong test results.

## Store and peer boundary

`Inventory::capture_after` still uses the current key's imports and `Pack`, separately capturing its current closure list. `inventory/capture.rs::pack` serializes only those imports and the issuing ledger's names, and compression is deterministic at its existing level. Equal interned import vectors in one ledger therefore imply the same encoded bytes and walk hash. The current environment remains outside the graph pack and is checked separately by the writer.

`inventory/walks.rs::Writer::store` still compares environment **and compressed bytes** before binding a current list to an existing stored graph. A graph change at an unchanged key cannot silently borrow a different graph's list proof. Existing peer-commit, mirror invalidation, rollback, late-pruning and first-graph collision tests exercise that boundary on isolated stores. This range does not change those transactions or readers.

All 35 focused inventory/result-inventory cases passed. In particular, first-graph collision handling, a peer pruning between publication parts, replay repairing peer rows with the same key/timestamp, late-sweep restoration and rollback preservation remained green. No stale stored or peer graph was found.

## Remote settings and preserved scheduling

The new cache is a fresh `HashMap<part, OnceCell<RemotePolicy>>` inside each `WorktreeEngine::refresh_routes` invocation (`assembly/remote/mod.rs:293`). Cells are populated only after a lane/tier asks to split a queued file. Both ordinary and promoted placement share that part's policy sample; another part or another invocation gets a fresh cell. The scheduler only rewrites queued entries, never an active flight's grant.

Actual dispatch remains a separate boundary: `Lane::run` reads `o.policy` again before splitting the batch (`lane/placement.rs:123`). Thus an `alwaysLocal` change after planning is honored before execution, even though the earlier cell remains its original sample. Project configuration reload rebuilds scheduler/hosts; `remote.allowed:false` removes the handle (`assembly/drive.rs:377`). User machine/pool settings loading is a separate, unchanged path; this optimization caches project `RemotePolicy`, not `pools.json` or a machine binding.

The independent lane probe confirms zero policy reads for an ineligible tier, one shared read for ordinary/edit placement, an unchanged existing sample after `alwaysLocal` changes, and a fresh sample seeing that exclusion. Actual `Lane::run` then dispatches the previously planned file locally using another fresh read. Re-enabling it is seen by a subsequent sample. The probe passed on Node 26 and 22. Per-part isolation in the engine and removal of the remote handle on configuration reload were additionally traced in source; no new two-part engine fault-injection fixture was added.

The beta.34 edit-first/fairness implementation and beta.32 host-pool/capacity implementation are byte-unchanged in this range. The existing remote width/grant expressions are also unchanged. Focused edit-first and remote capacity/fallback tests were used to check their interaction, without repeating a full engine or daemon suite.

## Memory and scope

The new graph map retains one graph/pack per currently built test, not a history by key. Each successful build constructs a fresh map, takes matching old entries once, then drops unconsumed entries and replaces the memo. Removed tests lose their entry at the next build. Failed builds can discard an optimization; they do not make a prior key current. The policy cells die at the end of one route-refresh call.

The independent graph probe also uses weak references to verify that replaced packed generations and a delisted file's packed object are released once the test drops its own references. Those checks passed. No RSS or retained-heap profile was run; this is object-lifetime evidence plus inspection of the bounded replacement map, not a measured memory ceiling.

The inherited unnamed ignored-folder limitation from row 561 remains outside this range; row 561 was dropped and is not included in beta.35. This review does not certify its abandoned repair. No wider performance result or installed-store rollback is claimed.

## Stamp

All 43 stamp paths were inspected: 42 are exact `0.2.0-beta.34` to `0.2.0-beta.35` substitutions. The remaining Antigravity version test advances adjacent negative versions and the long-suffix negative. The stable `0.1.812` Codex/Antigravity payload selection remains as before. Build drift and focused version/schema tests check the committed stamp/bundles. No unstamped implementation change is hidden in the stamp.
