FAIL 1b768ad5d1955842accbd57531f412bd7009f5f7

Five proven blockers, four nonblocking notes. Reviewed `38bea5d7d8..1b768ad5d1`, exactly the supplied candidate on `cand/032w1`. The five commits change only `rust/`, inside rows 032-05 and 032-06's ownership. No TypeScript, frozen contract, bundle or version changed in the range. Review branch: `cez/92fa958f`. This report is the only committed review change.

## Verification

Baseline checks ran at the exact candidate. The tracked tree was clean before and after install, build and the probes. Deliberate mutations ran in an external snapshot of the candidate, then were restored there; they never edited the reviewed tree. Rust commands ran from `rust/`, with the pinned 1.100.1 toolchain at `~/.cargo/bin`, `nice -n 10`, and `-j 2` where applicable.

| Actual command | Actual result |
|---|---|
| `git rev-parse HEAD`; `git status --short`; `git diff --stat 38bea5d7d8..HEAD` | Requested SHA; clean tree; 44 files, all under `rust/` |
| `pnpm install --frozen-lockfile` | Exit 0; lockfile up to date; 0.38 s |
| `nice -n 10 ~/.cargo/bin/cargo fmt --check` | Exit 0; 0.10 s |
| `nice -n 10 ~/.cargo/bin/cargo clippy -j 2 --locked --all-targets -- -D warnings` | Exit 0; 10.81 s |
| `nice -n 10 ~/.cargo/bin/cargo test -j 2 --locked` | Exit 0; 67 tests passed, zero failed; 14.11 s including compilation |
| `nice -n 10 pnpm run lint` | Exit 0; 5,192 files checked; 3 warnings and 2 informational diagnostics; 2.36 s |
| `nice -n 10 pnpm run typecheck` | Exit 0; `tsrs --fast --noEmit`; 0.62 s |
| `nice -n 10 pnpm run build` | Exit 0; 9.53 s; no tracked bundle drift |
| `gh run list --branch cand/032w1 --limit 10 --json databaseId,headSha,name,status,conclusion,url`; `gh run view 48842262123 --json jobs,headSha` | Exact candidate: Rust [48842262123](https://github.com/hearsay-tools/squeal/actions/runs/48842262123) passed on Ubuntu x64, Ubuntu arm64 and macOS; Private material [48842262312](https://github.com/hearsay-tools/squeal/actions/runs/48842262312) passed |
| Session-pinned `squeal checks`; `squeal status --wait 60000 rust/crates/squeal-store/src/read.rs rust/crates/squeal-json/src/number.rs rust/crates/squeal-keys/src/failure.rs` | No Rust coverage: exit 3, no test closure holds these files. Cargo checks above supply Rust evidence. Initial status: 0 known failures, 21 of 2,817 TS test files not current. Final Rust-path status: 1 known unrelated failure, 20 TS files unknown |
| Session-pinned `squeal why '<Antigravity latency check>'`; `squeal retry test/harness/antigravity/latency.test.ts --reason load`; `squeal status --wait 60000 test/harness/antigravity/latency.test.ts` | Background validation following the build reported `expected 80 to be less than 80`. One requested retry also failed: `session-start: expected 88 to be less than 80`. Exit 1; selected file current; 20 of 2,817 worktree test files unknown |
| `nice -n 10 ~/.cargo/bin/cargo run -j 2 --locked -p squeal-cli -- --version`; `node plugins/claude-code/dist/cli/squeal.mjs --version` | Both exit 0 with exactly `0.1.801\n` |
| `nice -n 10 ~/.cargo/bin/cargo run -j 2 --locked -p squeal-store --example live_read` | Exit 0 on this repository's live stores: store transaction 43.44 ms, code transaction 9.54 ms; worktree id `632d3311024ab9c0`, clone id `e2b91feeacf7cba7`; read revision 10 and 87,634 code states |
| External candidate-library probes `/tmp/squeal-json-cases-review`, `/tmp/032-keys-review`, `/tmp/032-store-review`, `/tmp/032-extra-review`, built with `nice -n 10 ~/.cargo/bin/rustc +1.100.1` and candidate rlibs | Reproduced B1 to B5 and N2 to N3 below; store probe reports bundled SQLite 3.55.0 |
| `node -e 'console.log(JSON.stringify(1.00000762939453125))'`; same with `~/.nvm/versions/node/v22.19.0/bin/node`, plus the escaping/parse probes below | Node 26.13 and 22.19 agree on number ties and escaped surrogate acceptance; exponent thresholds and negative zero agree with Rust |
| `pnpm exec tsx /tmp/032-node-review.ts`; same command with `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH` | Called actual `describeFailure` and `describeEnvironment`; confirmed the summaries, fingerprints and hashes below on both Nodes |
| `python3 /tmp/032w1-mutations.py` | Four targeted red proofs, each cargo exit 101; each restored check exit 0. Details below |
| `~/.cargo/bin/cargo tree --locked -e features -i sha2`; same for `serde_json` and `rusqlite` | One sha2, 0.11.3; one serde_json, 1.0.157; rusqlite 0.44.0, bundled SQLite. Feature observations in N4 |
| `git diff --check`; `git status --short` after all probes | No whitespace errors; clean tracked tree before this report |

The Antigravity failure is recorded as verification evidence, not a finding against this Rust-only range. Its code and bundle bytes are unchanged. No TypeScript full suite ran locally. No TypeScript CI run exists for this candidate, as D2's `!rust/**` filter requires; full-suite coverage at this SHA is therefore unavailable. No candidate CI result listed above is pending.

A paired boat.dev benchmark for the new store reader was not supplied in the board or Wave 1 brief. That comparison is **unverified**, not a blocker or a finding. No benchmark was run on this host. The live-store smoke timing above is not a benchmark comparison.

### Independent mutation proofs

The snapshot contained the candidate's `rust/`, `package.json` and `test/contracts/`. Each command below was prefixed with `nice -n 10 ~/.cargo/bin/cargo test -j 2 --locked`, and used `-- --nocapture`. Every changed expectation failed, and every restored expectation passed.

| Crate | One-character mutation | Targeted command suffix and observed failure |
|---|---|---|
| squeal-keys | First `environmentHash` output begins `0e3f7f…` instead of `8e3f7f…` | `-p squeal-keys reproduces_every_vector`: one vector differs. Restored output: `102 vectors reproduced, 16 pending ({"corpusKey": (16, 0)})` |
| squeal-store | First row's **decoded** `test_files` path changes `test/a.test.ts` to `test/b.test.ts`; stored text unchanged | `-p squeal-store rows_round_trip_byte_identical`: assertion fails at `tests/rows.rs:25`, row 1 |
| squeal-json | Expected number text for `3.0` changes from `"3"` to `"4"` | `-p squeal-json prints_what_json_stringify_prints`: assertion fails at `src/number.rs:81` |
| squeal-cli | Expected version line gains one `x` before the newline | `-p squeal-cli the_binary_prints_the_package_version`: stdout assertion fails at `tests/version.rs:23` |

## Blockers

### B1 [proven]: shortest decimal generation disagrees with ECMAScript on ties

Locations: `rust/crates/squeal-json/src/number.rs:19`, also the independent implementation in `rust/crates/squeal-keys/src/json.rs:68`. D9 requires "numbers by ECMAScript `Number::toString`" and byte-identical JSON. Rust's shortest exponential formatter does not use ECMAScript's choice for every equal-distance decimal candidate.

| Exact f64 input | Candidate JSON | Node 26.13 and 22.19 `JSON.stringify` |
|---|---|---|
| `1.00000762939453125` | `1.0000076293945313` | `1.0000076293945312` |
| `1797000653556.03125` | `1797000653556.0313` | `1797000653556.0312` |

These are ordinary duration/stat-time magnitudes, and the first value can also occur in resolved runner configuration. Calling the keys crate's `json::number_text` on the first input reproduces the same wrong final digit. A finite-bit-pattern comparison found 45 differences among 199,906 finite values, so changing only the threshold logic cannot repair it.

**Repair:** use ECMAScript-compatible digit generation in both writers, with the two cases above as regressions compared to real Node. Preserve the already-correct exponent thresholds and negative-zero handling. One repair worker can own both number implementations, or introduce the shared number formatter before deleting the private copy.

### B2 [proven]: valid persisted/config JSON with lone surrogates is rejected

Locations: `rust/crates/squeal-json/src/parse.rs:31`, `src/lib.rs:29`; `rust/crates/squeal-keys/src/json.rs:99`, `src/environment.rs:194`. D4 freezes environment inputs; D5 requires stored JSON decoding; the row briefs require JSON.parse-compatible input.

`JSON.parse('"\\ud800"')` succeeds on both supported Nodes and serializes back to `"\ud800"`. Candidate `squeal_json::parse` returns `invalid JSON: unexpected end of hex escape`. The Rust `String` value representation cannot retain the code unit either.

This reaches real stores: `throw new Error('\ud800')` supplies an error message that Vitest's `toCheckError` preserves (`src/runners/vitest/results.ts:36`). `storeFailureText` writes `JSON.stringify(errors)` (`src/core/store/repos/results.ts:178`). An errors array with that message is valid stored JSON; the candidate's actual `decode(..., Encoding::Json)` rejects it at column 35.

It also changes environment descriptors. For `RunnerEnvironment.resolved_config = {"argv":["\ud800"]}`:

| Implementation | Descriptor config entry |
|---|---|
| TypeScript, both Nodes | `argv` → `69119aac5ce42bc93c1667db0454297ffaa342c431efa2dfdf48af101c035106` |
| Rust | `(config)` → `9edc0cbaf6e791d26ba31f0e596603c73b02d0080925e25a9f1ce88babf1e158` |

A node:test project's argv is included and JSON-stringified by `src/core/keys/adapter-environment.ts:93` and `:109`; an escaped surrogate in the configured argument can therefore reach this seam. Falling back to `(config)` changes the frozen descriptor rather than faithfully reading it.

**Repair:** give the shared JSON layer a representation that preserves JavaScript UTF-16 code units, including object keys, and make the keys parser consume it. Re-emit unmatched surrogates as `\uXXXX`. Add store-error and resolved-config regressions; replacing them with U+FFFD is not byte parity. Coordinate the string seam with B3 before implementing either repair independently.

### B3 [proven]: capping a normal emoji changes summary JSON and failure-text ids

Locations: `rust/crates/squeal-keys/src/js.rs:95`, `src/failure.rs:142`. D4 freezes failure-text ids and their inputs. Replacing a sliced surrogate with U+FFFD is correct for direct Node UTF-8 hashing, but not when `JSON.stringify` runs before hashing.

Call `describeFailure` / `describe_failure` with one `Error`, message `"x".repeat(296) + "😀abcd"`, no location, diff or causes. Both Nodes cap the summary to 300 code units, ending with the unmatched high surrogate followed by `...`. Rust ends with U+FFFD followed by `...`. This needs no malformed input: an ordinary emoji crosses the truncation boundary.

Calling the failure-text helper with that summary and an empty errors array gives:

- TypeScript: `bd55461bed3e6586328073cb1e18836b27c1206d9647ce89ff1432cac35f2c8d`.
- Rust: `7159d82e57857007c5b3474bd97e7a11aa36f190baa17de5e1dadaacb3c44a2c`.

The production failure-text hash includes `JSON.stringify([summary, JSON.stringify(errors)])`, so it preserves the distinction too. The full untruncated fingerprint agrees in this probe; summary JSON and the deduplication id do not. This comparison concerns the pre-storage hash input; Node may subsequently replace a lone surrogate when binding the summary itself as SQLite TEXT.

**Repair:** retain sliced UTF-16 units through summary construction and JSON serialization. Apply lossy UTF-8 conversion only at boundaries where Node does so. Add this cap-boundary regression through both summary and failure-text generation, using the B2 string representation.

### B4 [proven]: choosing Node 26's ANSI pattern changes Node 22 failure identity

Location: `rust/crates/squeal-keys/src/volatile.rs:79`. The implementation acknowledges the Node-version difference but silently chooses the development Node. D4 freezes the fingerprint inputs; ADR 0006 promises reuse of existing stores at cutover. Users' TypeScript daemons may run Node 22.19.

For one `Error` with message `A\x1b[38:2:1:2:3mB`, the colon-form truecolor ANSI sequence is a reachable runner error message. Vitest forwards it without stripping terminal controls.

| Implementation | Fingerprint | Summary |
|---|---|---|
| Rust and Node 26.13 | `Error: AB @ ?` | `AB` |
| Node 22.19 | `Error: A:2:1:2:3mB @ ?` | `A:2:1:2:3mB` |

The corresponding failure-text ids with empty errors are `d9b6946bcbace646e8258d306329889d7493e9e16b4f0d3fcf7adc84a366abfc` and `ef6bfa93f7783ef4035511a609c8b54b240cb0300761858eb8ea1f05552b6219`. This matters even with no simultaneous Rust and TypeScript writers: an unchanged failure from a Node 22 daemon can acquire a different fingerprint after cutover, producing a false changed-failure notification.

**Repair:** make the compatibility choice explicit at the fingerprint API, driven by recorded producer/runtime information rather than this repository's `.node-version`, and test both supported Node behaviors. If the intended product choice is instead one new canonical normalization, it needs a spec decision and an explicit compatibility treatment for existing fingerprints. Do not silently declare the Node 22 behavior out of scope.

### B5 [proven]: read-only open still creates WAL and shared-memory files

Locations: `rust/crates/squeal-store/src/read.rs:97`, `tests/tolerance.rs:125`. D8 says "no write, no checkpoint, no migration"; this review brief explicitly also requires no WAL/shm creation. `SQLITE_OPEN_READ_ONLY` protects database contents but does not prohibit SQLite from creating sidecars.

The current test loads the contract's schema, whose WAL mode is only a comment, so it tests a rollback-journal database. It cannot establish the WAL guarantee.

The external probe uses bundled SQLite 3.55.0 and the actual `squeal_store::read`:

1. Create a scratch database with `PRAGMA journal_mode=WAL; PRAGMA user_version=1; CREATE TABLE meta(key TEXT, value TEXT); INSERT INTO meta VALUES('x','old');`, then close it cleanly. Directory contains only `store.sqlite`.
2. Open a writer connection and keep it alive without issuing a query. This is a valid interval before a daemon's first read/write after opening the database.
3. Run `read(path, StoreKind::Main, |s| s.meta("x"))`.

Observed inside the callback and after return: `["store.sqlite", "store.sqlite-shm", "store.sqlite-wal"]`. Result is `Ok(Some("old"))`; database bytes are unchanged, but two files were created by the read path.

A separate active-WAL case passed: an uncheckpointed committed row was visible, an INSERT returned SQLite `ReadOnly`, and both database and WAL bytes stayed unchanged while the writer remained open. No checkpoint defect was demonstrated.

**Repair:** enforce the no-sidecar-creation guarantee on the WAL open path and add both clean-WAL and active-WAL tests. If the required sidecars cannot be opened without creating them, fail safely as unavailable. Preserve fresh committed WAL visibility; setting `immutable=1` indiscriminately would hide live WAL rows and is not a repair.

## Notes

### N1 [proven, should-fix]: consolidate duplicate compatibility owners

Locations: `rust/crates/squeal-keys/src/json.rs:1`, `src/files.rs`, and `rust/crates/squeal-store/src/layout.rs`. The private keys JSON layer overlaps the general JSON crate, and clone/worktree hashing has two owners. The duplication itself does not block this wave.

After B1 to B3 establish the shared number/string interface, move keys onto `squeal-json` and delete its private encoder/parser. Keep worktree/clone hashing in one I/O-free identity owner; store layout should resolve paths, then call that owner. This avoids making the pure keys crate depend on SQLite or filesystem discovery. Keep the existing golden tests on both public entry points.

### N2 [proven edge, nonblocking]: minimum i64 JSON panics in a debug build

Location: `rust/crates/squeal-json/src/parse.rs:41`. `parse("-9223372036854775808")` panics at `i64::abs` with `attempt to negate with overflow`; Node parses it and stringify produces `-9223372036854776000`. The probe caught the panic. No current TypeScript writer producing that exact literal was established: TypeScript would round it before storing it. Use a range comparison or unsigned magnitude so an otherwise valid external JSON literal cannot panic.

### N3 [proven invariant gap, nonblocking]: public integers can bypass JS rounding

Locations: `rust/crates/squeal-json/src/lib.rs:26`, `src/write.rs:36`. `Value::Int(9007199254740993)` writes that exact integer, while parsing the same literal correctly yields `9007199254740992`. `Int` documents safe JavaScript integers, and the store dumper refuses unsafe integers; no candidate caller violating that invariant was established. Document/enforce the constructor boundary, or route unsafe integers through Number formatting before future callers can accidentally bypass it.

### N4 [proven, should-fix]: dependency choices fit, some default features are unused

Every added dependency has a one-line justification in its crate manifest. The lock merge correctly leaves one sha2 0.11.3. serde_json's `preserve_order` and `float_roundtrip` are justified; the latter unifies into the workspace's normal dependency graph. rusqlite disables defaults and enables only `bundled` (which includes `modern_sqlite`), providing SQLite 3.55.0, above D8's floor. miniz_oxide handles the stored raw sync-flushed streams without another wrapper. sha1 serves git/text hashes; sha2 serves frozen identities. fancy-regex supplies the required lookarounds.

`sha1` and `sha2` still enable their default `alloc` and `oid` features; the candidate uses neither allocation-based digest APIs nor OID metadata. fancy-regex's defaults include variable-length lookbehind support, while the candidate's lookbehinds are fixed width. Trim these defaults where supported, keeping needed `std` and performance behavior, and verify the existing vectors. This is dependency hygiene, not an output defect or a blocker.

## What fits and inputs for the next wave

- D1/D2/D3: workspace ownership, exact toolchain, CLI build-time package version, Rust-only CI isolation and frozen-surface boundaries hold. The integration's sha2 version merge is coherent.
- D4: the existing 102 vectors reproduce; 16 `corpusKey` vectors remain explicitly pending for 032-09. Unknown kinds fail. A pending kind whose vectors all pass fails with `UNEXPECTED PASS`, covered by its own test. UTF-16 sorting, the JavaScript whitespace set, f64 stat milliseconds and the explicit ASCII regex classes match the inspected TypeScript paths. These do not resolve B2 to B4's additional inputs.
- D5/D8: contract rows round-trip byte-identically, including typed classes and raw-deflate decoding. Extra columns are ignored by named selects; unknown meta keys do not alter known reads; missing lazy tables return empty. `worktree_listing_views` is explicitly lazy. Wrong schema versions are refused with the store named. The 1 s attempt / 5 s retry budgets mirror TypeScript; held-lock and released-lock tests pass. Each attempt starts a fresh short read transaction. Fix B5 before claiming a fully side-effect-free reader.
- D9: exponent thresholds `1e21`/`1e-7`, `-0`, parsed integers beyond 2^53, insertion/index property order, ordinary control escaping and literal U+2028/U+2029 fit. B1 and B2 remain prerequisites to byte parity.
- For rows 032-07/08, resolve the worktree/common dir and ids first, then call `StorePaths::of` and `read` separately for each needed store. Select explicit columns. Finish the callback before waiting or retrying another command; it can run again on busy, so keep it free of external side effects. Preserve the 5 s retry budget. A version refusal for old code/lint stores becomes an unavailable section; do not migrate them.
- Before Slice 1 builds on these values, repair the shared JSON/UTF-16 seam once, have both keys and store decoding use it, and settle the supported-Node fingerprint policy. Corpus readers remain 032-09, outside this wave's required output. No runner-host, daemon, hook or release implementation was added or assessed as complete here.
