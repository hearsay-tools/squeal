PASS 46d8bfd36108f9741d4b03d1c78d72132b6fc447

## Blockers

None. Zero proven blockers or required fixes. Scope is exactly `efe0ef9e9f931aea773595fa135e78a316e46a0b..46d8bfd36108f9741d4b03d1c78d72132b6fc447`, fetched from `origin/cand/0.2.0-beta.22`: speed repair `47391e55909e84a6c02413564aa98c05a4eeab2b`, deadline repair `f426a445a5`, and version stamp `46d8bfd361`. The base has an independent PASS.

## Notes

1. **Names and ordering:** `normal` moved unchanged. Numeric sorting removes duplicates before the final UTF-16 rank sort. Package filtering still excludes file names below `node_modules` and preserves directory markers. Literal test names, normalized closure names and literal refused observations remain distinct where they were distinct before. `Names::ids` is safe in the production lifetime: the ledger path table is append-only, and engine construction restores a ledger and creates a fresh keyer together. No production path swaps that ledger underneath the keyer.
2. **Observation coverage:** `Project::shared` is the union of runner files, lock candidates, project import names, and every file's runtime/import names. File paths and currently watched refused reads remain in `Project::inputs`. Removing repeated visits does not remove a member. `withhold` can still remove a refused or unproved run-only read without dropping a required runtime or project input. Project boundaries, installation verification, absence checks and import-byte verification remain.
3. **Globs:** the inverted lookup compares the exact module name against the closure's normalized name set. It neither normalizes raw glob module names nor admits unmatched modules. `see_globs` still expands each reported module once; the same `expanded` set prevents a second expansion while held modules still expand when needed. Markers enter the same union and final UTF-16 order.
4. **Selection cache:** cached hits depend on the exact `inputs` value, including object entry order. Changed inputs clear rule-index hits. Each pass transfers only current Git names into the next cache. Errors leave either the prior valid cache or a valid subset for the new inputs; missing hits are recomputed. Empty-rule periods cannot apply dormant hits to a different later policy.
5. **Packed graphs:** a memo hit requires deep equality of imports as well as the existing facts. Every rebuilt `FileKey` gets a new `Pack`. No production caller mutates imports on an indexed key. `Pack`'s unconditional equality excludes only derived storage from key equality. The JSON serialization, duplicate-path first-position/last-value behavior, compression level and stored-byte comparison are unchanged in the extracted `pack` function.
6. **Deadline refusal:** only a prior Busy wait followed by an expired Unavailable is mapped to Busy. First-attempt and pre-deadline Unavailable remain unchanged. The five uses still require unreserved work or guarded retries; expiry checks prevent new reservations. The mapped refusal cannot certify a result or authorize work. The relaxed test assertion permits scheduler oversleep while retaining the exact Busy assertion.

The version stamp consistently advances native/package pins to beta.22 and keeps the existing Codex/Antigravity stable-runtime exceptions. No new dependency, schema, key format or wire shape was introduced. No additional finding was established.

## Verification

Pinned with `git -c gc.auto=0 fetch origin cand/0.2.0-beta.22`, then detached at the full candidate SHA. All Cargo commands ran from `rust/`, using pinned Rust 1.100.1, `nice`, at most four build jobs and four test threads. Node variables:

```sh
export PATH="$HOME/.nvm/versions/node/v26.13.0/bin:$PATH"
export SQUEAL_NODE="$HOME/.nvm/versions/node/v26.13.0/bin/node"
export SQUEAL_PEER_NODE="$HOME/.nvm/versions/node/v22.19.0/bin/node"
nice ~/.cargo/bin/cargo test --locked -j 4 -p squeal-engine --test keying -- --include-ignored --test-threads=4
nice ~/.cargo/bin/cargo test --locked -j 4 -p squeal-engine --lib -- --test-threads=4 keying::reads::differential
```

Exit 0 for each: **52 passed, 0 failed, 0 ignored**, 63.31s; **1 passed, 0 failed, 29 filtered out**, 0.12s. The keying target included its ignored `full_pass_cost_with_a_recursive_read_of_the_root` fixture. It was included inadvertently, completed once, and was not repeated. The other cases cover declared-input order/scope, startup growth, runtime/refused reads, glob replay, recursive listings, patches, stale imports, and refreshed-versus-cold keys. The unit differential covers remote/gitfile completion, input-policy replacement and retained Pack reuse.

