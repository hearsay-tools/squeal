# Wave 2d round 3 review: PASS

Candidate: `99bc70ff2a0bf721ab1665dceb5c4f8fda66b547`, `cand/032w2d`.
Repair delta: `fd73e8f1f7..99bc70ff2a`, four commits, rebased onto
`51628c6720` (0.1.803). Verdict: **PASS**, no remaining blockers and no new
findings in this bounded delta. B1 and N1 are fixed. B2 remains closed.

Scope: the two B1 cases remaining in round 2, N1, regressions in this
repair, and CLI parity after the rebase. Earlier settled assembly and
lifetime conclusions remain in force. Only this review is committed.

## Verification

Linux, Node 26.13.0, pnpm 12.15.0 unless stated otherwise. Fetch and
detached checkout confirmed the full candidate SHA. Install, lint,
typecheck and build used clean candidate content. Temporary probes were
removed. Tracked product files and `plugins/*/dist` remained unchanged.
The rebuilt Rust binary reports `0.1.803`.
`squeal` below means `~/.codex/plugins/data/squeal-hearsay/bin/squeal`.

| Command or evidence | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0; lockfile up to date |
| `pnpm run lint` | Exit 0; 5,274 files checked; three warnings and two informational diagnostics in unchanged files |
| `pnpm run typecheck`; `pnpm run build` | Both exit 0; no tracked build drift |
| From `rust/`: `nice ~/.cargo/bin/cargo build --locked -p squeal-cli -p squeal-presence --example host-probes -j 2`, then `nice ~/.cargo/bin/cargo build --locked -p squeal-cli -j 2` | Both exit 0; rebuilt example and CLI |
| From `rust/`: `nice ~/.cargo/bin/cargo fmt --check` | Exit 0 |
| From `rust/`: `nice ~/.cargo/bin/cargo clippy --locked -p squeal-status -p squeal-store -p squeal-cli --all-targets -j 2 -- -D warnings` | Exit 0 |
| From `rust/`: `nice ~/.cargo/bin/cargo test --locked -p squeal-status -p squeal-store --lib -j 2` | Four status tests and nine store tests passed |
| `squeal hold -- env SQUEAL_BIN=$PWD/rust/target/debug/squeal SQUEAL_HOST_PROBES_BIN=$PWD/rust/target/debug/examples/host-probes timeout 600 pnpm exec vitest run test/contracts/cli/ test/contracts/host-probes/host-probes.test.ts --maxWorkers=2` | Six files, 96 tests passed, 20.39 s. Includes the 94 CLI/host checks and two temporary independent B1/N1 probe tests; existing `KNOWN` verdicts included |
| `squeal hold -- env PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH SQUEAL_BIN=$PWD/rust/target/debug/squeal timeout 600 pnpm exec vitest run test/contracts/cli/cli.parity.test.ts test/contracts/cli/zz-review-r3.test.ts -t 'independently replays B1\|surrogate\|renamed-runs-column\|store-locked' --maxWorkers=2` | Node 22.19: five passed, 74 skipped, 9.57 s; independent B1 replay plus four selected parity cases; expected experimental SQLite warnings |
| `squeal hold -- env SQUEAL_BIN=$PWD/test/contracts/cli/squeal-ts.sh SQUEAL_BIN_KIND=typescript timeout 600 pnpm exec vitest run test/contracts/cli/ --maxWorkers=2` | After probe removal: four files, 90 tests passed, 28.44 s |
| `squeal checks`; `squeal status --wait 60000 test/contracts/cli/status-holds.ts test/contracts/cli/status-cases.ts test/version-sensitive.test.ts` | Final revision 51: four selected files current, no known failures, exit 0; one unknown of 2,838 worktree files, nothing left running |
| Exact-head [Rust CI 48946648741](https://github.com/hearsay-tools/squeal/actions/runs/48946648741) | Passed on Ubuntu x64, Ubuntu arm64 and macOS 26 |
| Exact-head [Rust parity 48946648743](https://github.com/hearsay-tools/squeal/actions/runs/48946648743), [Private material 48946648721](https://github.com/hearsay-tools/squeal/actions/runs/48946648721) | Both passed |

Full [TS CI 48946648677](https://github.com/hearsay-tools/squeal/actions/runs/48946648677)
was still running at observation: Node 22 shards and Node 24/26 jobs had
not completed. That evidence is unverified, not a finding. No local full
suite was run or requested. No new paired boat.dev benchmark was supplied;
the earlier live-store performance evidence is unchanged.

Squeal separately ran the temporary probe on its remote, where the ignored
local Rust binary was absent: its subprocess returned no exit code or
stdout. The probe's Node-version reference also temporarily failed the
version-sensitive-list check. These were review-harness effects. Both probe
failures resolved after deletion, and the version-sensitive check recovered
to PASS. The binary-enabled local runs above provide the probe evidence.

## Finding status

| Finding | Status | Evidence |
| --- | --- | --- |
| B1, lone surrogate in JSON diagnostic | **FIXED, proven** | Original fresh-seed SQL reproduction now byte-matches TS on Node 26.13 and 22.19, exit 1 |
| B1, SQLite prepare diagnostic | **FIXED, proven** | Original renamed-column reproduction now prints only SQLite's message on both sides, exit 1 |
| B2, optional-store retry | **Remains FIXED** | No budget change in this delta; both live locked-section cases pass on Node 26.13 and 22.19 and through the TS wrapper |
| N1, lock-fixture timing and silent pass | **FIXED, proven** | Acknowledgement starts the timer; expired-lock runs fail as fixture-inconclusive; explicit omission assertion rejects unlocked output |

## B1: independent replays and type seams

`rust/crates/squeal-status/src/open.rs:22` now holds `Unavailable.message`
as `JsString`. The scanner result, `SyntaxError:` prefix, `store unreadable:`
prefix and final unavailable prefix join code units through `concat`
(`open.rs:87`, `open.rs:92`, `open.rs:106`). `to_object` inserts the
`JsString` directly at `open.rs:39`. The policy-facts branch also uses
`concat`, at `open.rs:163`.

Independent replay, using `seed()`, run `r` started at `NOW - 1000`, then
closing the store and executing:

```sql
UPDATE runs SET test_files = '💥' WHERE id = 'r';
```

The rebuilt binary and real TS `main()` subprocess use the same stores and
pinned `NOW`. Both print this JSON line, including the six ASCII bytes of
the surrogate escape:

```text
"message": "status unavailable, store unreadable: SyntaxError: Unexpected token '\ud83d', \"💥\" is not valid JSON"
```

Both stdout buffers are 200 bytes; `differences()` returns `[]`; both exit
1 with reason `store-unreadable`. This holds on Node 26.13 and 22.19.

For the second replay, start a fresh seed and run, close the store, then:

```sql
ALTER TABLE runs RENAME COLUMN worktree_id TO hidden_worktree_id;
```

Both sides now print:

```text
"message": "status unavailable, store unreadable: Error: no such column: worktree_id"
```

Both stdout buffers are 168 bytes; `differences()` returns `[]`; both exit
1 with reason `store-unreadable`, on both Node versions. The SQL and offset
are gone. `squeal-store/src/error.rs:58` extracts `SqlInputError.msg` and
`SqliteFailure(_, Some(message))`; `squeal-status/src/open.rs:114` uses
that result. Its unit test covers both native variants and the fallback.

The two committed cases at `test/contracts/cli/status-cases.ts:76` and
`:82` reproduce these same SQL states. They exercise the exact failures
recorded against round 2. That earlier independent evidence supplies the
failing side; this review did not rebuild the old candidate or repeat the
worker's mutation experiment.

For `squeal code`, source tracing confirms that `Answer::Unavailable`
retains `JsString` and its JSON branch inserts it directly
(`squeal-cli/src/code.rs:189`). Only the plain-text branch calls
`to_string_lossy`, at `code.rs:196`, where Node's UTF-8 stdout would also
replace a lone surrogate. Existing code unavailable/report cases pass in
the full CLI parity run. The policy-facts error path was inspected, not
forced through a config the loader rejects.

The universal unreachability claim for other rusqlite variants is not
established by these tests. Existing imports reads also use typed
`row.get`, for example `squeal-sections/src/imports/reads.rs:91`, alongside
the `ValueRef` readers. The fallback still uses Rust diagnostics. No new
failure caused by that fallback was reproduced in this delta; this pass
does not certify every possible malformed-schema conversion path.

## N1: independent delayed-reader replay

`test/contracts/cli/status-holds.ts:52` waits for the parent's `ack` before
starting the four-second timer. `cli.parity.test.ts:24` wraps each side in
the same hold/release/omission sequence. `status-holds.ts:100` rejects a
run that ended after timer release; `status-holds.ts:109` separately
requires the locked section to be absent.

Reproduce the round-2 scheduling problem with the new holder: create
`codeLintRecipe()`, call `holdOptionalStore("lint")`, pause the parent
4,500 ms with `Atomics.wait`, then run the rebuilt binary. Take a new hold
and run the real TS `main()` immediately in process. Actual output:

```text
TS:   lint key absent; exit 0
Rust: lint key present; exit 0
```

The new fixture rejects the delayed Rust run before parity comparison:

```text
fixture-inconclusive: delayed binary: lint.sqlite's lock was taken at 0 ms and its timer released it at 4004 ms, before the run ended at 4511 ms, so its reader may have read the store unlocked. A loaded host can cause this; so does a reader that waits past its 1,000 ms busy timeout, as the old 5 s retry did.
```

The independent probe also feeds that unlocked output to `omitted`, which
rejects it with:

```text
unlocked output printed `lint` while lint.sqlite was locked
```

The immediate TS run satisfies both guards. Ordinary locked code and lint
cases pass for Rust and the TS wrapper. The oracle remains in process,
without `ownProcess` or locale startup costs.

The fixture does not distinguish an overloaded runner from the old retry;
it reports insufficient timing evidence and fails either one. That is
explicit and preserves the regression signal. It makes no claim that a
loaded CI runner can never produce an inconclusive result.

## Rebase and next-wave inputs

- `git diff 51628c6720..99bc70ff2a -- src/` is empty. The spec-018 source
  changes belong to main. Rust reports 0.1.803; the rebuilt TS wrapper and
  subprocess oracles read the same package version. All CLI cases retain
  their byte/code comparisons after rebase, including version-bearing
  `ignoredConfig` cases. No new gap or weakened comparison was added.
- The repair changes message representation and test synchronization. It
  introduces no new product spawn, store write, retry or transaction
  lifetime. B2's one-attempt optional-store reads remain intact.
- Wave 3 must keep unavailable messages as `JsString` until JSON encoding
  or a deliberate UTF-8 text sink. Future SQLite read paths must classify
  any new error variants explicitly rather than assuming `Display` is
  Node's thrown text.
- The original review's policy lifetime and duplicate states-read inputs
  for the daemon still apply. The existing old-schema and pinned-Node gaps
  remain at their planned waves.

No additional blockers, should-fix findings or nits were established in
the round-3 delta.
