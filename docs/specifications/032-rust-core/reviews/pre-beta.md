PASS c48242c416f6ca6dacb8a299856a90664e83e73c

[PB-1 and PB-2](../tasks/pre-beta.md), `cand/032-prebeta` over `d895f61a81facdb13051c5d9310df6c4088a2faf`. Both [Wave 11c R11](wave-11c-r11.md) follow-ups closed. 0 blockers, 0 should-fix, 0 nits.

## Verification

Linux x64, `export GIT_NO_REPLACE_OBJECTS=1`. Clean candidate before and after the checks. Reused a private copy of the coordinator's Cargo build cache at this SHA. No local full suite, live installation or `pnpm run build` (worker restriction in the brief).

```text
git rev-parse HEAD HEAD^{tree}
c48242c416f6ca6dacb8a299856a90664e83e73c
e5309537e42a78ff24c2e8815fc469c0fd06071f
git diff --stat origin/main..HEAD     7 files changed, 292 insertions(+), 36 deletions(-)
git diff --check origin/main..HEAD    empty
pnpm install --frozen-lockfile --store-dir=$(pnpm store path)    Done in 230ms using pnpm v12.15.0
rust/target/debug/squeal --version    0.1.812
cd rust
cargo fmt --check                    exit 0
cargo clippy --workspace --all-targets -- -D warnings    exit 0, 30.11 s
```

Both Nodes selected first on PATH and by `SQUEAL_NODE`, with the other in `SQUEAL_PEER_NODE`. Used `SQUEAL_BIN` pointing to the candidate debug binary for the installer tests. `CARGO_BUILD_JOBS=2`, `RUST_TEST_THREADS=3`.

```text
pnpm exec node -v                                      v26.13.0                v22.19.0
sh -n install.sh                                       exit 0                  exit 0
pnpm run lint                                          5534 files, exit 0      5534 files, exit 0
pnpm run typecheck                                     exit 0                  exit 0
(cd rust && cargo test -p squeal-cli --test cli status_at)
                                                       29 passed, 45.46 s      29 passed, 44.44 s
squeal hold -- pnpm exec vitest run test/cli/install-sh-rust.test.ts test/cli/install-sh.test.ts test/cli/install-sh-uninstall.test.ts
                                                       102 passed, 69.28 s     102 passed, 72.84 s
```

Lint reported 3 warnings and 2 infos outside the diff. Cargo also reported an unchanged `squeal-daemon` manifest warning for `squeal-status`. The join regression passed in both concurrent test runs.

`squeal status --wait 60000 install.sh test/cli/install-sh-rust.test.ts test/cli/update-cutover.test.ts`: after startup and pending-run timeouts, revision 0, 15 selected current, no known failures. Adding the four changed Rust paths gives no combined verdict: none belongs to a Vitest closure. Cargo results above. Two unrelated files unknown: `test/checkout/left-under.test.ts` and `test/cli/rust-release-scripts.test.ts`.

`gh run list -b cand/032-prebeta --commit c48242c416f6ca6dacb8a299856a90664e83e73c` and `gh run view <id> --json headSha,status,conclusion,jobs` confirmed the SHA. Attempt 1:

| Workflow | Run | Outcome |
| --- | --- | --- |
| Rust | 50596312322 | Success on Ubuntu x64, Ubuntu ARM64 and macOS 26 |
| Rust parity | 50596312254 | Success, 6 jobs |
| Rust release bundles | 50596312251 | Success, 4 targets |
| CI | 50596312243 | In progress. Six Node 22 shards, Node 24, Node 26 and CI result passed. Export pending. |
| Private material | 50596312244 | Success |

## What fits

**PB-1.** `install.sh:934-952,1031-1082,1188` routes all three Darwin `ps` reads and both `lsof` reads through `darwinProbe`. A tool error, even one coded `ESRCH`, is not itself proof of exit. Only `kill(pid, 0)` returning `ESRCH` permits skipping that PID. The relative-root catch preserves that exit. `ENOENT` as absence stays Linux-only. The controls at `test/cli/install-sh-rust.test.ts:386-510` simulate Darwin on Linux, check both live and exited PIDs at every read, and refuse publication on uncertain liveness.

`install.sh:1148-1168` validates every row before returning a daemon. The canonical root join and registration map reject unknown, ambiguous and repeated worktree IDs. A separate set rejects duplicate non-null registrations. The socket fixture varies a peer behind a valid first row. It covers all four phases and distinguishes missing from explicit null. This is the inventory contract from `squeal-daemon/src/launch/mod.rs:139-175`, not a request to acquire a particular active registration.

**PB-2.** `squeal-cli/src/status_at/active.rs:120-181` previously waited for the commit receipt before asking the worktree. Setup could leave almost none of the 6 s polling budget for `--wait=8000`. The fixture also started timing Rust without waiting for its inventory. Both implementations now start the comparison listed. The `preinstall` gate in `tests/status_at/live.rs:105-221` requires worktree execution before setup can finish. The first reply must show a known failure here and a running commit test. The pending and joined responses, observed-load estimate, single commit execution and unchanged worktree execution count across joins are checked without relaxing the comparison.

`queue.rs:172-265` follows `queueBoth` / `worktreeTwice` for directly changed tests with no result and distinct bytes. A stable regular file with a different Git blob can start before the receipt. Possible shared keys stay for the normal pass, including changes by mode alone. The admission set prevents a second submission. A join still submits nothing. This is not a claim that every named or `--all-missing` file runs early.

Independent controls on Node 26: in two fresh clones with isolated HOME, TMPDIR and runtime, commit a `node:test` file that appends its cwd to a counter file and waits 1.1 s. Commit (a) only an executable-bit change or (b) an extra newline, then restore the original bytes on disk in (b). Run `start` and `status --at=HEAD~1 --run --wait=10000 --json` from a cold store. Both exited 0, counted one file on each side and wrote exactly one line, from the commit checkout. Stopped both sides.

## Boundaries and next inputs

`package.json` and `install.sh` remain at `0.1.812`. No changes to Cargo manifests or lock, `unsafe_code = "deny"`, rustls, the three v1 SQLite schemas, `KEY_FORMAT_VERSION = 21`, wire contracts or plugin bundles. The added fixtures use temporary homes and isolated roots, not real user installs. No new installer write path. Step 6c: this delta changes CLI admission and installer validation, not the daemon scheduler, stores, hooks or delivery. No benchmark dispatched here.

Keep the PID and registration checks through the last pre-signal census. Preserve the existing wait budget, the 10 s minimum request window and the single admission per file. The coordinator owns final CI verification and landing. No release or cutover authorized by this review.
