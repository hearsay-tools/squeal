# Beta.4 fixes, round 3: PASS f94b83da9868f6eaa44fdced5ae976d90dc4d100

**0 blockers, 0 new should-fix, 0 nits.** R2 B2 and the expiry note resolved. Delta review against `196e52a913:docs/specifications/032-rust-core/reviews/beta-4-fixes-r2.md` (032 goal 5, D15).

## Verification on the clean candidate

```text
export GIT_NO_REPLACE_OBJECTS=1
git rev-parse HEAD origin/main
f94b83da9868f6eaa44fdced5ae976d90dc4d100
b967790f0619165882a27c3f27e88b806a2dbdd2
git diff --shortstat 0d8f92500f..HEAD: 3 files changed, 134 insertions(+), 21 deletions(-)
git diff --check origin/main..HEAD: exit 0
node -p 'require("./package.json").version': 0.1.812
sed -n '49p' install.sh: SQUEAL_VERSION=0.1.812; sh -n install.sh: exit 0
pnpm install --frozen-lockfile: Done in 171ms using pnpm v12.15.0
pnpm run lint: Checked 5534 files. No fixes applied. Found 3 warnings. Found 2 infos.
pnpm run typecheck; pnpm run build: both exit 0; git status --porcelain: empty
squeal status --wait 60000 $(git diff --name-only origin/main..HEAD): revision 0, no daemon, no verdict
SQUEAL_BIN=<extracted bin/squeal> pnpm exec vitest run test/cli/update-cutover.test.ts -t 'keeps a real node:test pass'
Node 26.13.0 and 22.19.0: each 1 passed, 5 skipped
```

`gh run download 50665961120 -n squeal-linux-x64` (artifact `17382465905`), `pnpm exec tsx scripts/package-rust-bundle.ts --extract` and `sha256sum`: descriptor commit matched HEAD, binary `c96b71f103df01b72251e09ae4181add7f7f918b4c9fb47df834f9381c94c012` matched locally and on boat.dev. `--version`: `0.1.812`.

## What fits

- **B2:** Fresh Git B and `git worktree add --detach` A, node:test config. TS `openStore` / `registerNow` at 10, version `0.1.812`, real IDs: `same/main` on B, `same` with `line\nbreak`, `nul\0byte`, both together or empty agent on A. Added a view per child. `SQUEAL_HOOK_DEBUG=1 bin/squeal hook codex session-start` on B (`resume` and `startup`): **8/8 registered in 68–90 ms** with native generations. `session-end` removed B each time. With all three invalid children plus a valid `same/ok` on A, resume and startup rotated B's generation and swept `ok`; EndSession swept both valid rows. Invalid rows, views, six TS slot values and referenced snapshots stayed equal throughout.
- **Expiry:** On active A, aged a native sibling beyond 12 h. Removing `dev.consumer-generation` kept it through a 3 s pass. Restoring it expired only that sibling in 2.3 s. `tests/consumers/legacy.rs:298` asserts `Err(InvalidQuery)` on missing generation, consistent with `resolve`.
- **Fail closed:** Invalid live sessions did not register. Removing generation or harness refused resume and end. A trigger aborting the main DELETE rolled back departure, including registration evidence. `consumers/departure.rs:39,135,223` filters only `Key::new`'s `InvalidQuery` on persisted identities. `Result::transpose` retains read errors. Pin checks and writer transactions are unchanged. No other strict persisted scan in daemon `src/`: remaining reads are keyed or consume raw slot strings (`consumers/slots.rs:89`, `registration/analysis/lint/trigger.rs:19`).

## Handoff

`gh run list --commit <HEAD>`: release bundles `50665961120` and Private material `50665961665` passed. Rust `50665961072` and Rust parity `50665961568` pending. `gh run view 50663351795`: full TS/installer CI passed on `19b0cea076`; `git diff --exit-code 19b0cea076 HEAD -- . ':!rust/crates/squeal-daemon/'` exited 0. Not exact-SHA TS CI. No local full suite.

No repair required. R2's non-TS invalid UTF-8 note remains out of delta. Coordinator to check pending CI and step 6c: beta.3 `54bc41cd043ce9c21824f6bcbd0bb8b7f5e09855` vs HEAD, `@hooks` and `@contention` unverified (no job or score supplied).