```sh
nice ~/.cargo/bin/cargo test --locked -j 4 -p squeal-daemon --features dev-harness --lib -- \
  --include-ignored --test-threads=4 inventory::tests lifecycle_seed_races
```

Exit 0: **26 passed, 0 failed, 650 filtered out**, 0.18s. Covers stored graph collision/byte checks, replay, rollback, peer repair and inventory boundaries. The `lifecycle_seed_races` filter did not match the aliased module, so its tests were then run by exact names on the restored, clean candidate:

```sh
nice ~/.cargo/bin/cargo test --locked -j 4 -p squeal-daemon --features dev-harness --lib -- \
  --include-ignored --test-threads=4 \
  a_start_waits_for_another_worktrees_start_and_change \
  a_preflight_reads_again_after_another_worktrees_start \
  stop_arriving_during_peer_drain_prevents_the_seed_submission
```

Exit 0: **3 passed, 0 failed, 673 filtered out**, 0.42s. Total existing focused tests: **82 passed**.

A temporary integration probe, `review_beta22_diff.rs`, reused the public keying fixture. It ran the same 15-step scenario on candidate and base, with only the untracked probe added. Production sources were not edited. The probe captured environment/file keys, walk order, ordered closure paths, resolved input sets, listing digests, views, unmade paths, project/file import graphs and glob markers. Cases included duplicate runner/closure names; `a/../b`, `./`, backslashes and trailing directory markers; `node_modules` files versus directories; supplementary/BMP Unicode ordering; runtime and refused reads; reported and seeded globs; import-edge changes; runner inputs; reordered input-object rules; empty rules; new, renamed and removed Git names; and recovery after a policy error.

```sh
# On each pinned commit, with REVIEW_DIFF_OUT selecting that commit's output:
nice ~/.cargo/bin/cargo test --locked -j 4 -p squeal-engine --test review_beta22_diff -- --test-threads=1 review_beta22_
cmp "$HSQ_TASK_DIR/b22-base.json" "$HSQ_TASK_DIR/b22-candidate.json"
```

Final probe runs: **1 passed on each commit**; `cmp` exited 0, **37,084 identical bytes**. This compares observable path sets by resolved name, rather than unstable internal path numbers. Probe preparation first had compile errors and an invalid runtime/declared-input conflict; one launcher also ran outside `rust/`. These were corrected before comparing the same valid fixture on both commits. The probe was removed and the candidate restored. `git --no-replace-objects diff --exit-code 46d8bfd36108f9741d4b03d1c78d72132b6fc447` exited 0 before writing this report.

`sh -n install.sh` exited 0. A Node 26 JSON check returned `0.2.0-beta.22` for the root, Claude Code package/manifest, OpenCode package and Pi package. The corresponding production pins had no remaining beta.21 spelling.

`~/.local/bin/squeal status --wait 60000` with `keying/{plan,names,policy}.rs`, `keying/reads/memo.rs`, `inventory/capture.rs` and `service/mod.rs` returned exit 3: revision 0, no daemon running, no listed verdict. The Cargo results above are the local evidence.

## Not checked

No full suite, TypeScript install/lint/typecheck/build, macOS runtime run, additional stress run or independent benchmark ran. No comparison of every possible input is claimed. The supplied commit message describes four cores, two edited worktrees and 14 edits, with 10 versus 6 results within about 60s and 4 versus 1 alerts. No raw benchmark artifact or job identity was supplied, so performance remains independently unverified.

At the last `gh run list --commit 46d8bfd36108f9741d4b03d1c78d72132b6fc447 --limit 10 --json workflowName,status,conclusion,databaseId,headSha`, CI `51381600555`, Rust `51381585703` and Rust parity `51381585642` were running. Private material `51381585720` and Rust release bundles `51381585666` succeeded; earlier CI `51381585633` was cancelled. This PASS is not a full-suite CI pass or release authorization. This commit contains only this report.
