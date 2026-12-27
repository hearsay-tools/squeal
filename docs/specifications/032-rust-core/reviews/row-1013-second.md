PASS 956ca9c488945f16962507d60bf343b0b2e37e7c

# Review of row 032-1013, second attempt

The candidate closes the first attempt's recorder-trust gap by using an inotify-backed, run-wide record of names that entered ignored folders. I found no proven blocker against the row's goal or the spec's safety invariant.

## Verification

- Review tree: `cez/60735288-rev-1013b`, candidate `956ca9c488945f16962507d60bf343b0b2e37e7c`, base `cd0b9e1669fc924cf9da04b892d2e974ebb4816a`; `GIT_NO_REPLACE_OBJECTS=1`; tree clean; `git diff --check cd0b9e1669..956ca9c488` passed.
- `pnpm install --frozen-lockfile`, `pnpm run build`, `pnpm run lint`, and `pnpm run typecheck` passed on boat.dev (Node 24.22.1). Biome reported the repository's existing seven warnings and two infos; no errors.
- `cargo fmt --check` passed.
- `cargo clippy --locked -p squeal-watch -p squeal-engine --tests -- -D warnings` passed.
- `cargo test --locked -p squeal-watch --test came -- --test-threads=1`: 4 passed.
- With `SQUEAL_NODE=/home/user/.nvm/versions/node/v24.22.1/bin/node`, `cargo test --locked -p squeal-engine --test assembly first_folders::looks -- --ignored --test-threads=1`: 7 passed in 76.12 s.
- With `SQUEAL_NODE=/home/user/.nvm/versions/node/v22.23.2/bin/node`, the same focused assembly run passed 7/7 in 64.09 s.
- Full package run with the required daemon test features, `cargo test --locked -p squeal-engine -p squeal-watch -p squeal-daemon --features daemon-allocator,dev-harness -- --test-threads=1`, completed with 0 failures (604 passed + 14 passed in the daemon unit/bin groups, 115 passed in `store_and_engine`, 57 passed in the engine tree group, 27 listing tests, 8 native watch tests, 12 daemon watch tests, and all remaining package groups; ignored tests were reported by their prerequisites).
- A real candidate daemon on boat.dev was exercised against six Vitest reader cases (`existsSync`, `realpathSync.native`, `fs.watch`, killed child Node, `git`, shell) while another process created and removed `box/cfg.json`; the same run was repeated against the base. Both trees produced the same historical false-pass pattern, so this is not a regression attributable to row 1013. The focused candidate assembly tests cover the hidden-reader and transient-name cases directly and pass.

## Blockers

None proven.

## Limits and unverified evidence

- The boat image provided Node 24.22.1 and Node 22.23.2, not the brief's exact Node 26.13.0 and 22.19.0 pins. The focused tests passed on both available major versions; the exact pins remain unverified.
- The full package command was run with `daemon-allocator,dev-harness`, because the daemon's integration tests require those declared features. The unfeatured command fails to compile those pre-existing feature-gated tests, not because of this diff.
- The required 300-folder stress, two-worktree real-daemon stress, node:test real-daemon matrix, macOS/FSEvents behavior, non-Linux filesystems, and exact CI results were not independently run. The code and added tests fail closed on watch loss, queue overflow, watch limits, folder replacement and unsupported backends; these cases remain unverified rather than findings.
- Squeal affected-test status was unavailable: no Squeal daemon was running for this standalone review worktree. No claim of an affected-test pass is made.
