# Wave 10d-B R2: Git gate and peer admission

**Verdict: PASS `4be5dc681383aba9d7708d660c59e480c874b66f`.** 0 blockers, 0 should-fix, 0 nits. B1 and S1 closed. Narrow re-review of [R1](wave-10d-b.md) against the [repair brief](../tasks/wave-10d-b-repair.md).

## Verification

Clean checkout of `cand/032w10d-b-r2`. Commands and output excerpts before writing this review:

```text
export GIT_NO_REPLACE_OBJECTS=1 PATH="$HOME/.cargo/bin:$PATH"
git rev-parse HEAD
4be5dc681383aba9d7708d660c59e480c874b66f
git diff --shortstat 73ea9d2432..HEAD
6 files changed, 216 insertions(+), 27 deletions(-)
git diff --check 73ea9d2432..HEAD
# exit 0, no output
git log --format='%h' --name-status 73ea9d2432..HEAD
4be5dc6813
M rust/crates/squeal-daemon/src/service/hooks/peer_fast.rs
M rust/crates/squeal-daemon/tests/service/fast/peer_clock.rs
M rust/crates/squeal-daemon/tests/service/fast/peer_git.rs
85d4b898e2
M rust/crates/squeal-daemon/tests/hook_presence/git_stub.rs
e524551cfa
A docs/specifications/032-rust-core/tasks/wave-10d-b-repair.md
6d51706745
A docs/specifications/032-rust-core/reviews/wave-10d-b.md
git diff --stat e524551cfa..HEAD
4 files changed, 79 insertions(+), 27 deletions(-)
node -v
v26.13.0
pnpm install --frozen-lockfile
Done in 207ms using pnpm v12.15.0
pnpm run lint 2>&1 | tail -15; echo "lint ${PIPESTATUS[0]}"
Checked 5519 files in 1964ms. No fixes applied.
Found 3 warnings.
Found 2 infos.
lint 0
GOMAXPROCS=2 pnpm run typecheck && GOMAXPROCS=2 pnpm run build && git status --short
# exit 0, clean tree
sq=$HOME/.codex/plugins/data/squeal-hearsay/bin/squeal
"$sq" checks
# default tests after edits, no Rust suite
"$sq" status --wait 60000 $(git diff --name-only 73ea9d2432..HEAD -- rust)
# twice: exit 3, no test file's closure holds any of the four paths
"$sq" status --wait 60000
Returned on quiet: the edits since revision 0 affect no test file, at revision 10 after 1.3 s
# Known failures: 0; not current: 2 of 2900 test files (2 unknown); 0 running, 0 queued
```

The unknowns were `test/bench/paired-report.test.ts` and `test/checkout/left-under.test.ts`. No local full suite. Darwin check of the entire fixture, not just its imports:

```text
git grep -nE 'mkfifoat|rustix|::linux|unsafe|cfg\(' HEAD -- rust/crates/squeal-daemon/tests/hook_presence/git_stub.rs
# exit 1, no matches
cd rust
rustc -V
rustc 1.100.1 (20ddd0171 2026-11-25)
cargo fmt --check
# exit 0
rustc --edition 2024 --target aarch64-apple-darwin --crate-type lib --emit metadata -A dead_code -D warnings -F unsafe-code -o "$(mktemp -d)/git_stub.rmeta" crates/squeal-daemon/tests/hook_presence/git_stub.rs
# exit 0, no diagnostics
```

An initial `-o /dev/null` failed because rustc could not create a temporary directory under `/dev`. The successful check above type-checked without linking.

### CI evidence

```sh
gh run list --commit "$(git rev-parse HEAD)" --json databaseId,name,status,conclusion
for id in 50271324637 50271324532 50271324533 50267910472; do
  gh run view "$id" --json name,headSha,headBranch,attempt,status,conclusion,jobs --jq '[.name,.headSha,.headBranch,.attempt,.status,.conclusion,(.jobs[]|[.databaseId,.name,.status,.conclusion])]'
done
```

All attempt 1:

- Rust `50271324637`: success on macOS 26 `155054177975`, Ubuntu ARM `155054178344` and x64 `155054178431` at `4be5dc6813`.
- Rust parity `50271324532`: all six jobs succeeded on `4be5dc6813`.
- Private material `50271324533`: success on `4be5dc6813`.
- CI `50267910472`: success on **R1** `73ea9d24322c59e26d3a49693a6dca21a181446b`, including all six Node 22 shards. Not an R2 full-suite result. No `CI` run listed for R2. The only changes are under `rust/` and non-probe `docs/`, excluded by `.github/workflows/ci.yml` (032 D2).

