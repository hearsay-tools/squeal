# Wave 2d round 2 review: FAIL

Candidate: `ece27ce5cac6c5e5c452742097da7f991bc96b7a`, `cand/032w2d`.
Repair delta: `d0c2072cb9..ece27ce5ca`, four repair commits.
Verdict: **FAIL**, one remaining proven blocker, B1. B2 is fixed. One
nonblocking test robustness note, N1. No product code changes.

This re-review covers B1, B2, regressions in the repair delta and the shared
files explicitly named in the brief. The original review's settled assembly,
ownership and lifetime conclusions remain in force.

## Verification

Linux, Node 26.13.0 and pnpm 12.15.0 unless stated otherwise. Fetch and
detached checkout confirmed the requested full candidate SHA. Verification
ran on that candidate's product content; temporary probes were removed.
Tracked product files and `plugins/*/dist` remained unchanged after build.
Only this findings file is committed. `squeal` below means
`~/.codex/plugins/data/squeal-hearsay/bin/squeal`.

| Command or evidence | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0; lockfile up to date |
| `pnpm run lint` | Exit 0; 5,257 files checked; three warnings and two informational diagnostics in unchanged files |
| `pnpm run typecheck`; `pnpm run build` | Both exit 0; no tracked build drift |
| From `rust/`: `nice ~/.cargo/bin/cargo build --locked -p squeal-cli -j 2` | Exit 0; rebuilt candidate binary, 6.59 s |
| From `rust/`: `nice ~/.cargo/bin/cargo fmt --check` | Exit 0 |
| From `rust/`: `nice ~/.cargo/bin/cargo clippy --locked -p squeal-status -p squeal-sections -p squeal-presence -p squeal-store -p squeal-policy -p squeal-states -p squeal-cli --all-targets -j 2 -- -D warnings` | Exit 0 |
| From `rust/`: `nice ~/.cargo/bin/cargo test --locked -p squeal-status --lib -j 2` | Four passed |
| From `rust/`: `nice ~/.cargo/bin/cargo test --locked -p squeal-store --test tolerance -j 2` | Nine passed, including read-only and busy-budget checks |
| From `rust/`: `nice ~/.cargo/bin/cargo test --locked -p squeal-presence --test golden -j 2` | One passed, reproducing every golden line |
| Temporary `test/contracts/cli/zz-review-r2.test.ts`, through `squeal hold -- timeout 600 pnpm exec vitest run test/contracts/cli/zz-review-r2.test.ts --maxWorkers=2` | Two probe tests passed, 30.51 s: independent error and transient WAL-lock replays. The harness records byte differences, including B1 below; this does not assert every error matched |
| Same temporary probe on Node 22.19, `-t 'unavailable\|scheduling'` | Two passed, one skipped, 18.10 s. Original errors matched; emoji JSON still differed. Controlled scheduling probe established N1 |
| `squeal hold -- env SQUEAL_BIN=$PWD/rust/target/debug/squeal timeout 600 pnpm exec vitest run test/contracts/cli/cli.parity.test.ts test/contracts/cli/zz-review-r2.test.ts -t 'unavailable\|malformed-run\|missing-runs-table\|unknown-trigger\|unreadable-head\|store-locked' --maxWorkers=2` | Seven passed, 71 skipped, 11.45 s: six repair parity cases and the expanded independent error probe |
| `squeal hold -- env SQUEAL_BIN=$PWD/test/contracts/cli/squeal-ts.sh SQUEAL_BIN_KIND=typescript timeout 600 pnpm exec vitest run test/contracts/cli/cli.parity.test.ts -t 'malformed-run\|missing-runs-table\|unknown-trigger\|unreadable-head\|store-locked' --maxWorkers=2` | Six passed, 69 skipped, 10.31 s |
| Same six Rust parity cases with `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH` | Six passed, 69 skipped, 9.53 s; expected experimental SQLite warning |
| `squeal checks`; `squeal status --wait 60000 rust/crates/squeal-status/src/open.rs test/contracts/cli/status-holds.ts test/contracts/cli/status-cases.ts` | Revision 38: four selected TS files current, no known failures; whole worktree one unknown of 2,826, nothing pending. Exit 3 because Rust has no TS test closure; direct Rust checks supply that evidence. Normal parity daemon runs omit binary execution; explicit runs above supply it |
| Final `squeal status --wait 60000 test/contracts/cli/status-holds.ts test/contracts/cli/status-cases.ts` after writing this review | Revision 39: four selected files current, no known failures, exit 0; one unknown of 2,826 worktree files, nothing left running |
| Exact-head [Rust CI 48912464578](https://github.com/hearsay-tools/squeal/actions/runs/48912464578) | Passed on Ubuntu x64, Ubuntu arm64 and macOS 26 |
| Exact-head [Rust parity 48912464604](https://github.com/hearsay-tools/squeal/actions/runs/48912464604), [Private material 48912464533](https://github.com/hearsay-tools/squeal/actions/runs/48912464533) | Both passed |

Full [TS CI 48912464598](https://github.com/hearsay-tools/squeal/actions/runs/48912464598)
was still running at observation. Its Node 22 shards and Node 24/26 jobs
were pending completion. This is unverified, not a finding. No local full
suite was run or requested. The original review's live-store performance
evidence is unchanged; no new paired boat.dev benchmark was supplied for
the repair, so that comparison remains unverified.

## Finding status

| Finding | Status | Independent evidence |
| --- | --- | --- |
| B1, unavailable diagnostics | **Partially fixed; OPEN, proven blocker** | Original malformed-run, missing-runs-table and unreadable-HEAD reproductions now byte-match. Unknown-trigger also matches. Two remaining diagnostic failures below |
| B2, optional-store retry | **FIXED, proven** | Original WAL contention reproduction now omits lint on both sides after about 1 s. The code section and both forms of `squeal code` also match |

## B1 [proven, open]: diagnostic rendering still changes public bytes

Spec 032 goal 4 and D7 require byte-identical stdout and exit code. The
brief also requires JavaScript types end to end and names malformed
`runs.test_files` as a thrown-error path. Both failures below return
`available: false`, `reason: "store-unreadable"`, exit 1 on each side.
Neither has an allowed gap. These are remaining cases of B1, not a new
assembly review.

### JSON diagnostics lose a lone surrogate

`rust/crates/squeal-status/src/open.rs:97` formats the scanner's `JsString`
through `Display` into a Rust `String`. `JsString::Display` is deliberately
lossy (`rust/crates/squeal-json/src/string.rs:198`). The surrounding
`js_text`, `thrown` and `Unavailable.message` interfaces also require Rust
strings (`open.rs:20`, `open.rs:85`, `open.rs:92`).

Reproduce the original malformed-run fixture independently: call `seed()`,
start run `r` at `NOW - 1000` through `store.runs.start`, close the store,
then execute:

```sql
UPDATE runs SET test_files = '💥' WHERE id = 'r';
```

Run the rebuilt Rust binary and real TS `main()` in a subprocess on those
same stores with `status --json` and pinned `NOW`. Actual JSON lines:

```text
TS:   "message": "status unavailable, store unreadable: SyntaxError: Unexpected token '\ud83d', \"💥\" is not valid JSON"
Rust: "message": "status unavailable, store unreadable: SyntaxError: Unexpected token '�', \"💥\" is not valid JSON"
```

The stdout first differs at byte 161, line 5: 200 bytes in TS, 197 in Rust.
This reproduces on both Node 26.13 and 22.19. The SQLite TEXT itself is
well-formed UTF-8. V8 quotes one UTF-16 code unit as the unexpected token,
creating the lone surrogate during error construction. The existing
scanner preserves it correctly; the new caller loses it.

Keep the diagnostic as `JsString` through prefix concatenation and the
unavailable object until JSON serialization. Convert to UTF-8 only where
TypeScript does, such as a text output sink. Add this malformed-run CLI
case; retaining raw JSON text alone is insufficient.

### SQLite prepare errors include Rust-only query context

`rust/crates/squeal-status/src/open.rs:105` assumes every rusqlite error's
`Display` is `sqlite3_errmsg`. `rusqlite::Error::SqlInputError` appends the
SQL and offset. The missing-table case exercises a separate custom branch,
so it cannot catch this.

On a fresh `seed()` store, with the same in-flight run `r`, close the store
and execute:

```sql
ALTER TABLE runs RENAME COLUMN worktree_id TO hidden_worktree_id;
```

Leave `user_version` unchanged. The runs query now fails on both sides.
Actual decoded `message` values, with newlines shown as `\n`:

```text
TS:   status unavailable, store unreadable: Error: no such column: worktree_id
Rust: status unavailable, store unreadable: Error: no such column: worktree_id in SELECT id, revision, test_files, started_at FROM runs\n         WHERE worktree_id = ?1 AND end_state IS NULL AND started_at >= ?2\n         ORDER BY started_at, rowid at offset 69
```

Node 26.13: stdout first differs at byte 164, line 5, 168 versus 351 bytes.
This is the same B1 native-SQLite error class the repair intends to map.
Extract `SqlInputError.msg` for this variant rather than its `Display`,
retain the `SqliteFailure` message handling, and add a real prepare-error
CLI case. Keep the error category and exit code unchanged.

## B2 [proven, fixed]: optional-store budgets and locked code

`rust/crates/squeal-store/src/read.rs:36` defines `ReadOptions::ONCE` as
zero retry and a 1,000 ms busy timeout. Both optional sections call it
(`squeal-sections/src/lint/mod.rs:55`, `squeal-sections/src/code.rs:56`).
Main-store defaults remain five seconds; the repair does not move the
presence probe outside its retry closure.

Replay of the original reproduction: `codeLintRecipe()`, retain the
store's WAL mode, take `PRAGMA locking_mode=EXCLUSIVE; BEGIN EXCLUSIVE`
on another connection, and close that connection 2,500 ms after starting
each command. Rust runs asynchronously; TypeScript's real `main()` runs
in process so Node startup consumes none of the read budget. Full stdout
buffers and exit codes match in all four probes:

| Command and locked store | TS | Rust |
| --- | --- | --- |
| `status --json`, lint | `lint` omitted; exit 0; 1,022 ms | Same; 1,014 ms |
| `status --json`, code | `code` omitted; exit 0; 1,009 ms | Same; 1,012 ms |
| `code --json`, code | `{"v":1,"available":false,"message":"The code store cannot be read."}`; exit 1; 1,004 ms | Same formatted JSON bytes; 1,007 ms |
| `code`, code | `The code store cannot be read.\n`; exit 1; 1,003 ms | Same; 1,007 ms |

The standalone code change at `squeal-cli/src/code.rs:143` replaces an
equivalent literal options value. It preserves behavior under contention.

## N1 [proven fixture limitation; plausible CI flake]: lock timing is bounded by scheduling

`test/contracts/cli/status-holds.ts:44` starts its three-second timer in
the holder after writing `ready`. The test's process observes that marker
before it starts either reader (`cli.parity.test.ts:33`). The lock cases
use neither `locale` nor `ownProcess`, so TS's oracle runs in process and
gets the same 1,000 ms SQLite budget. That fixes the original reproduction's
tsx-startup problem. The TS wrapper self-check still has process startup
cost on its binary side.

The two-second margin is useful, but it does not guarantee both readers
reach the store under the lock on a loaded runner. Controlled reproduction
on Node 22.19, using the candidate's holder and repaired binary: after the
first `holdOptionalStore("lint")` returns, pause the test process for
3,200 ms with `Atomics.wait`, then run Rust. Take a new holder for TS and
run TS immediately, just as the parity harness does. Actual result:

```text
TS:   lint key absent; exit 0
Rust: lint key present, files = 1, failing = 1; exit 0
stdout: differs at byte 3469 (3472 vs 3710 bytes)
```

This models descheduling, not a product bug or an observed CI failure.
Both implementations are correct for when they read. A delay on both
sides can instead let both read the unlocked section and pass without
testing B2. The harness currently asserts only equality, not that the
intended locked state was exercised.

Record holder release and command completion times, require both outputs
to omit the locked section, and classify rounds whose lock expires before
the reader can exercise its timeout as fixture-inconclusive. A parent
acknowledgement before starting the timer would also remove the delay
between publishing and observing `ready`. Preserve a test that actually
distinguishes the unwanted five-second retry. N1 is nonblocking because
the independent B2 replay establishes the product fix.

## What fits and inputs for the next repair

- The new `StoreError::Json` and `Snapshot::json` preserve raw text without
  changing successful parsed values. The one-line reads in states,
  revisions, imports and presence use that common path. No new numeric
  conversion or store write is introduced.
- The V8 scanner and errno formatter are reused through public exports;
  there is no duplicate scanner or new dependency. `FsCall` carries the
  syscall, path and original source while retaining the outer error kind.
  Known callers propagate it; unreadable HEAD now byte-matches, and its
  unjustified gap is removed.
- The remaining three listed gaps are unchanged. The documented deleted-root
  race has no deterministic reproduction here; the loader-prevented glob
  exception was already settled in round 1. Neither is used to waive B1's
  deterministic failures.
- Repair B1 at the renderer: keep `JsString` through JSON output and extract
  native SQLite messages per error variant. Add the two concrete cases
  above. Keep B2's optional-store settings and the main retry unchanged.
- Wave 3 must preserve the repaired unavailable object and optional-section
  omission. The original review's daemon policy ownership and second
  states-read inputs still apply; this delta changes neither lifetime.
