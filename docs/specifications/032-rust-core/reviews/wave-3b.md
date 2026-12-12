# Wave 3b review: status renderers and ps model

Verdict: **FAIL**, five proven blockers (B1–B5), two nonblocking notes (N1–N2). No product changes.

Reviewed range: `f9059f9748bf410c4a4f5fe7ccf4207a4fea7440..b5f03db9045a25744f163eaaed9edc1e56d59737`. Initial HEAD matched `2758b3ab57fb0eb0cef512d23550f4ae9fe021c9`. The coordinator explicitly extended the range to `b5f03db904`: two fixture lines replace a synthetic home path with `/srv/x`. Local and boat trees matched that commit and were clean before verification. Only this report is committed.

## Verification

Heavy verification ran on an isolated boat.dev sandbox, using Rust 1.100.1, pnpm 12.15.0 and Node 26.13.0. `cargo` there is `/usr/local/cargo/bin/cargo`, the equivalent of the brief's `~/.cargo/bin/cargo`. Cargo commands ran from `rust/`; other commands from the repository root. No full TypeScript suite was run or requested.

| Command / evidence | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0, lockfile current; also passed in the review worktree |
| `pnpm run lint` | Exit 0; 5,324 files, three warnings and two infos, no fixes |
| `pnpm run typecheck`; `pnpm run build` | Both exit 0; tracked tree clean after build |
| `nice cargo fmt --check` | Exit 0 |
| `nice cargo clippy --locked -j 2 --all-targets -- -D warnings` | Exit 0 |
| `nice cargo test --locked -j 2` | Exit 0 on Linux, including all new golden readers and five read-only-store tests |
| `nice cargo build --locked -j 2` | Exit 0 |
| `SQUEAL_BIN=$PWD/rust/target/debug/squeal timeout 600 pnpm exec vitest run test/contracts/` | Exit 0; 16 files passed, one skipped; 114 tests passed, four skipped. The 77 CLI parity tests ran; the host-probe binary was not supplied, so its optional tests were skipped |
| Node 22.19.0: same binary, `timeout 600 pnpm exec vitest run test/contracts/status-work test/contracts/status-detail test/contracts/status-text test/contracts/status-states test/contracts/ps-model` | Five files, six tests passed |
| Both Nodes: `pnpm exec tsx test/contracts/<name>/generate.ts`, separately for the five corpora above, then `cmp` | All five byte-identical across Node 22.19.0 and 26.13.0; see hashes below |
| Temporary changes to real TypeScript functions, then `timeout 600 pnpm exec vitest run test/contracts/status-work test/contracts/status-detail test/contracts/ps-model` | Exit 1; all three drift tests failed. Changed `noResultsText`'s literal, `remoteLines`' prefix and `storeProcessLines`' heading, leaving goldens untouched; restored all files afterward |
| Public Rust/TS checkout and hold probes, linked to candidate libraries; candidate fixture-reader probes | Reproduced B1–B3; outputs below. A temporary private `read_refined` probe reproduced N1 |
| `pnpm exec tsx` namespace-interception probe calling the actual `checkoutLines()` | Six attempted real namespace reads; substituting the recorded namespace retained all 12 checkout outputs (B5) |
| `pnpm run check:private f9059f9748` | Exit 0; 23,006 added lines in 133 files. Local private denylist unavailable; exact-head private CI passed |
| `squeal checks`; `squeal status --wait 60000 rust/crates/squeal-ps/src/model test/contracts/status-work test/contracts/status-detail test/contracts/ps-model` | Final revision 1: the three selected contract files current, no known failures. Rust model path has no listed affected test; worktree has one unknown of 2,845 files. Earlier pulls reported dormant/unknown selection. Direct brief-required checks above supply Rust/contract evidence |
| Exact-head [Rust CI 48968351417](https://github.com/hearsay-tools/squeal/actions/runs/48968351417) | Ubuntu x64 and arm64 passed; **macOS 26 failed** in the new model golden (B4) |
| Exact-head [Rust parity 48968351440](https://github.com/hearsay-tools/squeal/actions/runs/48968351440), [Private material 48968351444](https://github.com/hearsay-tools/squeal/actions/runs/48968351444) | Both passed |
| Exact-head [TS CI 48968351516](https://github.com/hearsay-tools/squeal/actions/runs/48968351516) | Still in progress when inspected; Node 26 passed, Node 22 shards and Node 24 pending. No full-suite pass claimed |

The first probe attempt used the old conventional Cargo `debug/deps` layout and could not link; the successful probe found this toolchain's per-crate `debug/build/*/*/out` artifacts. A standalone states generator initially rejected its own fixed `/tmp` fingerprint root when `tmpdir()` was `/tmp`; using a dedicated `TMPDIR` resolved that existing generator assumption. Neither failed attempt supplies candidate evidence. Probe modifications were restored and boat's final `git status --porcelain` was empty at the reviewed commit.

Generated SHA-256 values, identical on both Nodes:

```text
status-work   85c33eeea431f5caaee35fbe8c427d1e3f04f9f0b0c95d49c57deac675e3fd7a
status-detail 5ae12dcc4366508592658bae57b39f32180a5b4d03a1492e8c0def1bebe62053
status-text   72eec9f0ac229a3e0e577dd7cf55cee7fe7d2cb20a3ccd59df1a5374b91cb9fa
status-states 42624e39f646383b61e83cfc325325b302a422137a9b21aa4ff9ae896d0067c3
ps-model      cfc1c79cc8762b91da046400a4d22de9a20b859a1ec77bc14b7c54ca03d7b122
```

After writing only this report, Squeal revision 2 showed four selected contracts current (the three new contracts plus status-states), no known failures and one unrelated unknown file. This report-only dirty-tree observation does not replace the clean-candidate checks above.

Unverified, not findings: no benchmark comparison was supplied for the new store opener, as process step 6c/reviewer instructions request for store changes. The existing status read path is unchanged, and this new Rust ps path is development-only. Local private-denylist checking and the pending full-suite CI are likewise not claimed as passes.

## Blockers

### B1 [proven]: new fixture decoders still turn malformed or missing input into a passing case

The brief explicitly requires: **“Every decoder in tests is strict too”**, and **“a missing field or another type fails with the field path.”** This repeats Wave 3 B2's false-green mechanism.

- `rust/crates/squeal-text/tests/work_golden.rs:232` reads `options` fields with optional `.get` calls without first checking that `options` is an object. On the actual `outstandingLines` case `no field, alive, not listed`, replacing `input.options` with each of `true`, `42`, `[]`, `null` returns the complete original expected output. None throws.
- `work_golden.rs:54` flattens wrong-type or missing `zone.offsets` into an empty map. A present zone whose offsets are `true`, `42`, `{}`, or missing also passes that nonclock case unchanged.
- `rust/crates/squeal-ps/tests/model.rs:314` indexes `input.config`; `Value` indexing turns a missing field into `Null`. Removing required `config` from the settings/no-config case passes with exactly the original output.
- `model.rs:76`, called at `:161`, similarly treats missing `input.locks` as null. Removing it from `first-locks-reading-lost` passes the whole host result unchanged.

The probes called the candidate's actual `run`, `zone_of`, `settings_case` and `host_case`, not replacement decoders:

```text
input.options=true/42/[]/null: rejected=false false_green=true
zone.offsets=true/42/object/missing: rejected=false false_green=true
settings missing config=true expected-same=true
host first-locks-reading-lost missing locks=true expected-same=true
```

**Fix, one fixture-reader worker with explicit ownership of both test files:** validate container types before optional-field reads; fetch required nullable fields with presence checks, then accept only null or the declared type. Decode recorded zones strictly with indexed paths. Carry paths through numeric readers too (`model.rs:80` currently calls pathless `number`). Add mutation tests exercising these real replay entry points with missing fields and each wrong type. Keep optional absence only where the contract permits it.

### B2 [proven]: valid escaped-surrogate hold text makes a recorded hold disappear

`rust/crates/squeal-ps/src/model/command_holds.rs:43` uses `Value::as_str`, and `:90` requires that conversion for `command`. A JavaScript string with a lone surrogate is a `JsString`, but cannot be a Rust `&str`; the candidate drops its entire hold. This violates the shared values-keep-their-JavaScript-type rule and this review's explicit surrogate requirement. NOTES disclosure is not an approved exception.

Call real TypeScript `parseCommandHolds` and Rust `parse_command_holds` with:

```json
{"v":1,"entries":[{"token":"t","since":1,"until":9,"command":"\ud800","wrapper":null,"child":null}]}
```

TypeScript returns one entry with the original code unit; candidate Rust returns zero. This is JSON-encoded text in a normal SQLite TEXT value, so no direct SQLite surrogate binding is required. TypeScript's public `addCommandHold` writer also accepts that typed entry and serializes it through `JSON.stringify`; the claim that no writer can preserve it does not justify narrowing this decoder.

**Fix, 032-20 worker:** keep `JsString` through hold fields and the held model/output, and other JSON-derived free strings that currently require `as_str` (including exec marks and daemon-token decoding at `work_reader.rs:186`). Encode only at boundaries where Node encodes UTF-8. Add stored-hold and exec-mark golden cases with lone surrogates, proving the record remains visible and the units survive. Keep actual enum comparisons strict.

### B3 [proven]: stable checkout collation preserves a different initial order from Node

`rust/crates/squeal-ps/src/model/checkouts.rs:200` reads unsorted filesystem entries; `:214` returns them unchanged. `:184` then sorts stably with the injected collator. TypeScript's `readdirSync` first supplies byte-sorted entries. Equal collation keys therefore retain different orders, changing the model array and the eventual JSON bytes.

On the isolated Linux sandbox, create two folders in this order: NFC `é`, then decomposed `e\u0301`. Both Node's real collator and `squeal_code::Collation::from_env` compare the names equal. Direct calls to the candidate public `list_checkouts` and TypeScript's `listCheckouts` give:

```text
Rust:       collation=Equal  checkout-order=["é","é"]
TypeScript: collation=0      checkout-order=["é","é"]
```

No markers, processes or host reads are needed. Both folders are valid unmarked entries that these functions intentionally list. The golden's ASCII names and `compare_utf16` injection cannot exercise collation ties.

**Fix, 032-20 worker:** reproduce Node's byte ordering in `entries_of` before the existing stable injected sort. Preserve directory-root order. Add canonical-equivalent folder names and recorded collation signs to the golden; do not repair this with a new final tie-break that TypeScript does not use.

### B4 [proven]: the ps golden fails the required macOS target

Exact-head Rust CI's `Cargo (macos-26)` fails `every_case_is_typescripts` at `rust/crates/squeal-ps/tests/model.rs:440`. Failures are `xdg-relative-falls-to-home`, `xdg-empty-falls-to-home`, and `xdg-unset`:

```text
output.checkouts[0].path:
  actual   $FIXTURE/repo/.git/squeal/checkouts/bad-json/tree
  expected $FIXTURE/home/.cache/squeal/checkouts/home-repo/tmp-home/tree
```

`test/contracts/ps-model/checkouts-cases.ts:213` builds the home fixture only under `.cache`. With XDG absent or invalid, production `cache_home` at `checkouts.rs:139` correctly uses `Library/Caches` on macOS, where this fixture has no checkout. Replay at `tests/ps_model/checkouts.rs:89` supplies no platform adaptation. Linux green does not meet D1/D2's platform matrix.

**Fix, one 032-20 fixture worker:** make the home-cache fixture/replay portable, for example recording a home-cache placeholder expanded to each platform's proper path, while retaining actual fallback behavior. Keep the absent/empty/relative-XDG cases and require passing exact-head macOS CI. Update `BRANCHES.md:557`'s compile-only description accordingly.

### B5 [proven]: checkout golden generation reads the real host namespace

`test/contracts/ps-model/checkouts-cases.ts:128` gives `tmp-other-namespace` a start time and `pidNamespace: "pid:[1]"`. Its `fakeKill` injection does not cover `ownerState` -> `leaseProcessAlive` -> `pidNamespace()`, which reads the real `/proc/self/ns/pid`. The review brief specifically requires **“no read of the real host in goldens.”** Rust's replay injects this boundary; the TypeScript oracle does not.

Intercepting `fs.readlinkSync` and applying `syncBuiltinESMExports`, then calling actual `checkoutLines()`, recorded:

```json
{"calls":6,"paths":["/proc/self/ns/pid"],"outputSame":true,"cases":12}
```

The interception returned a fixed different namespace instead of reading the host, and all twelve outputs still equalled the stored cases. That explains current determinism; it does not satisfy isolation. No real signal or foreign-process stat was observed on this path.

**Fix, one 032-20 oracle-fixture worker:** inject or narrowly replace the namespace/liveness read used by the checkout oracle, retaining the different-namespace case. Add a guard that fails on a real `/proc` read during generation, alongside the existing fake signal log. Keep production defaults unchanged.

## Nonblocking notes

### N1 [proven, pre-existing]: refined-revision saturation is reachable through stored text

`rust/crates/squeal-states/src/header.rs:240` still casts a finite integral double to `i64`. An actual temporary database passed through the real private `read_refined` returned:

```text
raw="1e20"                  Number=100000000000000000000 read_refined=Some(9223372036854775807)
raw="0x10000000000000000"   Number=18446744073709552000  read_refined=Some(9223372036854775807)
raw="\u00851"              Number=NaN                   read_refined=None
```

TypeScript `readRefined` keeps the first two numbers. Thus saturation is reachable at the accepted stored-value boundary; it is not ruled out by the finite/integer checks. The decimal defect and narrowing predate this range. Consolidation also admits the hex form through the correct shared converter. No ordinary Squeal revision writer producing an out-of-i64 refined revision was demonstrated; revisions are persisted as SQLite integers. This is a follow-up note, not a new blocker for the unchanged cast. A repair should keep the refined value as a JavaScript number through comparisons and output, with large stored-text cases.

The U+0085 change is correct: JavaScript does not trim it, so it yields NaN, `refinedRevision: null`, `runnerPartPending: false`. Comparison against the base shows **no existing status-states case changed**: `numbers-refined-next-line` is a new case. Other old converter consumers' goldens are unchanged and pass.

### N2 [proven coverage explanation error]: another uid does not require root

`rust/crates/squeal-ps/BRANCHES.md:173` says the other-uid discovery arm needs a root-owned fixture. `places.uid` is already injected: leave the fixture files alone and provide a different uid. Add that inexpensive case and correct the explanation. The other inspected untaken-arm reasons fit: strict-schema guards, constant docker arguments, unused mark fields, races, and live-WAL behavior independently covered by store tests. The home fallback/macOS omissions are addressed by B4, and collation coverage by B3.

## What fits

- The 500 work, 215 detail, 477 text-helper and 61 ps-model cases replay on Linux. New source views use contextual typed decoders; no source-view counterexample was found. B1 concerns the fixture readers.
- `toLocaleString("en-US")`'s reachable integer grouping was independently compared on 27,720 two-significant-digit integers across powers through `10^307`, with no difference. Inspection/goldens cover `replaceAll` dollar substitutions, the declared `baseOf`/`posix.relative` domain, ISO TimeClip/range errors, slice coercion (negative/fractional/NaN/infinities), and recorded zones around clock changes.
- Work and detail both call the single `squeal-text/src/daemon.rs`; no second daemon renderer was added. Local clock renderers use `&dyn Zone`. The human-accepted copied/missing-localtime exception is unchanged and was not reopened.
- The full `Number(text)` converter now has one home in `squeal-keys::js_number`; ps, presence and sections re-export it, states wraps it to map NaN to None. The exact-significand/guard/sticky radix rounding is retained. Text held no general converter copy. Presence's loadavg read now goes through `ProcRoot`.
- New `squeal-store::read_only` leaves the existing status read path unchanged. Its passing tests discriminate immutable reads with neither sidecar, live WAL-only commits, refusal of WAL frames without SHM, and a checkpoint during an immutable read. The TypeScript-disclosed check/open race remains shared behavior.
- Source, monotonic/wall clocks, directories, uid, environment, commands, liveness and collation are explicit Rust model inputs. The sample-window sleep belongs to Wave 3c's snapshot; the model performs no hidden wait. The TypeScript checkout oracle leak is B5.
- `groups.rs`'s two visibility changes are crate-private, supporting `deferred.rs` without exporting `Select` or changing existing group behavior. This outside-list edit is a small, justified seam for `keying_deferred`, not a separate blocker. Future workers still need explicit ownership before editing shared files.
- The documented depth-1,000 shared JSON parser limit is pre-existing and already recorded in Wave 1-r2 N2/status; retain it as a limit, not a new parity claim. Unlike that accepted prior limit, the newly introduced surrogate drop is B2.
- No private fixture content was identified; exact-head private CI passes after the coordinator's two-line repair. The initial head's private-check failure is closed.

## Inputs for the repair and next wave

Dispatch B1 as a fixture-decoder repair with explicit ownership of both Rust test readers. B2–B5 fit the ps worker, split further if needed: surrogate-preserving model fields; initial directory ordering plus real collation cases; portable home-cache replay; isolated TypeScript namespace reads. Keep TypeScript behavior and existing golden outputs, except deliberate additions/portable placeholders, unchanged.

Wave 3c must decode each snapshot view once, pass `Local`, current wall time, `baseOf(root, cwd)`, command/full/locked options and production collation; propagate `InvalidTime` instead of printing a replacement. Assemble ps in the documented stage order, with injected two-sample sleep, source and places, and close read transactions before waiting. Keep the new immutable opener separate from status's established read path. Re-review the repairs and require the exact candidate's macOS Rust job to pass before landing. Pending TS CI and the missing benchmark comparison remain explicitly unverified.
