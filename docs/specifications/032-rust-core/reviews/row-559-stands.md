# Row 032-559 — saved keys still stand, beta.36

**FAIL `693b1cbce6b60f5f6cd0517bfa15804e1ad17777` — 1 proven blocker**, 0 should-fix findings.

Exact head `693b1cbce6b60f5f6cd0517bfa15804e1ad17777`, range `7fbbeced24498111450293b62484170929887cfa..693b1cbce6b60f5f6cd0517bfa15804e1ad17777`. The product commit is `9d8ab95d9962e93e47161a863a93ca9f1f2c04be`, followed by stamp `b7ede971cd` and the `.git` repair. The author's `2b00794962` has identical added and removed product lines; context differs because beta.35's graph reuse is already present. Local HEAD was pinned to the exact candidate with replacement objects disabled.

## Verification

All builds, tests and temporary instrumented probes ran in owned boat.dev sandbox `bx_cqm5khku`, with at most four Cargo jobs and one Rust test thread. Before and after the probes, all 37,988 candidate blobs and executable modes matched the pinned Git tree. Temporary product instrumentation was restored. Squeal did not validate the remote Rust probes; explicit focused Cargo tests supplied that coverage.

| Command or bounded check | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile`; `pnpm run lint`; `pnpm run typecheck`; `pnpm run build` | PASS; lint reported 3 warnings and 2 infos; no tracked build drift. |
| `cargo fmt --check -p squeal-engine`; `cargo clippy --locked -j 4 -p squeal-engine --all-targets -- -D warnings` | PASS. |
| `cargo test --locked -j 4 -p squeal-engine --lib keying:: -- --test-threads=1` | 4 passed. |
| Same Cargo options, `--test keying` | 52 passed, 3 ignored; the two host-backed cases (`bundled_session`, `pending_inventory_retries`) separately passed with `--include-ignored`; the timing measurement stayed ignored. |
| Same options, `--test assembly globs:: -- --include-ignored --test-threads=1` | 21 passed. |
| Assembly `edit_first::` and `twice::`, with ignored cases enabled | 6 and 2 passed respectively on each of Node 26.13.0 and 22.19.0. |
| Assembly `beyond_boundary::`, `project_node::`, `container::rebuild`, `native::` | 5, 10, 3 and 26 passed; includes nested checkouts and native producer changes. |
| Specific venv-revert/ack, writer-delay listing change, changes during result-writer wait, paired second reply, paired changed/unproven run, restart during a run, separate-tier graph ownership | 7 focused cases passed. |
| Explicit Vitest paths `test/harness/antigravity/plugin-version.test.ts`, `test/harness/antigravity/plugin-schema.test.ts`, `test/harness/codex/packaging/runtime-version.test.ts` | 38 passed on each Node version. |
| Independent install replay and transient install round-trip probes | 2 passed. Across ten transitions, every positive comparison had equal full keys. A restored fingerprint with a changed per-file dependency segment was rejected. |
| Independent completion timing probes, both Node versions | 2 tests passed per version: checkout/commit yields Stale; symlink replacement withholds currentness with `unverified bytes for n.mjs`; restored-mtime writes immediately before and after the comparison yield Unstable. |
| Two simultaneous engines in actual Git-linked worktrees | 1 passed: independent accepted keys and independent invalidation after edits. |
| Remove `.git` single-sample repair; remove the comparison; remove `!scan.asked_again`; disable the optimization | Expected runtime assertion failures (exit 101), including the install-without-lock acceptance, rebuilt-container environment, and redundant-key-step cost assertions. |
| Declared-input reproduction and full-rekey control | **FAIL on candidate; PASS with full-rekey path**, detailed below. |

Exact-head CI at report time: bundles [51498652631](https://github.com/hearsay-tools/squeal/actions/runs/51498652631) passed; Rust [51498652921](https://github.com/hearsay-tools/squeal/actions/runs/51498652921) and parity [51498652847](https://github.com/hearsay-tools/squeal/actions/runs/51498652847) were cancelled. These are not full-suite passes.

[Fixtures, commands and decoded logs](/p/squeal/tasks/0ee4f82a-2d86-4e62-99f1-edf992919f2f/files?artifact=8cd44b63-0221-4b73-95bf-4f5ea6196fe7). The initial checkout/link probe wrongly required eventual settlement through a transient refusal; the corrected safety probe explicitly checks rejection or withheld currentness. Its initial failure is preserved in the evidence and is not a second finding.

## B1 — new declared inputs can escape the completion comparison (proven, blocking)

`keying/index/stands.rs:30` to `45` omits a disk read that `key_again` makes through `keying/policy.rs:88`: declared-input membership is selected with a fresh Git `ls-files --cached --others --exclude-standard` query. It does not come solely from the acknowledged ledger. A newly matching name is not an existing reader, so the absent-reader loop cannot find it. Neither the `.git` kind nor the install needs to move.

Two independent probes reproduce this on the exact candidate:

1. Build an index with `inputs: ["declared-*.txt"]`; create `declared-new.txt` after the pass. `index.stands(...)` says **true**, while `keying.refresh_for(...)` says **None** because the selected inputs changed and require observation. The assertion that comparison and full rekey agree fails.
2. Extend the real Vitest `twice` fixture with that policy and arm one file creation while the new inventory awaits acknowledgement. A deterministic hook performs the creation in `complete`, immediately before `let again`, after its full disk pass and configuration read. Both `glob.test.mjs` and `import.test.mjs` receive **Accepted** as their first result decision. Run the identical hook/fixture with only the shortcut disabled: both are **Stale**. Thus this is a removed completion fence, not merely an unnecessary rekey in the unit probe.

Actual output:

```text
REVIEW_DECLARED stands=true full_rekey_none=true
comparison certified an index a fresh key step withdraws
REVIEW_DECLARED_ENGINE [("glob.test.mjs", Accepted), ("import.test.mjs", Accepted)]
new declared input escaped completion
# Same fixture, prior full-key path:
REVIEW_DECLARED_ENGINE [("glob.test.mjs", Stale), ("import.test.mjs", Stale)]
test result: ok. 1 passed; 0 failed
DECLARED_EXITS unit=101 candidate=101 full_rekey_control=0
```

The result writer would receive accepted evidence under the old declared-input set even though a full key step already requires new inputs. The selected-file observation in `Outcomes` cannot rescue this: it only rereads names in the previous selection. A subsequent disk pass may invalidate it, but that does not make this accepted completion equivalent to the replaced path. This breaks trustworthy currentness and the stated comparison contract.

Bounded repair: retain `key_again` when there are declared-input rules, or capture and compare their actual Git membership coherently with the key step. Preserve the forced-rekey path on uncertainty. The fixtures and full commands are attached as review evidence; they were not installed as product tests or left in product source.

## Key inputs and their fences

| Input read during key construction | What detects movement |
| --- | --- |
| Regular test, closure, setup/config, declared and observed file bytes | Full completion disk pass and ledger freshness; selected-file disk observation again in `Outcomes::finish_with_source`, including ctime/inode/size as well as mtime. Import SHA proof happens during the original key step; result completion still rereads selected file inputs. |
| File and directory links, logical path and target | Descriptor-relative listing/revision reads, their link/target ledger entries and listing refusal at unsafe boundaries; install resolution uses a pinned root with `NOFOLLOW` component opens and rejects escape/cycles. |
| Known ignored paths, glob listings, flat/recursive observed trees | Registered exact paths and views in the full disk pass; partial/unlisted trees retain refusal markers and result coverage barriers. No new unnamed-folder support is introduced. |
| Paths held absent, including outside Git's scope or in a nested checkout | `stands` checks every absent reader using `DiskInstall::modified`; appearance or uncertainty forces the full key path. This can conservatively rekey a directory. |
| Installed lock winner and ancestor search, fallback manifests, npm folder mtimes, pnpm graph and links, patches, runtime/types-only/opaque package scans | Fresh `DiskInstall` per project and repeated `installed_dependencies`, environment package derivation and per-file dependency derivation in closure order. Fingerprint, note, patches, environment and each file's dependency segment must all match; `finish()` preserves suppressed I/O failures. |
| `.git` entry kind | One `observe_git` answer supplies every key and is compared at completion. HEAD/index/content movement belongs to the disk pass, not this bool. |
| Declared-input membership | `Policy::read` separately executes fresh Git `ls-files --cached --others --exclude-standard` through `Listing::raw_paths`. **The new comparison does not replay this read.** |
| Allowlisted environment values, CI mode, runner/version/resolved configuration | Immutable producer/scan observations for this key step; `Config::read` and `same_settings` compare loaded policy, host specs, effective session Node and variables. A new scan invalidates/replaces the old index. |
| Node executable/version and project launch selection | Verified host identity plus `check_project_nodes`, including inventory/results ack. TypeScript/adapter/runner versions are runner environment or installed-package inputs, not freshly guessed from the daemon. |
| Python venv/install/graph and container image/environment/consent | `producer_ready` re-discovers the native producer ahead of the disk fence. `asked_again` forces rekey after replacing any of that scan's answers; changed admission selection invalidates first. |
| Process checks | The admitted native process identity and discovered environment/files. They do not use the Python/container completion rediscovery path. |
| Remote settings, route and actual machine identity | Config comparison and existing routing/selection/flight proofs. Completion keeps each ended flight's actual-machine map; a missing other-machine key disables the shortcut. No pool setting or routing cache is added here. |

## Completion and ownership

`complete` still performs the full disk pass, compares current configuration, checks live inventory ownership/epoch and readiness, then either compares external inputs or takes the prior `key_again` path. It checks project Nodes before finishing. `Outcomes` then observes the selected file union independently; unchanged restored mtime alone does not erase ctime/inode evidence.

The native re-discovery flag is per `Scan`. `producer_ready` is the only path that replaces producer/environment/closure answers after publication; it marks `asked_again`. Other JS/native/routed discovery runs before State::Fence/Key/Publish, or starts by invalidating the old key capability. Runtime/shared growth also invalidates it. `forget` shrinks the scan and the length/missing-file/incomplete checks prevent shortcut reuse. `release_scan` replaces the whole scan, so the flag does not leak to a future observation.

Flight proofs remain per epoch and withdrawal counter; only covered JS flights get shared proof. Python and container flights remain individually attested. Shared observations from another worktree go through `merge_shared` and invalidate affected key capability before regrowth. The new `.git` sample lives on the worktree's own index, not in clone-global state.

A result already captured for the writer retains its original run/key and immutable pending batch through retry. Later disk changes cannot rewrite it into a pass at a new key. Currentness requires subsequent observation; there is no new filesystem/SQL atomic snapshot. The final selected-file observation and writer fencing are unchanged by this range.

## Store, scope and stamp

No schema, protocol, key encoder, `KEY_FORMAT_VERSION`, store reader/writer, rollback or seed format changes. The extra `.git` sample, scan flag and key-step counter are memory-only. Restart recreates them and keys again; stable rollback sees the existing store layout and keys. No live-store upgrade or installed rollback was run.

The scheduler/edit-first implementation and host-capacity code are byte-unchanged. The stamp has 43 paths: 42 exact beta.35-to-beta.36 substitutions and the Antigravity version test's adjacent negative examples. Stable 0.1.812 payload selection is preserved. Build drift and focused packaging/version tests verify the committed outputs. No full suite or benchmark was run; the parent explicitly excluded both.
