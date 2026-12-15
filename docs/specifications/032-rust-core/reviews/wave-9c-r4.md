# Wave 9c R4 review: PASS

**0 blockers, 0 should-fix, 0 nits.** [R3](wave-9c-r3.md) B2 is closed at `a985551d8ac6e31cfc8b5979cfb0e5c48e998d5b`. All 84 independent CLI comparisons matched. The proof guard retains the observed read without weakening strict bundle decoding.

## Verification on the clean candidate

- `export GIT_NO_REPLACE_OBJECTS=1; git rev-parse HEAD origin/cand/032w9c-r4; git ls-remote origin refs/heads/cand/032w9c-r4` returned the SHA above three times. `git log --oneline 7c2990c0d621c371c5b59ec8511c18dd97b80c0f..HEAD` showed only `37435fe3fd` (R3 review) and `a985551d8a` (B2). `git diff --stat 7c2990c0d6..HEAD`: 4 files, +136/-22. The only other files are `src/codec/mod.rs`, `tests/ci/contracts.rs` and `tests/ci/proof/evidence.rs` under `rust/crates/squeal-ci/`.
- `git diff --shortstat 7741c25d642d4577e26e2f6499ce6d96375b0235..HEAD`: 105 files, +15635/-33. `git diff --check` clean for both ranges. `git status --short` empty after build and probes.
- `pnpm install --frozen-lockfile` completed with pnpm 12.15.0 here and on boat.dev. `pnpm run lint`: 5490 files, 3 warnings, 2 infos, no fixes. `pnpm run typecheck` and `pnpm run build`: exit 0. `pnpm run check:board`: 161 files, 331 open and Triage rows, ok. `pnpm run check:private`: 15635 added lines in 104 files, ok (empty local denylist, rule skipped).
- `squeal checks`; `squeal status --wait 60000 $(git diff --name-only 7c2990c0d6..HEAD) test/contracts/ci/ci.test.ts test/contracts/cli/cli.parity.test.ts`: revision 9, both selected TS files current, no known failures. Exit 3: no verdict for Rust or Markdown. Adding this review at revision 10 left both current. `squeal status --wait 60000` returned on quiet: no affected test files, 1 unknown of 2892 (`test/checkout/left-under.test.ts`). No local full suite. No benchmark trigger in the B2 delta.

On boat.dev, clean shallow checkout at the exact candidate SHA, Cargo 1.100.1, `node -v` and `pnpm exec node -v` verified per cell. `TMPDIR` was a directory, then a symlink to it. Vitest was installed before Cargo tests.

```sh
(cd rust && cargo fmt --check && cargo clippy --locked -j 2 -p squeal-hosts -p squeal-ci -p squeal-cli --all-targets -- -D warnings)
(cd rust && cargo test --locked -j 2 -p squeal-hosts -p squeal-ci -p squeal-cli -- --test-threads=2)
SQUEAL_BIN=$PWD/rust/target/debug/squeal pnpm exec vitest run test/contracts/cli/cli.parity.test.ts
```

| Node | TMPDIR | fmt / Clippy | Rust passed / failed / ignored | CLI parity |
| --- | --- | --- | --- | --- |
| 26.13.0 | real | clean | 207 / 0 / 0 | 277 / 277 |
| 26.13.0 | symlink | clean | 207 / 0 / 0 | 277 / 277 |
| 22.19.0 | real | clean | 207 / 0 / 0 | 277 / 277 |
| 22.19.0 | symlink | clean | 207 / 0 / 0 | 277 / 277 |

### Hosted CI

`gh run list -c $(git rev-parse HEAD)`, `gh run view` and job logs on December 15, 2026 at 08:12 CET (Europe/Warsaw): Private material `49482754608` passed on attempt 1. Rust `49482754730` attempt 3 in progress (Ubuntu x64 and ARM passed, macOS 26 pending). Rust parity `49482754556` attempt 2 in progress. No full TS CI run listed. I requested no hosted reruns.

Earlier failures were in `squeal-daemon`, outside this delta. macOS attempts 1 and 2 failed `slow_enters_during_fast_record_grace_before_end`; attempt 2 also failed `slow_record_cannot_invalidate_fast_during_git`. Rust parity attempt 1 failed `live::proof::linked_worktrees_survive_owner_loss` at `tests/live/proof.rs:104` in the clone daemon step, not `ci proof`.

## What fits: B2 (032-289, D15)

`src/codec/mod.rs:80-95` consumes eight trailer bytes and checks each member's ISIZE and CRC32 before examining the remainder. Only `read_proof_bundle` enables the leading-zero stop (`src/codec/bundle.rs:3-9`). A nonzero remainder must start another valid member. File and ref readers both use this path (`src/proof/mod.rs:97,115,147`). `gunzip` still passes `false`; `read_bundle`, including select and publish, still requires exact EOF. The regressions at `tests/ci/proof/evidence.rs:137-253` and `tests/ci/contracts.rs:32-67` passed in every cell.

I recorded a Vitest read of `data.txt` in a temporary Git repository per Node with private HOME and XDG config. The TS `ci export --with-input-hashes` showed `observed:["data.txt"]`. I split the decoded export at byte 50, gzipped each half, and committed changes to `data.txt` and `other.txt` under R3's `*.txt` ignore. I compared `node --disable-warning=ExperimentalWarning plugins/claude-code/dist/cli/squeal.mjs` with `rust/target/debug/squeal` using absolute paths and:

```sh
ci proof --against "$base" --head HEAD [--export ../in.gz | --export evidence] --json --exit-code --github-output
```

Each input ran as file, explicit ref and automatic `refs/squeal/<base>`. Only the automatic case had that ref. Compared raw stdout, stderr, status and fresh `GITHUB_OUTPUT` bytes. Also asserted guard, paths, verdict, count and output independently. **42/42 matched on each Node** (14 inputs × 3 routes).

| Two-member export variant | Guard | Remaining | Exit | Exact `GITHUB_OUTPUT` (`<base>` is the SHA) |
| --- | --- | --- | --- | --- |
| Append `00` then `gzipSync(empty)`, `00 01`, `00 junk`, `00 00` or `00` | `inputs+export` | `data.txt` | 1 | `proven=false\nmatched_commit=\ndiff_count=1\n` |
| Append `01`, `01 00`, `junk`, `1f`, `1f 00` or `1f 8b`; or remove the last trailer byte, still ending in `00` | `inputs-only` | none | 0 | `proven=true\nmatched_commit=<base>\ndiff_count=0\n` |
| Corrupt the second CRC32 or ISIZE before `00 01` | `inputs-only` | none | 0 | `proven=true\nmatched_commit=<base>\ndiff_count=0\n` |

A scratch Rust helper linked to the candidate `squeal_ci` library called `codec::gunzip` and `codec::read_bundle` directly on both Nodes' exports. Both accepted the unmodified two-member control. Each rejected all 21 variants per Node: the 14 above and second trailers shortened by 2 through 8 bytes.

## Blockers, should-fix and nits

None. No delta reopens B1, B3 or its two adjacent notes, B4 or B5.

## Inputs for the next wave

No B2 repair needed. Keep the zero terminator proof-only and after trailer validation. Retain the strict callers and exact GitHub output checks. The review does not substitute for the coordinator's exact-SHA CI and landing checks.
