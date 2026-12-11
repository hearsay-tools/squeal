# Wave 2c re-review: PASS

Candidate: `e63d8d64df01caeae17c8d0a9d7951311a798252`, branch `cand/032w2c`.
Repair delta: `b02a287c05..e63d8d64df`. Scope: B1, N1 and N2 from `wave-2c.md`, plus regressions in this delta.
Verdict: **PASS**, zero blockers, one proven nonblocking residual note (N3). B1's original failure and N1 are fixed; N2 is resolved by the coordinator's explicit Node 26 rule. No candidate code changed.

## Verification

The checks ran against the candidate's tracked content, clean before and after verification. Build outputs advanced Squeal's revision without changing tracked files. `squeal` below means `~/.codex/plugins/data/squeal-hearsay/bin/squeal`.

| Command or evidence | Actual result |
| --- | --- |
| `git rev-parse HEAD`; `git status --short` | Requested candidate above; clean |
| `pnpm install --frozen-lockfile` | Exit 0 |
| `squeal hold -- pnpm run lint` | Exit 0; 5,248 files checked, three warnings and two informational diagnostics in unchanged files |
| `squeal hold -- pnpm run typecheck`; `squeal hold -- pnpm run build` | Both exit 0; tracked tree and `plugins/*/dist` unchanged |
| From `rust/`: `nice ~/.cargo/bin/cargo build --locked -p squeal-presence --example host-probes -j 2` | Exit 0, development example built in 19.34 s |
| With `SQUEAL_HOST_PROBES_BIN=$PWD/rust/target/debug/examples/host-probes`: `squeal hold -- timeout 600 pnpm exec vitest run test/contracts/host-probes/host-probes.test.ts --maxWorkers=2` | Node 26.13.0: four tests passed, 1.05 s |
| Same command with `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH` | Node floor 22.19.0: four tests passed, 1.05 s |
| Same command on Node 24.21.0 with `-t 'reads permit records'` | One passed, three deliberately filtered out, 657 ms |
| `timeout 30 node --import tsx /tmp/squeal-wave2c-r2-repro.mjs`, also on Node 22.19.0 and 24.21.0 | Original B1/N1 recipes replayed through actual TS functions and the official Rust example; outputs below. Same scratch files and live holder process for both implementations |
| `squeal checks`; final `squeal status --wait 60000 test/contracts/host-probes/host-probes.test.ts` | Revision 23: selected file current, no known failures; whole worktree two of 2,826 files unknown. The custom-binary runs above establish executed live comparisons; an ordinary daemon result can skip them without that variable |
| `git diff --quiet b02a287c05..HEAD -- src`; `git diff --check` | Exit 0; TS runtime unchanged |
| `gh run list --branch cand/032w2c`; exact-head job details and logs | Rust [48895758014](https://github.com/hearsay-tools/squeal/actions/runs/48895758014) passed on Ubuntu x64, Ubuntu arm64 and macOS 26, including the new repository-id and record cases. Rust parity [48895758048](https://github.com/hearsay-tools/squeal/actions/runs/48895758048) passed, 59 CLI tests and four host tests. Private material [48895757970](https://github.com/hearsay-tools/squeal/actions/runs/48895757970) passed |

No local full suite was run or requested. Full TS CI [48895757964](https://github.com/hearsay-tools/squeal/actions/runs/48895757964) was still running at the last observation: unverified, not a finding. No new benchmark evidence was supplied; the original review's missing comparison remains unverified. Throwaway probe source was removed before committing.

## Original findings

### B1: fixed for the reported permission failure [proven]

`rust/crates/squeal-presence/src/host/slot.rs:143` now checks whether the repository-id directory can be created and whether its draft directory permits writing and searching. `rust/crates/squeal-presence/src/sys.rs:61` uses `access(W_OK | X_OK)` without writing. Its `CString` outlives the one libc call; embedded NUL rejects the path.

Replayed the original recipe as a non-root user: create a readable id `0123456789abcdef\n`, resolve its slot, hold `slow.lock` in another process with holder `(123, "wt", 456)`, and change only `<commonDir>/squeal` from `0700` to `0500`. Compare real `slowSlotDirOf` followed by `heldPermits` (catch to `null`) with `HostProbes::slow_slot_permits(1.0)`.

| Mode | TS | Rust |
| --- | --- | --- |
| `0700` | Holder pid 123, worktree `wt`, since 456 | Same |
| `0500` | `null` | `null` |

Equal on Node 22.19, 24.21 and 26.13. The live contract adds this held-permit case, missing common dir below a nonwritable parent, missing id in a nonwritable `squeal` directory, and a writable `squeal` directory below a nonwritable parent. It asserts the expected states, including root's different permission behavior. Rust tests also cover an id that is a directory, a dangling **id** link and a common dir that is a file.

The stronger claim that every read-detectable throw is covered has the N3 exception below. `rust/crates/squeal-presence/NOTES.md:49` explicitly lists write-only uncertainty: full disk/quota, unsupported hard links, restrictive umask, draft removal failure and races. These limits were not reproduced here. The real/effective uid distinction is documented too. The repair preserves D10's read-only boundary.

### N1: fixed [proven]

`rust/crates/squeal-presence/src/host/permits.rs:202` uses `(-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(&n)`. No absolute value or overflowing arithmetic remains.

Replayed the original SQL through TS `readRecord` and Rust `read_record`:

```sql
CREATE TABLE holder(pid, worktree_id, since);
INSERT INTO holder VALUES(-9223372036854775808, 'wt', 2);
```

Both return `{"kind":"unreadable"}`. With valid holder `(1, 'wt', 2)` and `holding(pid, since, files)` containing `(-9223372036854775808, 2, '[]')`, both return `{"kind":"holder","pid":1,"worktreeId":"wt","since":2}`, without files. Equal on all three Node versions; Rust no longer exits 101. Both paths are now in the contract and Rust tests.

### N2: resolved by accepted Node 26 behavior [proven]

The coordinator explicitly selected whole NUL-containing SQLite TEXT, as Node 26 reads it. `rust/crates/squeal-presence/NOTES.md:52` records this choice; Rust preserves the text.

For `INSERT INTO holder VALUES(1, CAST(x'610062' AS TEXT), 2)`, actual worktree ids are:

| Reader | Output |
| --- | --- |
| Node 22.19.0 TS | `"a"` |
| Node 24.21.0 TS | `"a\u0000b"` |
| Node 26.13.0 TS | `"a\u0000b"` |
| Rust | `"a\u0000b"` |

`test/contracts/host-probes/host-probes.test.ts:352` selects expectations **by version, not capability probe**. Node major 26 or later must give whole text; exactly 22.19.0 must give cut text; other versions accept either measured form. It therefore does not assume a transition point within Node 24 and will not fail merely because an intermediate version changes between these forms. The Node 24.21 targeted test passes. Rust is always required to give whole text. This deliberately documents a floor-version difference rather than claiming equality there.

## New note

### N3 [proven, nonblocking]: dangling directory links are classified as creatable

`rust/crates/squeal-presence/src/host/slot.rs:168` follows symlinks with `metadata`. A dangling directory link yields `NotFound`; lines 170 to 174 then treat it as a missing directory below a writable parent. `repository_id` reports `WouldDraw` although TS's recursive directory creation throws.

Concrete recipe, under writable scratch directories and default repository scope:

1. Make `<root>/repo.git` a symlink to nonexistent `<root>/missing`, and use `<root>/repo.git` as `commonDir`.
2. Separately, make a real `<root>/repo.git`, with its `squeal` entry a symlink to nonexistent `<root>/missing-squeal`.
3. In each state compare the same real TS slot functions (catch to `null`) with the Rust example query `{"op":"slowSlotPermits","commonDir":"<root>/repo.git","permits":1}`.

Actual output on Node 22.19, 24.21 and 26.13: **TS `null`, Rust `[]`** in both states. This distinguishes unavailable from known empty and is detectable without writes. The original implementation also returned empty on these `NotFound` paths, so the repair did not introduce the mismatch. No ordinary producer of this dangling-link layout was established. Under this bounded re-review it is a residual note, not a new blocker.

**Should-fix, 032-16 owner:** use `symlink_metadata` to distinguish an absent entry from a dangling link before deciding a directory can be created. Add both directory-link cases alongside the existing dangling-id-link test, and add live TS/Rust comparisons requiring `null`. Qualify NOTES.md's exhaustive claim until covered.

## What fits and assembly input

The delta adds no TS runtime changes or probe writes. The original permission blocker is closed; the safe-integer repair handles both holder and files-stamp paths. The four live tests execute with the supplied binary and compare the same states. No new regression was proven in the repair delta.

032-08 must retain the original review's `None` versus `Some([])` distinction. Keep the documented write-only prediction limits and N3 explicit; the probe cannot promise exact answers for every filesystem failure. Assemble the existing policy and host seams as already reviewed, and verify assembled `status --json` parity and the live-store smoke read there. The remainder of Wave 2c was not re-reviewed.

## Addendum: e9136e15f0

**PASS stands.** Bounded confirmation of `c93ffdb564..e9136e15f044ad97511cd5e8d3add7b082d6e246`: only three comment lines and one entry in `test/version-sensitive.txt` changed. The earlier pending full CI run 48895757964 finished with Node 22 shard 4/6 failing the missing version-sensitive entry. This commit repairs that omission; no other review scope was reopened.

`test/version-sensitive.txt:306` supplies the exact contract path required by its `process.versions.node` reads. Under the documented case-insensitive substring rule, the entry selects only `test/contracts/host-probes/host-probes.test.ts`, not its helpers or other contracts. CI's Node 24 and 26 jobs pass these list entries to Vitest (`.github/workflows/ci.yml:163` and `:203`); neither job supplies `SQUEAL_HOST_PROBES_BIN`. The contract's outer `describe.skipIf` therefore skips all four tests. Its imports also load successfully on both versions. Live parity remains the separate workflow's binary-enabled responsibility.

Verification at clean `e9136e15f0`, using `squeal hold --` for the targeted runs:

| Command | Actual result |
| --- | --- |
| `env -u SQUEAL_HOST_PROBES_BIN timeout 600 pnpm exec vitest run test/contracts/host-probes/host-probes.test.ts --maxWorkers=2`, with PATH selecting each Node | Node 24.22.1: one file, four tests skipped, exit 0 (575 ms). Node 26.13.0: one file, four tests skipped, exit 0 (712 ms) |
| `timeout 600 pnpm exec vitest run test/version-sensitive.test.ts --maxWorkers=2`, Node 22.19.0 | One file, seven tests passed, exit 0 (670 ms) |
| `squeal status --wait 60000 test/version-sensitive.test.ts test/contracts/host-probes/host-probes.test.ts` | Revision 25: host contract current; version-list guard unknown because its runner key was unavailable. The explicit floor-Node run above supplies that guard's evidence. No known failures; whole worktree 324 of 2,826 files not current |

No candidate code edits or full suite run. Exact-head full CI 48899023357 and parity CI 48899023568 were still running at observation; those results remain unverified. No new finding.
