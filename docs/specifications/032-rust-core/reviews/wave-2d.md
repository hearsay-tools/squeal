# Wave 2d review: FAIL

Candidate: `4edefc575ed39e09c3adb73c62fb4a54f6814e2d`, `cand/032w2d`.
Range: `6db94b0475..4edefc575e`, row 032-08, 15 commits.
Verdict: **FAIL**, two proven blockers. No separate should-fix findings or nits.
No product changes. Only this review is committed.

## Verification

Linux, Node 26.13.0, pnpm 12.15.0 unless stated otherwise. The candidate matched
`git rev-parse HEAD`. Install, lint, typecheck and build ran on the clean
candidate. Standard gate checks used candidate content without throwaway tests.
Additional probes were removed before committing. Tracked product files and
`plugins/*/dist` remained unchanged.
`squeal` below means `~/.codex/plugins/data/squeal-hearsay/bin/squeal`.

| Command or evidence | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0; lockfile up to date |
| `pnpm run lint` | Exit 0; 5,250 files checked, three warnings and two informational diagnostics in unchanged files |
| `pnpm run typecheck`; `pnpm run build` | Both exit 0; no tracked build drift |
| From `rust/`: `nice ~/.cargo/bin/cargo build --locked -p squeal-cli -p squeal-presence --example host-probes -j 2`, then `nice ~/.cargo/bin/cargo build --locked -p squeal-cli -j 2` | Both exit 0; example and CLI built |
| From `rust/`: `nice ~/.cargo/bin/cargo fmt --check`; `nice ~/.cargo/bin/cargo clippy --locked --all-targets -j 2 -- -D warnings` | Both exit 0, including the final clean-tree check |
| From `rust/`: `nice ~/.cargo/bin/cargo test --locked -p squeal-status --lib -j 2` | Two passed |
| From `rust/`: `nice ~/.cargo/bin/cargo test --locked -p squeal-status -p squeal-presence --test host -j 2` | Eight passed, one ignored helper; this command selects the host integration target, not status's unit tests |
| `squeal hold -- env SQUEAL_BIN=$PWD/rust/target/debug/squeal SQUEAL_HOST_PROBES_BIN=$PWD/rust/target/debug/examples/host-probes timeout 600 pnpm exec vitest run test/contracts/cli/ test/contracts/host-probes/host-probes.test.ts --maxWorkers=2` | Five files, 87 passed, 15.71 s. Includes the existing `KNOWN` verdicts |
| `squeal hold -- env SQUEAL_BIN=$PWD/test/contracts/cli/squeal-ts.sh SQUEAL_BIN_KIND=typescript timeout 600 pnpm exec vitest run test/contracts/cli/ --maxWorkers=2` | Four files, 83 passed, 22.33 s |
| `squeal hold -- env -u SQUEAL_BIN -u SQUEAL_HOST_PROBES_BIN timeout 600 pnpm exec vitest run test/contracts/ --maxWorkers=2` | Node 26.13: 10 files passed, two skipped; 30 tests passed, 74 skipped, 8.07 s |
| Same drift command with `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH` | Node 22.19: same counts, exit 0, 7.92 s; expected experimental SQLite warnings |
| Temporary `test/contracts/cli/zz-review.test.ts`, run with `squeal hold -- timeout 600 pnpm exec vitest run test/contracts/cli/zz-review.test.ts --maxWorkers=2` | Error and held-lock probes completed; transient-lock probe also completed on the original WAL store. Real TS `main()` (subprocess for errors, in process for the final WAL probe) and candidate binary, same recipe stores. Outputs below; throwaway source removed |
| `squeal checks`; `squeal status --wait 60000 test/contracts/cli/status-cases.ts test/contracts/host-probes/host-probes.test.ts test/contracts/status-sections/sections.test.ts` | Final revision 21 (review docs dirty): six selected files current, no known failures. Whole worktree: one of 2,826 files unknown, nothing running. Normal daemon parity results can skip binary execution; the explicit runs above supply it |
| Exact-head [Rust CI 48908344856](https://github.com/hearsay-tools/squeal/actions/runs/48908344856) | Passed fmt, clippy and tests on Ubuntu x64, Ubuntu arm64 and macOS 26 |
| Exact-head [Rust parity 48908344961](https://github.com/hearsay-tools/squeal/actions/runs/48908344961), [Private material 48908344942](https://github.com/hearsay-tools/squeal/actions/runs/48908344942) | Both passed |

Full [TS CI 48908345013](https://github.com/hearsay-tools/squeal/actions/runs/48908345013)
was still running at observation: Node 24 and 26 passed, all six Node 22 shards
pending. Pending CI is unverified, not a finding. No local full suite was run
or requested. The initial throwaway harness attempts had an incorrect fixture
method and then an undersized test timeout; neither is a candidate failure.

The live-store smoke and size comparison are recorded in
`rust/crates/squeal-status/NOTES.md:48`: four of five reads byte-identical,
one heartbeat difference, Rust 0.33 to 0.35 s and 38.9 MB against TS 0.32 to
0.34 s and 126 MB. This is worker evidence, not an independent measurement
here. No paired boat.dev `bench/` comparison was supplied for the changed
store-reader query. That performance evidence remains unverified, not a blocker.
The brief's one-byte mutation proof was not independently repeated: review
changes no candidate code.

## Blockers

### B1 [proven]: unavailable diagnostics are not at parity

`rust/crates/squeal-status/src/open.rs:80` formats `StoreError::Display` as
public output. Line 115 similarly formats a bare `io::Error`. TS's
`src/core/status/open.ts:154` catches the exception and uses `String(error)`.
The reason and exit code match in these probes; the required stdout bytes do
not. Spec goal 4 and D7 require both. The brief explicitly names malformed
`runs.test_files` as an error path to settle.

Start with `seed()`, start an in-flight run `r` at `NOW - 1000` through
`store.runs.start`, close the store, and execute:

```sql
UPDATE runs SET test_files = 'not JSON' WHERE id = 'r';
```

Run the binary and the real TS `main()` subprocess with `status --json` and
the seed's pinned `NOW`. Both print `available: false`, `reason:
"store-unreadable"`, exit 1. Actual `message` values, with only the random
store path abbreviated to `<store>`:

```text
TS:   status unavailable, store unreadable: SyntaxError: Unexpected token 'o', "not JSON" is not valid JSON
Rust: status unavailable, store unreadable: store <store>: test_files does not decode: invalid JSON at byte 0: expected a value
```

A separate fresh seed followed by `DROP TABLE runs` gives:

```text
TS:   status unavailable, store unreadable: Error: no such table: runs
Rust: status unavailable, store unreadable: store <store> unreadable: no such table: runs
```

Neither state has a `KNOWN` entry. `cli/status-json-unreadable-head` does not
cover them. Its own exception is also outside the brief's enumerated allowed
gaps: D8 old optional stores, D10 pinned Node, and the git notice if reached.
`test/contracts/binary-gaps.ts:45` cites NOTES instead of a spec exception.
The existing unreadable-head recipe independently reproduces, also exit 1:

```text
TS:   status unavailable, store unreadable: Error: EACCES: permission denied, open '<root>/.git/HEAD'
Rust: status unavailable, store unreadable: Error: Permission denied (os error 13)
```

This is fixable context loss, not an operation D10 forbids. Carry the failing
operation/path and JS error category to the status renderer, rather than
using the internal diagnostic formatter. Reuse the V8 diagnostic scanner
already in `squeal-policy/src/v8_json.rs` through a shared owner for JSON
parse errors. Add malformed-run and missing-table CLI cases and close the
HEAD gap. Any deliberate diagnostic-text waiver needs an explicit spec
amendment; NOTES and a broad stdout allowance do not supply one. Keep
`store-unreadable` and exit 1 while repairing the text.

### B2 [proven]: the new lint assembly retries past TypeScript's failed read

`rust/crates/squeal-status/src/snapshot.rs:189` wires
`lint_status_of` inside the main read transaction. Its live store open at
`rust/crates/squeal-sections/src/lint/mod.rs:53` uses `squeal_store::read`'s
default five-second retry. TS opens the optional lint store once with its
1,000 ms busy timeout (`src/core/lint/store/open.ts:85`), and `withLint`
catches that failure and omits the section. The golden section contracts
did not establish equality for this newly assembled command under contention.

Concrete probe, Node 26.13, using the existing `codeLintRecipe()`:

1. On a separate SQLite connection to its `lint.sqlite`, execute
   `PRAGMA locking_mode=EXCLUSIVE; BEGIN EXCLUSIVE`. Keep its existing WAL mode.
2. Start the candidate binary asynchronously. Close the holding connection
   2,500 ms after starting it. Keep the fixture clock pinned to `NOW`.
3. Repeat the same lock/release schedule on the same store for the real TS
   `main()` in process. This removes Node startup time from the read budget.
   No result rows change between the reads.

Actual output, extracting just the disputed section:

```text
TS:   lint key absent; exit 0; command returned in 1,029 ms
Rust: exit 0; command returned in 2,547 ms, with:
```

```json
"lint": {
  "v": 1,
  "files": 1,
  "failing": 1,
  "pending": 0,
  "stale": 0,
  "unknown": 0,
  "reasons": [],
  "sinceRegistration": 0,
  "since": null,
  "linting": { "done": 1, "total": 1 }
}
```

This proves a shape difference, not just slower execution. Rust also
keeps the main snapshot transaction open across the nested retry pauses,
contrary to D8's short-reader intent. No allowed gap covers busy optional
stores.

Use a single read attempt with TS's timeout for the optional-store section,
as the CLI's `code` path already does with `ReadOptions`. Preserve omission
on failure; do not retry the whole main snapshot to conceal that failure.
Add a live transient-lock parity case and keep the main store's separate
five-second retry, with its presence probe rerun. Check the code section's
optional-store budget at the same seam; its nested reader also uses the
default retry. No transient code-section shape failure is claimed here.

## What fits

- The assembly preserves `snapshot()` insertion order and the JSON form's
  leave-outs, including nested `notRun`. The permitted old-code/old-lint
  gaps and pinned-Node gap match their spec exceptions. `shared` still
  prints its other fields; the omitted pinned-Node probe adds no spawn.
- The parity cases execute real TypeScript against the binary, comparing
  complete stdout buffers and exit codes. `ownProcess` reads the real
  package version rather than Vitest's fixed version. It retains the same
  fixture, environment and clock; it does not weaken the assertions.
- The main store uses one read transaction per attempt. Its five-second
  busy wrapper drops that transaction before retrying. `daemon_view` and
  its lock probe are inside the closure, so each retry reconstructs them.
  B2 concerns the nested optional-store wait, not that outer mechanism.
- The command reaches no git subprocess, socket client, migration or store
  write. The TS git notice is behind the text formatter and is not evaluated
  by `--json`. Lock databases use the existing exclusive-probe/rollback
  behavior allowed by D10.
- Policy inputs use `JsString` and `Value` at the new runtime/code seams;
  the repaired policy facts retain fractional and large numeric values.
  `unknown.rs:47` converts SQLite TEXT summaries to `JsString`; an ordinary
  Node SQLite write already encodes that TEXT as well-formed UTF-8. No new
  surrogate loss at that seam was demonstrated.
- `squeal-code/src/coverage.rs:45` is the public summary reader and the
  sections copy is gone. `store/row-dump.ts:40` lists `imports.header` in
  `ENCODED`; the fixture's runtime addition is gone. The input doc comment
  is updated. Wave-2c-r2 N3 is fixed with `symlink_metadata` and both live
  dangling-directory-link cases. The `claimant_of` re-export is the agreed
  ownership exception.
- No accepted-config slow-glob availability divergence was reproduced.
  `[z-a]` is rejected by the loader and both commands answer alike. TS
  defers building some matchers until use, but rejects bad globs at load;
  eager facts alone do not prove a failure.

## Inputs for the repair, Wave 3 and the daemon

| Consumer | Required input or constraint |
| --- | --- |
| Repair | B1: preserve JS diagnostic context and add error-state CLI cases. B2: give optional lint reads the TS failure budget and add live contention parity. A repair may need explicit ownership of the shared diagnostic reader and lint section files |
| Wave 3 | Reuse the full snapshot before `status_snapshot_json` removes text-only fields. Keep text's git notice out of JSON. Preserve transaction, optional-section failure and unavailable semantics while adding formatting |
| Policy lifetime | `policy.rs:38` leaks each root once per **call**, because `lib.rs:57` creates a fresh `Policies` for every `status_json`. This is bounded for today's one-command process and is acceptable for this slice. It is not a once-per-process cache for a future server. Before daemon reuse, replace leaked references with owned per-snapshot storage or a bounded, invalidated engine cache; repeated calls otherwise retain every policy and matcher |
| States lifetime | `unknown.rs:25` reads states again inside the same transaction. Consistency is preserved, so acceptable now. Reuse the first `WorktreeStates` when exposing a full snapshot/read bundle; the worker measured about 60 ms of redundant work on the live store |
| Environment and wire | Keep the explicit fingerprint VT-pattern decision before the daemon wave and preserve runner error text as UTF-16 at the wire boundary. Do not silently adopt this CLI's Node 26 pattern for every engine |
| Wave 5 and cutover | Implement the pinned-Node probe at its planned wave. Keep code/lint reads read-only until cutover, then close the old-schema gaps through the planned writer/migration path. Close the diagnostic gap through B1 rather than carrying an undocumented exemption to cutover |

The lifetime and duplicate-read observations are accepted slice limitations,
not additional parity findings. The two concrete failures above are sufficient
to dispatch a bounded repair and re-review.
