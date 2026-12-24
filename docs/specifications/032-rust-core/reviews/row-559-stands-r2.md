# Row 032-559 — saved keys still stand, round two

**PASS `0e7a43507cffa29aae0bb1e8372c4175ce7d7c9f` — 0 blocking findings.**

Candidate `0e7a43507cffa29aae0bb1e8372c4175ce7d7c9f`; repair range `693b1cbce6b60f5f6cd0517bfa15804e1ad17777..0e7a43507cffa29aae0bb1e8372c4175ce7d7c9f`. Local HEAD was pinned to that exact candidate with replacement objects disabled before review. Round one's FAIL and red fixture remain in [row-559-stands.md](row-559-stands.md).

## Verification on the repaired head

All execution stayed in owned boat.dev sandbox `bx_cqm5khku`, at four Cargo jobs and one Rust test thread. All 37,988 candidate blobs and executable modes matched before and after the probes; source instrumentation was restored, and `git diff --exit-code` passed. Explicit Cargo tests supplied the remote Rust coverage.

| Command/check | Result |
| --- | --- |
| `cargo fmt --check -p squeal-engine`; `cargo clippy --locked -j 4 -p squeal-engine --all-targets -- -D warnings` | PASS. |
| `cargo test --locked -j 4 -p squeal-engine --lib keying:: -- --test-threads=1` | 4 passed, including the expanded no-rules/declared-rules comparison and `.git` sampling regression. |
| Same options, `--test keying` | 52 passed, 3 ignored; the two host-backed cases were passed in round one, and the timing measurement remains unrun. |
| Assembly `twice::`, `--include-ignored --test-threads=1` | 2 passed on Node 26.13.0 and 2 on 22.19.0, including the zero-extra-key-step assertion with declared inputs configured. |
| Independent declared-member unit reproduction | PASS: `stands=false full_rekey_none=true`. |
| Original real Vitest completion-gap reproduction, adapted only to the fixture's already-present declared-input rule | PASS on both Node versions: first decisions are `glob.test.mjs: Stale`, `import.test.mjs: Stale`. |
| Remove only `self.selection.stands(listing)? &&` | Both the author's unit and the independent real-engine test fail with runtime assertions (exit 101). The unit sees `true` instead of `false` for a new declared file; the engine again accepts both results. |

[Round-two fixtures, commands, patch and decoded log](/p/squeal/tasks/0ee4f82a-2d86-4e62-99f1-edf992919f2f/files?artifact=a806b0d3-a92b-46a1-98bc-392923a0b655). The full-key control and the original red run are in round one's evidence.

Exact-head CI at report time: bundles [51501930045](https://github.com/hearsay-tools/squeal/actions/runs/51501930045) and private-material checks passed; [CI 51501928283](https://github.com/hearsay-tools/squeal/actions/runs/51501928283), [Rust 51501929954](https://github.com/hearsay-tools/squeal/actions/runs/51501929954) and [parity 51501929942](https://github.com/hearsay-tools/squeal/actions/runs/51501929942) remained in progress. This review does not certify those pending full-suite jobs.

## B1 repair

`Policy::read` now retains the exact raw Git listing that selected declared inputs. `Keying::stands` compares a fresh listing byte for byte before calling `Index::stands`. New, removed, renamed or newly excluded names therefore force the former full-key path. Listing errors also prevent the shortcut. This is deliberately conservative: even a changed name outside the declared glob can require rekeying.

The saved listing belongs to the same `Keying` that makes the index. Each refresh invalidates the previous index before reading or mutating selection, including unsuccessful refreshes; `Index::fresh` checks both the live capability and ledger epoch. Consequently a later selection cannot attest an earlier still-live index. Rules absent from the policy clear `listed`; changed rules are also protected by the existing configuration comparison. The retained byte vector is replaced on a key step, rather than appended, and is memory-only.

## Remaining reads outside ledger file hashes

This is a second pass over the key step, not a claim that every disk lookup literally comes from `Ledger`:

| Read | Fence or ownership |
| --- | --- |
| `listing.hash` and `listing.view` | Read acknowledged cached views; neither performs a disk lookup. `Listing::accept` publishes them with the ledger. A changed listing/tree is a completion barrier, even when only a directory moves. |
| `listing.followed`, `whole`, `reached`, `below` | Read accepted tree membership/completeness or derive names from the ledger. A new named/followed root requires observation before keying can succeed. Partial trees keep their refusal evidence. |
| `extras`, declared members, observed startup/runtime paths and globs | Derived from the current policy and scan. Changing exact members forces a full pass; refresh, learn and affected shared growth invalidate the old key capability. The new comparison covers the sole fresh Git-name read used by declared membership. |
| `.git` entry kind | The repaired single sample supplies both the index and every key; completion compares it. Commit/checkout movement otherwise goes through the full disk pass and Git membership. |
| Install discovery, package directories/links, lock winner and ancestor fallback, patches, transparent/opaque package reads | The existing `Index::stands` replay repeats the lazy install/environment/per-file dependency lookups in their original order and compares their results; suppressed I/O failures still force fallback. The repair does not change it. |
| `DiskInstall::holds`/`modified`, missing runtime paths and unsafe scope boundaries | Existing absent-reader comparison forces fallback on appearance or uncertainty. Present selected file bytes and import-source verification are protected by the full pass and the independent final `Outcomes` reread; restored mtime alone does not hide movement. |
| Allowlisted environment, CI and producer identity | Keying reads the producer's captured `WorktreeEnv`, not the daemon's current process environment. Effective launch variables/session Node and loaded configuration are compared in `complete`; Node probes, native rediscovery and host ownership remain in place. Runner/adapter/TypeScript versions and resolved configuration come from the admitted scan/install. |
| Python/container scans and remote actual-machine keys | `scan.asked_again` still forces full rekey after native rediscovery replaces answers. Other discovery occurs before publication or invalidates it. Omitted/incomplete results, tentative inventory and missing remote keys still bar the shortcut. Per-flight epoch, withdrawal and actual-machine evidence remain unchanged. |

No additional uncovered key-step disk or environment read was found. The comparison remains a completion fence, not an atomic filesystem-and-SQL snapshot. The final selected-file observation and immutable writer batch retain their existing handling of edits during writer waits; the repair does not broaden what the writer can accept.

## Reused verification

The repair changes seven files: completion's comparison call, the keying wrapper and policy listing capture, its comment/tests, and the declared-input Vitest fixture. It leaves the install replay, `.git` sampling repair, final selected-input reread, scan/native proofs, store and writer unchanged. I therefore reuse round one's ten-transition install comparison, transient install round-trip rejection, before/after-comparison restored-mtime probes on both Node versions, commit/checkout and symlink-withholding probes, two linked-worktree test, concurrent-reply/writer-wait/restart cases, native/container/Node suites, globs and edit-first suites, build and stamp/package verification. Those results are recorded as tests of `693b1cbce6`, not reruns on this repair.

No key encoder, store schema, serialization, seed or rollback path changes in this repair. Restart reconstructs its memory-only listing. No live-store upgrade or installed rollback was performed. No further stamp data changes. No full suite or benchmark was run.
