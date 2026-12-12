# Wave 3b round 2: narrow repair review

Verdict: **PASS**. Zero open blockers, zero new notes. Round 1 B1–B5 and N1–N2 are closed with proven evidence below. No product changes.

## Verification

Initial `git rev-parse HEAD`: `e45e18b0cc6cf1b96021a723e8c1095c3cafb725`, exactly the requested candidate. `git status --porcelain` was empty. Scope: `08907d8fe1..e45e18b0cc`, plus B1's text-reader repair `02e903d946`. The rebase onto `1ae2824eb8` carries the new TypeScript ci contracts and their declared Rust gaps. This review does not reopen round 1's settled areas.

Heavy checks ran in one isolated boat.dev sandbox on the clean candidate, with Rust 1.100.1, Node 26.13.0 and pnpm 12.15.0. Cargo commands ran from `rust/`, with `nice` and `-j 2` where applicable. The sandbox's `/usr/local/cargo/bin/cargo` is the equivalent of the brief's `~/.cargo/bin/cargo`. Only throwaway probes temporarily changed that isolated checkout. They were restored; both checkout trees were clean before this report was written.

| Command / evidence | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0 locally and on boat; lockfile unchanged |
| `pnpm run lint` | Exit 0; 5,334 files checked, three warnings and two infos, no fixes |
| `pnpm run typecheck`; `pnpm run build` | Both exit 0; no tracked build drift |
| `nice cargo fmt --check` | Exit 0 |
| `nice cargo clippy --locked -j 2 --all-targets -- -D warnings` | Exit 0 |
| `nice cargo test --locked -j 2` | Exit 0; 224 passed, zero failed, one ignored across test binaries and doc tests; all golden replays passed |
| `nice cargo build --locked -j 2` | Exit 0 |
| `SQUEAL_BIN=$PWD/rust/target/debug/squeal timeout 600 pnpm exec vitest run test/contracts/` | Exit 0; 17 files passed, one skipped; 118 tests passed, four skipped. Includes all 79 CLI parity cases and the new ci contracts. Optional host-probe binary was not supplied locally |
| Node 22.19.0: same Rust binary, `timeout 600 pnpm exec vitest run test/contracts/status-work test/contracts/status-detail test/contracts/status-text test/contracts/status-states test/contracts/ps-model` | Exit 0; five files, six tests passed |
| Targeted removal proofs described below | Eight intentional failures, all assertion/runtime failures rather than compiler failures; every temporary edit restored |
| Restored candidate: `cargo test --locked -j 2 -p squeal-ps --test model`; `-p squeal-text --test work_golden --test detail`; `-p squeal-states --test golden` | All exit 0: two, twelve and one tests passed respectively |
| Public hold/checkout probes | Exit 0; exact round-1 escaped-surrogate hold retained, and equal-collation checkout order agrees with TypeScript |
| Additional complete `status --json` comparisons on Node 26.13.0 and 22.19.0 | 24 cases per Node, all stdout bytes and exit codes equal; details under N1 |
| `squeal checks`; twice `squeal status --wait 60000 rust/crates/squeal-ps/src/model rust/crates/squeal-states/src test/contracts/ps-model test/contracts/status-states test/contracts/status-work test/contracts/status-detail` | Revision 0, selection unknown: remote dormant, tests not listed, no verdict. No affected-test pass claimed. The task-required direct checks above supply evidence |
| Exact-head [Rust CI 48972892006](https://github.com/hearsay-tools/squeal/actions/runs/48972892006) | All three jobs passed: Ubuntu x64, Ubuntu arm64 and macOS 26 |
| Exact-head [Rust parity 48972891957](https://github.com/hearsay-tools/squeal/actions/runs/48972891957) | Passed on Node 22.19; four CLI files / 92 tests including the 79 parity cases; four live host-probe tests also passed |
| Exact-head [Private material 48972892116](https://github.com/hearsay-tools/squeal/actions/runs/48972892116) | Passed |
| Exact-head [TypeScript CI 48972891946](https://github.com/hearsay-tools/squeal/actions/runs/48972891946) | At inspection: Node 24 and Node 26 passed; Node 22 shards 1, 3, 4 and 5 passed, shards 2 and 6 pending. Full-suite result remains unverified |

No local full TypeScript suite was run or requested. The benchmark comparison missing in round 1 remains unverified, not a finding; these repairs do not change the new store opener or its read path. One throwaway public-probe attempt passed `&str` instead of `Option<&str>` and did not compile; wrapping it in `Some` produced the successful probe above. That setup error is not candidate evidence.

## Blockers B1–B5: closed

### B1 [proven fixed]: strict fixture readers

`rust/crates/squeal-text/tests/{work_golden,detail}.rs`, their replay modules and `tests/golden_lines/` now validate the line, required fields and input objects before replay. Present `options` must be an object. Recorded zones validate the container, timezone, offsets and indexed numeric pairs; recorded collations validate indexed triples. Required nullable fields must be present.

The passing mutation tests re-run the round-1 failure scenarios: boolean/number/array/null options, malformed or missing zone offsets, missing settings `config`, and missing host `locks`. The ps replay now uses `read::field` and contextual numeric readers rather than null-producing indexing for those required fields.

Discrimination: temporarily restoring the wrong-type-options default made `options_of_another_type_fail` fail on `input.options=true`, which still rendered the original output. Replacing the settings presence check with the old indexing made `malformed_input_fails_with_its_path` fail with `settings no-config: input.config missing: accepted`. Restored readers pass both replay and mutation checks, including the zone and locks probes.

### B2 [proven fixed]: JavaScript strings survive holds, marks and daemon tokens

`command_holds.rs`, `held_commands.rs`, `work{,_reader}.rs`, `types.rs` and `processes.rs` retain `JsString` through the changed boundaries. Enum comparisons remain exact. The new `held-commands-lone-surrogates` golden retains a hold's command and remote machine id, an exec mark's command and worktree id, and the daemon token.

The exact round-1 raw hold with `command:"\ud800"` now yields one hold whose serialized command is `"\ud800"`, matching TypeScript. Temporarily narrowing the shared hold/exec text reader back to `as_str` fails the golden at the held command. Independently narrowing the daemon token fails at `output.work.work.$map[0][1].record.token`: missing instead of the original surrogate-bearing string. Restored code passes.

### B3 [proven fixed]: byte order precedes stable collation

`checkouts.rs:213` collects native names, sorts their bytes, then converts them to strings. `list_checkouts` still applies the injected stable collation afterward. This matches Node's `readdirSync` order and preserves directory traversal order among equal collation keys.

The public round-1 creation-order probe (NFC `é` created before decomposed `e` + U+0301) now gives `["é","é"]` in Rust and TypeScript. Node reports collation equality; Rust's probe injects that equality. Replaying with the old `entries_of` fails `ignorable-variation-folders` at `output.checkouts[2].path`. That case also distinguishes byte order from UTF-16 order through U+FE00 and U+E0100.

The macOS skip is acceptable. `tests/ps_model/checkouts.rs:79` checks the actual directory listings after fixture creation; it does not skip merely because the platform is macOS. A filesystem that folds canonically equivalent names cannot represent the Linux fixture's distinct folders and expected array. Linux must execute it, while the variation-selector fixture continues to cover stable equal-key ordering on macOS. The exact-head macOS model replay passed. Successful-test stderr is hidden by Cargo, so CI does not separately enumerate the skipped fixture; the skip mechanism and its scope were inspected in source.

### B4 [proven fixed]: platform-correct home cache fixture

The oracle writes `home/$CACHE` in its tree, paths and collation. The Rust replay expands it to `.cache` on Linux or `Library/Caches` on macOS, then maps output back. Unset, empty and relative XDG cases remain present; production fallback logic is unchanged.

Read exact-head [macOS job 150627553810](https://github.com/hearsay-tools/squeal/actions/runs/48972892006/job/150627553810): checkout logged `e45e18b0cc6cf1b96021a723e8c1095c3cafb725`; fmt, clippy and tests passed. `tests/model.rs` explicitly reports both `every_case_is_typescripts` and `malformed_input_fails_with_its_path` passing. This is native execution evidence, beyond the repair worker's stub-compiler check. Round 1's native failure supplies the negative control for the old `.cache` fixture.

### B5 [proven fixed]: namespace reads are supplied by the case

`test/contracts/ps-model/host-proc.ts` synchronizes guarded synchronous fs bindings into ESM imports. During a checkout case it supplies that case's PID namespace for `/proc/self/ns/pid`; other observed host `/proc` reads fail generation. The outer generator awaits this guard. Production `src/` is unchanged.

Removing only the `withPidNamespace` seam makes actual generation exit 1 with `the golden read the host's /proc: readlinkSync(/proc/self/ns/pid)`. With the seam restored, drift tests pass on Node 22.19 and 26.13. The existing different-namespace lease still reports unknown without signaling the foreign process.

## Notes N1–N2: closed

### N1 [proven fixed]: refined revisions remain JavaScript numbers

`header.rs:238` keeps the finite integral double instead of saturating it to `i64`. `standing.rs` reads that number through `refined_of`; `unknown.rs` compares row/latest revisions as JavaScript numbers. These changes match TypeScript's `readRefined`, `covers`, `keyedUnlisted` and pending-listing comparisons. Ordinary integer revisions retain the same JSON number text.

Reverting all three source files makes the states golden fail exactly the two new large-refined cases: `1e20` and `0x10000000000000000` expect `100000000000000000000` and `18446744073709552000`; the old code emits `9223372036854776000`. The existing U+0085 case remains null. All earlier states cases pass with the repair.

Independently compared complete public `status --json` output on the `outstanding-unlisted-queued` and `outstanding-unlisted-line` store recipes, varying stored refined text over `1`, `2`, `-0`, `-1`, `1.5`, `9007199254740991`, `9007199254740992`, `1e20`, `-1e20`, `0x10000000000000000`, U+0085 followed by `1`, and `Infinity`. Both Node versions matched Rust byte for byte and by exit code for all 24 cases each. The probes require an available status and the expected refined header value, so an unavailable result cannot pass. These fixtures exercise queued standings and files with no result, covering both changed consumers. No output regression relative to TypeScript was found.

### N2 [proven fixed]: another uid is exercised without root

`daemons-of-another-user` reuses the busy host and injects its uid plus one through `places.uid`. The branch map now names this case rather than claiming root is necessary. Removing discovery's uid comparison makes the golden fail: two daemons instead of zero. Restored code passes.

## Should-fix and nits

None added in this narrow re-review. Pending TypeScript CI, dormant Squeal results and the missing benchmark are explicitly unverified evidence, not blockers.

## What fits and inputs for the next wave

All repaired mechanisms have discriminating cases. The new ci golden regenerates unchanged; `cli/ci-export-withheld-shard` and `cli/ci-export-withheld-all` remain KNOWN Rust gaps under the existing exact-failure / UNEXPECTED PASS enforcement. Neither gap was removed or widened by this repair.

Round 1's other accepted results and Wave 3c inputs remain in force. In particular, assembly must pass production collation after the byte-ordered listing, preserve `JsString` until Node's corresponding encoding boundary, pass the injected clocks/zone/host inputs, and close read transactions before the sampling wait. Nothing in this review accepts the wave on behalf of its coordinator or claims the pending full-suite CI passed.
