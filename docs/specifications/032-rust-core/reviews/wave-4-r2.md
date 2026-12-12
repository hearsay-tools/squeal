# Wave 4.5 re-review: PASS

**PASS 57a7c22d962c4bac506fcd0e38ba5964714ae804**. All three blockers in [Wave 4](wave-4.md) closed. No remaining blockers or new should-fixes or nits. N1 corrected. S1 stays with the Wave 5 host row.

## Verification

`cand/032w4r2`, `b0f9bb39a2..57a7c22d96`. Only 032-09 B1 to B3, their tests and N1. Paths below are relative to `rust/crates/squeal-keys/` unless stated otherwise.

| Command or exact-head check | Result |
| --- | --- |
| `git rev-parse HEAD origin/cand/032w4r2`; `git rev-parse b0f9bb39a2:rust 2c33c43f05:rust` | Both refs at the requested commit. Both bases have Rust tree `5e306460d8eb5c7bef12700c81379a9585075343`. |
| `git diff --stat b0f9bb39a2..HEAD`; `git diff --check b0f9bb39a2..HEAD`; `git status --short` | 11 files, +342/-37. No whitespace errors. Clean before and after checks. No TypeScript, fixture or key format change. |
| `pnpm install --frozen-lockfile`; `pnpm run lint`; `pnpm run typecheck`; `pnpm run build` | Exit 0 each on Node 26.13.0, pnpm 12.15.0. 325 packages reused. Biome checked 5,369 files, 3 warnings, 2 infos. No bundle drift. |
| `squeal checks`; `squeal status --wait 60000 $(git diff --name-only b0f9bb39a2..HEAD)`; `squeal status --wait 60000 test/contracts/keys/keys.test.ts` | After discovery, revision 12: no test closure for the 11 paths (exit 3). The named TS key contract was current with no known failures. Worktree: 1,512 of 2,857 test files unknown. |
| From `rust/`, `~/.cargo/bin/cargo test --locked -j 2 -p squeal-keys --test vectors -- --nocapture` | `14 passed; 0 failed`, including all six `packages::repair` tests. `118 vectors reproduced (16 corpusKey), 0 pending ({})`. |
| `node --import tsx --input-type=module` on 22.19.0 and 26.13.0; external `rustc --edition=2024` probe linked to the candidate | Compared `installedDependencies` and `dependencyKeys` against Rust on the same scratch trees. Real links, non-following dirents, followed directory identities, lockfiles written last. Both runs: `19 distinct full pins matched` from `tests/vectors/packages/repair.rs`. Prefixes below. |
| `gh run list --commit $(git rev-parse HEAD)`; `gh run view` jobs and logs | Rust 49024116466 passed fmt, clippy and tests on Ubuntu x64/arm64 and macOS 26. Job 150792484450 lists all six repairs as `ok`. Rust parity 49024116536 passed (258 parity, 4 host probes, 2 bundle tests). Private material 49024116479 passed. |
| CI 49024116559 | Node 26 passed. Node 22 shards 1 to 6 and Node 24 version-sensitive tests still running at inspection. Nightly, earlier proof and bundle bump skipped. |

`squeal status --wait 60000` after writing the report returned on quiet at revision 13. No test file affected, none running or queued. No local full suite, live store or benchmark. This repair changes only the pure key reader, its tests and documentation.

## What fits

- **B1 closed.** `src/packages/mod.rs:43-52,202-249` follows directory aliases for traversal, not for the hash spelling. A repeated ancestor identity signals a cycle. Files from sibling aliases and file links enter one UTF-16 sort. `repair.rs:20-87` also guards the unchanged npm census. On disk, with `patches/linked -> ../other`, changing `other/test.patch` from `x` to `y` changed patches `6f7caf72f730` to `8d848a197491`, whole `fdfb8b3d309f` to `a759ee9767e7` and scoped `7b8251a16749` to `863bb7806147`. Both ancestor cycles returned `InvalidData`; the direct link loop failed in the source.
- **B2 closed.** `src/packages/segments.rs:7-40`, `npm.rs:145-159,206-215` and `pnpm/graph.rs:75-96,216-226` preserve `JsString` through npm lookup, absent markers and ordered identities. An unrepresentable pnpm name does not look up U+FFFD. With both managers, parsed high half, low half and replacement gave `cd9beac7a048`, `8e8b3648dc5b`, `8701237f7ace` respectively. Installing the literal replacement changed only its individual segment (npm `34506e04cabb`, pnpm `0919ed302790`). The mixed, reverse-ordered lists matched too (`repair.rs:89-188`).
- **B3 closed.** `src/packages/scans.rs:73-101` keeps declaration and text-extension exclusions ahead of the documentation-name check. For `README-a<suffix>.js` containing `require("child_process")`, LF, CR, U+2028 and U+2029 all reached the opaque scan and returned `whole:d42ab05e6b1c…`. Empty suffix and U+0085 stayed `9fe6716d7446…` with the same install (`repair.rs:191-217`).
- **N1 corrected.** `NOTES.md:22,26` now matches D14 and `src/failure.rs:32-41`: `describe_runner_failure` uses `Node24_21` and projects UTF-16 fields. Give `failure_text` the original ordered errors, not the projection.

## Wave 5 inputs

1. Implement `InstallSource::patch_directory_id` per worktree and observation. Follow the directory itself, not the returned dirent kinds. Reject escapes even when the target is missing. In the scratch adapter, mapping every `canonicalize` NotFound to `None` missed `patches/nested/loop -> ../../../other` until the outside directory existed. The candidate's `tests/vectors/tree.rs:13-41` rejects the escaping component itself. Test both states in the disk adapter. Propagate errors, never substitute an empty digest.
2. Take `PackageImport.name` directly from ordered JSON as `JsString`. Keep unknown packages distinct from an empty list. Save the note and patches before consuming the install with `dependency_keys`, then use `.environment`, `.of(...)` per file and `.installed` for whole comparisons. Discard scans on the next observation.
3. S1 remains a non-blocking host follow-up as briefed: hand off a child still unreaped after the 200 ms poll without extending the caller deadline. Other [Wave 4 inputs](wave-4.md#wave-5-inputs) stand.
