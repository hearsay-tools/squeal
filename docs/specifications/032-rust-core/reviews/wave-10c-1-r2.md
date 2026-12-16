# Wave 10c-1 R2: 032-315 through 032-318

**FAIL 1e396463709f88f01f7130ed8a38a1217709affe**. One proven blocker (R2-B1), zero should-fix, zero nits. Narrow review of [R1](wave-10c-1.md) and its repair delta. B2, B3 and B4 closed. B1 stops the reported source read but now shares a stale oxlint PASS when the config cannot be read safely. This loses a real failure, not a D15 exception.

## Verification

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD` returned the pinned SHA above locally and on a clean Linux x64 boat.dev checkout. `git diff --shortstat 2deb11f611..HEAD`: 36 files changed, 1031 insertions, 96 deletions. `git diff --check` and `git diff --check 2deb11f611..HEAD`: clean. `git status --short`: empty before and after builds.
- `git diff --name-only 2deb11f611 HEAD -- src plugins` and `git diff --diff-filter=A --name-only 2deb11f611 HEAD | grep -E '/tests/[^/]+\.rs$'`: no matches, also from `c69fe7936e`. `git diff 2deb11f611..HEAD -- rust/Cargo.lock`: only `+ "rustix",` for `squeal-lint`, no new crates or versions. Workspace `unsafe_code = "deny"` unchanged.
- `pnpm install --frozen-lockfile` (12.15.0). With `PATH=$HOME/.nvm/versions/node/v$v/bin:$PATH`, `node -v` returned `v26.13.0`, then `v22.19.0`. Each: `pnpm run lint` checked 5500 files, 3 warnings, 2 infos, exit 0; `pnpm run check:board` 161 files, 331 open and Triage rows, ok; `pnpm run check:private` 7570 added lines in 133 files, ok (empty local denylist skipped); `pnpm run typecheck` and `pnpm run build` exit 0.
- `squeal checks`; `squeal status --wait 60000 $(git diff --name-only 2deb11f611..HEAD)` twice: exit 3, no matching test closures. `squeal status --wait 60000` revision 19: known failures 0, running 0, queued 0, 1 unknown of 2893 (`test/checkout/left-under.test.ts`, lookup-only). No full local Vitest run.
- `gh run list -c $(git rev-parse HEAD)` and `gh run view 49834110882 --attempt 1 --log-failed`: Private material 49834110759 passed. Rust 49834110882 Ubuntu x64 and ARM passed. macOS 26 attempt 1 failed in unchanged `squeal-cli/tests/remote/pools.rs:59` (`daemon_owns_sleep_until_settled_and_only_none_falls_back`, socket error 22); no link established to this delta. macOS rerun and Rust parity 49834110731 pending at inspection. No TS full-suite result listed.

From `rust/` on boat.dev, Cargo 1.100.1, each Node first on PATH and `SQUEAL_NODE=$(command -v node)`, `SQUEAL_PEER_NODE` the other executable, `SQUEAL_REAL_HOSTS=1`, `SQUEAL_BIN=$PWD/target/debug/squeal`. Results per Node, all commands exited 0:

```sh
C=~/.cargo/bin/cargo; S=--test-threads=1; T="$C test --locked -j 2"
D="$T -p squeal-daemon --features daemon-allocator"
$C fmt --check
$C tree --locked -p squeal-cli                             # 519 lines, zero forbidden matches
$C clippy --locked -j 2 --features squeal-daemon/daemon-allocator --all-targets -- -D warnings
$C build --locked -j 2 -p squeal-cli --bin squeal
$T -p squeal-scheduler -p squeal-lint -- $S                # scheduler 4+10+10+12+8+1+10, lint 2+55 passed
$D --lib -- analysis:: $S                                  # 1 passed
$D --test store_and_engine -- analysis:: coverage:: warm:: $S  # 14 ignored
$D --test store_and_engine -- --ignored analysis:: coverage:: warm:: $S  # 14 passed
$D --test hooks_and_settlement -- --ignored recorded_stop:: $S          # 10 passed
$D --test hook_process -- --ignored native::analysis:: $S               # 5 passed
```

Tree filter: `grep -E 'squeal-(daemon|engine|code-pass|lint)|openssl|native-tls|aws-lc-rs|tokio|reqwest|hyper'` found nothing. Hook cases: oxlint, ESLint, complexity, live CRAP, pause.

## R2-B1. Proven: unreadable oxlint config bytes disappear from the result key (032-316)

Spec 017 D11 requires the root config and its `extends` closure in the key. Under `rust/crates/squeal-lint/src`, `pass/source.rs:21-32` refuses `..` and links. That is right for sources. But `provider/oxlint/configs.rs:185-191` continues past an unreadable config, `pass/held.rs:48-56` turns an unreadable unlisted input into `None`, and `provider/oxlint/mod.rs:73-74,187-199` omits its held hash. Oxlint itself still uses those bytes. `pass/keys.rs:117-134` therefore keys on absence or the link spelling, and `pass/rekey.rs:193` accepts a result from different rules.

Reproduced on both Nodes with an external scratch driver using `LintPass::new`, `OxlintProvider`, real oxlint 1.90.0 and the candidate rlib. Compared the same driver against `git archive 2deb11f611 rust/crates/squeal-lint/src src/core/lint/provider/oxlint/preload.ts` compiled with `rustc --edition 2024 --crate-type=lib --crate-name=squeal_lint` and the same dependency rlibs. No checkout edits.

1. Per case create two sibling directories `a`, `b`, one shared `LintStore::open_scratch` and the same installed oxlint linked into both `node_modules`. In each put `debugger;` in `a.js`. Enable lint, include only `a.js`. Run A then B with fresh passes, distinct worktree IDs, same Node major and install fingerprint, SHA-1, revision 0. Supply the in-root file blobs, using the literal target spelling for a link.
2. In both roots write `.oxlintrc.json` as `{"extends":["../rules.json"]}`. Before A write `{"rules":{"no-debugger":"off"}}` to the parent `rules.json`; before B change only `off` to `error`. Separately repeat with `.oxlintrc.json -> rules.json` inside each root, and with regular `{"extends":["rules.json"]}` as control.
3. Compare `pass.run(&rev, &lint)` and `db.states(wt, Default::default())` with `node <oxlint>/bin/oxlint --format json --threads 1 -- a.js` in each root. Direct oxlint: A exit 0, B exit 1 `eslint(no-debugger)` in all cases. R2 A: `hits: 0, linted: 1`, Pass. B results on both Nodes:

| Config | R1 B (hits, linted, state) | R2 B (hits, linted, state) |
| --- | --- | --- |
| Parent extends | 0, 1, Fail | 1, 0, **Pass** |
| Linked config | 0, 0, Pending | 1, 0, **Pass** |
| Regular in-root extends | 0, 1, Fail | 0, 1, Fail |

**Repair:** keep non-following reads. Distinguish an unavailable required config or closure input from an absent optional input before cache lookup and publication. If the bytes cannot be proved, report unavailable and neither consume nor store a verdict. Check again after provider work. Add the two-root cases above, including recovery when all inputs become regular in-root files.

## What fits and next inputs

- B1 source cases: descriptor-relative `openat` pins directories with `NOFOLLOW`, nonblocking leaf opens check regular type before reading. Whole-program link segments read only link text. The linked source had unchanged target access time, one unknown with no pending work, then a failure on regular replacement. Linked parents, FIFO, directory, substitution during queue wait and post-oxlint substitution controls passed. This does not prove config provenance.
- B2: both coverage routes attach the pool generation to the Code job. `writer/mod.rs:151-160` increments only after `Committed`, before replying. Dropping tickets for two inserts and a duplicate rollback yielded generation 2 and one follow-up between CRAP snapshots. The owner checks within its 25 ms polling loop, samples before enqueue and retains commits during a read. Active and quiet linked peers went from two pending summaries to two judged failures at revision 0 with one Main run and one coverage key, without refreshing B to wake it.
- B3: only the `mixed` recount seed changed. After `recorded()` retires the owner, the upsert advances the old timestamp by one on conflict. No delivery, payment or cut assertion changed.
- B4: `AnalysisPermit` accounts backlog in `local` and edits in `unleased`, sharing free capacity with offers and handoffs. The part guard spans commit and drops on return, interruption and unwind. With A holding the sole slot, B persisted `queue`, limit 1, remained pending with a wake, then failed after A released. Wait cleared and usage returned to zero.
- Repair R2-B1 before paired work. No benchmark run here. Rows 032-319 through 032-321 still need 500/500 warm inheritance with zero peer runs and a boat.dev pair against unchanged TS 0.1.812 (`ace84ed8f3`) on `ref`, `wt-3`, `wt-6` and `size-l`, using the repaired Rust SHA, not this one.