I checked the three Cargo job logs, not just the workflow conclusions:

```sh
for job in 155054177975 155054178344 155054178431; do
  gh api --allow-escape-sequences "repos/hearsay-tools/squeal/actions/jobs/$job/logs" | grep -E 'Run cargo (test|clippy)|slow_record_cannot_invalidate_fast_during_git|git_timeout_retains_mark|rowless_first_print_holds_equal_print_holds_second_edit_clears|scoped_git_outside_private_authority_and_legacy_compare_inside_it|git_releases_the_peer_and_rechecks_after_the_only_probe|peer_is_available_at_git_probe_entry'
done
```

macOS 26 output (timestamps and repeated child line omitted). Both Ubuntu logs also show all six `ok`:

```text
Run cargo clippy --locked --features squeal-daemon/daemon-allocator --all-targets -- -D warnings
Run cargo test --locked --features squeal-daemon/daemon-allocator
test launch::entry::slow_record_cannot_invalidate_fast_during_git ... ok
test service::faults::hooks_test::driver::fast::history::peer_fast::git::git_releases_the_peer_and_rechecks_after_the_only_probe ... ok
test service::faults::hooks_test::driver::fast::history::peer_fast::git::peer_is_available_at_git_probe_entry ... ok
test history_presence::scoped::scoped_git_outside_private_authority_and_legacy_compare_inside_it ... ok
test hook_presence::marks::git_timeout_retains_mark ... ok
test hook_presence::marks::rowless_first_print_holds_equal_print_holds_second_edit_clears ... ok
```

## Blockers

None. **B1 closed (032-329).** `tests/hook_presence/git_stub.rs:3-8,56-74` uses only std, including Unix permissions. It checks `mkfifo -m 600` on the scratch path before opening both ends. Spawn failure surfaces the OS error. Nonzero exit reports the path, status and stderr. No Apple skip, unsafe code or dependency change.

The shell opens fd 3 **before** `entered` (`git_stub.rs:26-33`). The real driver still caps the print at one second (`src/hook_presence/tree.rs:15`). The short contender expires without a grant. The armed Slow dispatch writes `release` only on `WouldBlock` and checks Fast already cleared the mark at its sole grant (`tests/launch/entry.rs:244-263`, `tests/launch/order.rs:16-49`). The never-released control still requires `waiting` alone, STOP, elapsed time in `[1 s, 2 s)` and the old mark bytes (`tests/hook_presence/marks.rs:147-162`).

## Should-fix

None. **S1 closed (032-330).** The only source edit is the two-line `#[cfg(test)]` tap after `admit_with` returns and immediately before `progress.probe` (`src/service/hooks/peer_fast.rs:134-150`). The one-shot thread-local gate preserves a pending Reentry request through Entry. Both channel waits are bounded at eight seconds (`tests/service/fast/peer_clock.rs:123-141`, `peer_git.rs:57-65`). Entry stops before the one-second subprocess clock starts (`src/stop_facts/tree.rs:16-17`); Reentry stops after the probe returns. Neither parks a live Git process.

`peer_git.rs:38-99` checks the status marker is absent at Entry and present at Reentry. At each stop it completes a real peer operation before releasing Fast. Under explicit lifecycle exclusion the same RecordWait admission must return Busy, then succeed outside it. Prompt must cause Conflict with no idle state; RecordWait must yield Silent with a recorded handoff. Every case requires exactly `status\n`. This proves availability at the requested call boundary, not by inferring it from a later successful reentry.

## Nits

None.

## What fits

The two context documents preceded both repair commits. Only the four authorized Rust files changed in the repair. No production behavior, time limit, frozen surface, parity comparator, manifest or lockfile changed. No new step 6c benchmark input: fixtures and a test-only tap, not a shipping hook change.

## Closeout

The coordinator relayed Linux boat.dev worker evidence for the repairs: 50/50 parallel runs of each of the six focused tests, both default and allocator workspace Clippy with `-D warnings` passing (existing default-only `squeal-status` manifest notice), and a held-lock mutation failing Entry while Reentry still passed. These are not independent local reruns.

The macOS 26 condition for 032-333 is met. No further repair requested. This review covers the pinned candidate only. A changed landing SHA needs fresh review and CI under process step 6.
