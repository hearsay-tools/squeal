PASS 0f3b6309267f433a4ec4f91567831a38e9fe8eb4

Narrow re-review of `wave-1.md`: B1 to B4 resolved; B5's clarified ruling accepted; N2 and N3 resolved. Zero remaining blockers, two nonblocking notes. Reviewed only the five repairs in `1b768ad5d1..0f3b630926`, all under `rust/`, on a fresh `review/032w1-r2` branch. No product code changed during review. N1's identity-hashing half and N4 remain outside this re-review, as assigned to Wave 2.

## Verification

Baseline commands ran at the exact candidate with a clean tracked tree before and after the checks. Rust commands ran from `rust/` with pinned toolchain 1.100.1, `nice -n 10`, and `-j 2` for compilation. Mutation proofs used a temporary archive of the exact candidate, not the reviewed working tree, and restored each expectation before its green run.

| Actual command | Actual result |
|---|---|
| `git fetch origin cand/032w1 main`; `git switch -c review/032w1-r2 0f3b6309267f433a4ec4f91567831a38e9fe8eb4`; `git rev-parse HEAD`; `git status --short` | Exact requested candidate; clean tracked tree |
| `git show origin/main:docs/specifications/032-rust-core/tasks/wave-1-repair.md`; `git log --oneline 1b768ad5d1..HEAD`; `git diff --stat 1b768ad5d1..HEAD` | Five repair commits, 35 files, all under `rust/`; ownership and frozen surfaces preserved |
| `pnpm install --frozen-lockfile` | Exit 0; lockfile up to date; 0.14 s |
| `nice -n 10 ~/.cargo/bin/cargo fmt --check` | Exit 0; 0.11 s |
| `nice -n 10 ~/.cargo/bin/cargo clippy -j 2 --locked --all-targets -- -D warnings` | Exit 0; 1.24 s |
| `nice -n 10 ~/.cargo/bin/cargo test -j 2 --locked` | Exit 0; 82 tests passed, zero failed; 7.47 s including compilation. Includes both WAL cases, rows round-trip, 102 reproduced key vectors and the 16 pending `corpusKey` vectors |
| `nice -n 10 pnpm run lint` | Exit 0; 5,192 files; 3 warnings, 2 informational diagnostics; 2.27 s |
| `nice -n 10 pnpm run typecheck` | Exit 0; 0.59 s |
| `nice -n 10 pnpm run build` | Exit 0; 8.71 s; no tracked bundle drift |
| `gh run list --branch cand/032w1 --limit 8 --json databaseId,headSha,name,status,conclusion,url`; `gh run view 48848556718 --json headSha,status,conclusion,jobs` | Exact candidate: Rust [48848556718](https://github.com/hearsay-tools/squeal/actions/runs/48848556718) passed on Ubuntu x64, Ubuntu arm64 and macOS; Private material [48848556714](https://github.com/hearsay-tools/squeal/actions/runs/48848556714) passed. None pending |
| Session-pinned `squeal checks`; `squeal status --wait 60000 rust/crates/squeal-json/src/parse.rs rust/crates/squeal-keys/src/failure.rs rust/crates/squeal-store/tests/wal.rs` | No Rust coverage: exit 3, no test closure holds these files. At revision 25, candidate `0f3b6309`: 1 known unrelated Antigravity latency failure, 20 of 2,817 TS test files unknown. Cargo supplies Rust evidence |
| `nice -n 10 ~/.cargo/bin/rustc +1.100.1 --edition=2024 --crate-name squeal_json --crate-type rlib rust/crates/squeal-json/src/lib.rs -o /tmp/libsqueal_json_r2_review.rlib`; `nice -n 10 ~/.cargo/bin/rustc +1.100.1 --edition=2024 /tmp/032-json-r2-review.rs --extern squeal_json=/tmp/libsqueal_json_r2_review.rlib -o /tmp/032-json-r2-review`; `/tmp/032-json-r2-review </dev/null`; `/tmp/squeal-json-number-r2-review > /tmp/squeal-json-number-r2-review.tsv`; `node` with a stdin comparator reading that TSV | Original tie cases now end in `2`; 199,906 finite random values, zero differences from Node 26, versus 45 differences before the repair |
| `node /tmp/032-json-r2-review.cjs`; `~/.nvm/versions/node/v22.19.0/bin/node /tmp/032-json-r2-review.cjs` | 885 cases covering valid/malformed JSON, Unicode, lone surrogates, duplicate keys, extreme exponents and underflow; zero differences in acceptance and serialized output |
| Real Node comparison of every row in `rust/crates/squeal-json/tests/data/numbers.txt` | All 4,482 committed expected values match both Node 26.13 and Node 22.19 |
| `/tmp/032-keys-review-r2`, linked against the repaired candidate's libraries with `nice -n 10 ~/.cargo/bin/rustc +1.100.1` | Original config, emoji-cap and both ANSI-mode outputs and hashes match TypeScript; details below |
| `pnpm exec tsx /tmp/032r2-store-node.ts`; same with `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH` | Actual TypeScript `withStatusStore` reads `old`, creates `-wal`/`-shm`, leaves database bytes unchanged and a zero-byte WAL on both Nodes |
| `/tmp/032r2-offsets`, linked against the candidate JSON library | Malformed `["é",]` reports byte 6, `{"😀":}` byte 8, `1e+` byte 3 and `"é"x` byte 4. Offsets are valid UTF-8 boundaries and follow the documented byte convention |
| `/tmp/032-json-r2-review 1000`; `/tmp/032-json-r2-review 1001`; `node -e` depth probes on both Nodes | Rust parses, writes and drops depth 1,000; depth 1,001 returns `nested too deep` at byte 1,000. Both Nodes accept depth 100,001; see R2-N2 |
| `python3 /tmp/032r2-mutations.py` | One expected-value mutation per B1 to B5: all five cargo runs exit 101; all five restored runs exit 0. Details below |
| `git diff --check`; `git status --short` after the probes | No whitespace errors; clean tracked tree before adding this report |
| `pnpm run check:private -- 0f3b6309267f433a4ec4f91567831a38e9fe8eb4` after committing the report | Exit 0; report additions pass. Local private denylist rule skipped with an empty-denylist warning; exact candidate Private material CI passed |

Squeal's inherited Antigravity failure is the same unrelated `session-start: expected 88 to be less than 80` already recorded in the first review after its one retry. This repair changes no TS source or bundle bytes. It was not retried again. No full Vitest suite ran locally; D2 intentionally provides no TypeScript CI run for these Rust-only commits. No new benchmark comparison was supplied; performance remains unverified, not a finding or gate. The B5 delta changes tests and documentation only, not the store opener.

### Regression mutation proofs

Each test suffix below followed `nice -n 10 ~/.cargo/bin/cargo test -j 2 --locked`, with `-- --nocapture`. Only the temporary snapshot was edited.

| Finding | One-character expected-value change | Targeted test suffix | Red / restored |
|---|---|---|---|
| B1 | `1.0000076293945312` → `1.0000076293945313` | `-p squeal-json a_tie_between_two_shortest_candidates_takes_the_even_one` | 101 / 0 |
| B2 | Expected decoded code unit `[0xD800]` → `[0xD801]` | `-p squeal-store decodes_an_error_message_with_a_lone_surrogate` | 101 / 0 |
| B3 | Expected failure-text id begins `ad55461…` instead of `bd55461…` | `-p squeal-keys an_emoji_cut_by_the_cap_keeps_its_lone_half` | 101 / 0 |
| B4 | Expected Node 22 fingerprint begins `Error: X:2…` instead of `Error: A:2…` | `-p squeal-keys each_node_s_pattern_gives_that_node_s_failure` | 101 / 0 |
| B5 | Expected committed WAL value `fresh` → `fresX` | `-p squeal-store a_commit_still_in_the_wal_is_read_beside_an_idle_writer` | 101 / 0 |

## Per-finding verdicts

### B1: resolved [proven]

`rust/crates/squeal-json/src/number.rs:40` now corrects equal-distance decimal ties to the even candidate. The original inputs produce `1.0000076293945312` and `1797000653556.0312`, matching both Nodes. Thresholds, negative zero and the committed 4,482-value table pass. The independent random comparison reproduces no remaining mismatch. `squeal-keys` now calls the same JSON writer; its private formatter is deleted, so the two implementations cannot retain different tie rules.

### B2: resolved for the assigned JSON/store/config surfaces [proven]

`rust/crates/squeal-json/src/parse.rs:36` accepts lone surrogates in both values and object keys; `JsString` keeps the units and the writer emits lowercase surrogate escapes. The original errors array decodes and serializes back byte-identically. The resolved config `{"argv":["\ud800"]}` retains the `argv` field with hash `69119aac5ce42bc93c1667db0454297ffaa342c431efa2dfdf48af101c035106`, matching TypeScript on both Nodes.

The shared parser also handles `1e400` as positive infinity and serializes it as `null`; negative overflow behaves correspondingly. Duplicate keys preserve their first position and last value. The parser's malformed-input results and byte offsets were checked separately. Its explicit nesting limit is recorded in R2-N2, and the future runner input boundary in R2-N1.

### B3: resolved [proven]

`rust/crates/squeal-keys/src/failure.rs:139` now caps UTF-16 units without replacing a cut half. For `"x".repeat(296) + "😀abcd"`, both VT modes produce summary JSON ending in `\ud83d...` and failure-text id `bd55461bed3e6586328073cb1e18836b27c1206d9647ce89ff1432cac35f2c8d`.

`JsString::from_utf16`, slicing and concatenation preserve ill-formed units. Joining a high and low half canonicalizes to the same well-formed representation as the original emoji, so derived equality and hashing agree. Ordering compares UTF-16 units. Direct string hashing uses lossy UTF-8 only at the Node encoding boundary; JSON hashing first escapes the units. An additional parsed lone-surrogate summary plus error value produces the same id as Node, `cad48c7a436c6f3fb9ccd761cef5c9af305339053e8119dfeafb976c382ef8fa`.

### B4: resolved at the library boundary [proven]

`describe_failure` (`rust/crates/squeal-keys/src/failure.rs:69`) and terminal stripping require `VtPattern`; neither chooses a default. For `A\x1b[38:2:1:2:3mB`:

| Explicit pattern | Fingerprint | Failure-text id, with empty errors |
|---|---|---|
| `Node22` | `Error: A:2:1:2:3mB @ ?` | `ef6bfa93f7783ef4035511a609c8b54b240cb0300761858eb8ea1f05552b6219` |
| `Node24_21` | `Error: AB @ ?` | `d9b6946bcbace646e8258d306329889d7493e9e16b4f0d3fcf7adc84a366abfc` |

Both match their actual Node implementations. `NOTES.md` explicitly defers the daemon's choice and existing-store treatment to a human decision before the daemon wave. That is the repair brief's requested boundary; this review does not choose that future policy.

### B5: ruling accepted; no remaining blocker [proven]

The first review applied the original brief's additional no-sidecars requirement. Under this re-review's clarified scope, D8 protects the database and WAL contents against writes, checkpoints and migrations; empty sidecar creation is accepted status-reader behavior.

The evidence supports that distinction. On a clean scratch WAL database containing `meta('x','old')`, I invoked the real TypeScript `withStatusStore`, not merely `new DatabaseSync`: both Node 22.19 and 26.13 returned `old`, created `store.sqlite-wal` and `store.sqlite-shm`, preserved the database bytes and left the WAL empty. This matches the Rust behavior reported in round 1.

The new Rust `tests/wal.rs` tests pass on both clean and active WAL stores. The active case proves its marker is absent from the database file yet visible to the reader; an INSERT is refused with `ReadOnly`, and database/WAL bytes stay unchanged while the writer remains open. The clean case proves database bytes stay unchanged and the new WAL has zero length. No write, checkpoint or migration was demonstrated.

The comment at `rust/crates/squeal-store/src/read.rs:43` accurately distinguishes this opener from `src/core/ps/work.ts:96`'s immutable/stat-checked no-sidecar path. A future Rust `ps` must implement that command's separate rule rather than assume this reader provides it. No opener behavior changed in the repair.

### N2 and N3: resolved [proven]

`parse("-9223372036854775808")` no longer calls overflowing `i64::abs`; it returns the JavaScript double and serializes as `-9223372036854776000`. Normal integer construction converts unsafe integers to doubles. Even directly constructing `Value::Int(9007199254740993)` now serializes as `9007199254740992`, through the shared Number formatter. The repair therefore satisfies the brief's alternative of guarding serialization without making the enum variant private.

## New blockers

None.

## Notes and inputs for later waves

### R2-N1 [proven, required follow-up]: runner error text still has a Rust-string boundary

Locations: `rust/crates/squeal-keys/src/failure.rs:35`, `:42` and `:60`. `Cause`, `CheckError` text fields and `Described.fingerprint` remain Rust `String`; the regex pipeline takes `&str`. They cannot carry an input message containing an unmatched surrogate. The limitation is accurately documented in `squeal-keys/NOTES.md`.

**Acceptable for Wave 1, not a blocker in this bounded re-review.** No Rust runner or daemon caller yet decodes such a message into this structure. The original B2 parser/store/config reproductions and B3's representable emoji input now pass; `failure_text` itself accepts surrogate-preserving JSON values. This PASS does not claim that every possible runner message already passes through `describe_failure`.

Before the runner-wire/daemon integration, make the incoming error fields and normalization pipeline preserve UTF-16 units, including the fingerprint until its actual encoding boundary. Add an end-to-end `Error('\ud800')` case through wire decoding, description, id generation and storage binding. Do not repair that boundary by calling `to_string_lossy()` before normalization/JSON. The wire-row brief must name this requirement.

### R2-N2 [proven, nonblocking]: document the parser's local nesting limit accurately

Location: `rust/crates/squeal-json/src/parse.rs:12`. Depth 1,000 parses, writes and drops successfully on a default Rust thread; 1,001 returns a normal error. This bounds recursion safely, but it is a local limit: both supported Nodes accepted a 100,001-level array in the probe, contradicting the comment that `JSON.parse` stops near ten thousand.

Correct the comment and state the 1,000-level limit in the public parser documentation. No normal Squeal store/config input at that depth was demonstrated, and the previous serde parser had a stricter bound, so this does not reopen a blocker here. Before promising unrestricted arbitrary runner JSON, decide whether to retain a documented resource limit or use an iterative parser. Error offsets are deliberately byte offsets; they should not be presented as Node's UTF-16 positions.

The remaining accepted inputs are unchanged: keep one short read transaction per command and the bounded busy retry; caller-supply the VT mode; use the shared JSON layer for keys and decoded store values. Corpus readers remain row 032-09. N1's identity consolidation and N4's dependency-feature trimming were not re-prosecuted.
