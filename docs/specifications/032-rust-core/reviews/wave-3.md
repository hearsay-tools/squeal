# Wave 3 review: FAIL

Candidate: `ce02173d016736edbca9c86c6de9d3733a0be136`, branch `cand/032w3`.
Range: `907868dfff..ce02173d01`, rows 032-17 and 032-18.
Verdict: **FAIL**, three proven blockers (B1 to B3), three nonblocking notes (N1 to N3).
Review only. No product, contract, board or status file changed.

## Verification

The local worktree was clean at the requested HEAD. Heavy checks ran on a fresh boat.dev sandbox with Node 26.13.0, pnpm 12.15.0 and Rust 1.100.1. The transferred tracked tree was independently indexed: `git write-tree` returned `22c6782e88de53e358d6c550b8ecbf1cc9b415e9`, equal to the candidate tree. The original commit object reproduced the candidate SHA. Build and final `git status --short` were empty. External probes linked the candidate's actual libraries and test decoder, without editing that tree.

| Command or evidence | Actual result |
| --- | --- |
| `git rev-parse HEAD`; `git status --short`; `git diff --check` | Requested candidate above; clean; exit 0 |
| `pnpm install --frozen-lockfile`, locally and on boat | Exit 0; lockfile unchanged; 325 packages |
| `pnpm run lint` | Exit 0; 5,299 files checked; three warnings and two informational diagnostics in unchanged files; no fixes |
| `pnpm run typecheck` | Exit 0; `tsrs --fast --noEmit` |
| `pnpm run build`; `git status --short` | Exit 0; no tracked drift, including plugin bundles |
| From `rust/`: `nice ~/.cargo/bin/cargo fmt --check` | Exit 0 |
| From `rust/`: `nice ~/.cargo/bin/cargo clippy --locked --all-targets -j 2 -- -D warnings` | Exit 0; dev profile finished in 16.99 s |
| From `rust/`: `nice ~/.cargo/bin/cargo test --locked -j 2` | Exit 0; 169 tests passed, zero failed, one ignored helper (`hold_a_permit`, deliberately started by other tests). Includes both new goldens, local-zone subprocess tests, standing-group tests, Linux live source and presence tests |
| From `rust/`: `nice ~/.cargo/bin/cargo build --locked -j 2` | Exit 0; supplies the binary for the next command |
| `SQUEAL_BIN=$PWD/rust/target/debug/squeal timeout 600 pnpm exec vitest run test/contracts/cli/ test/contracts/status-text/ test/contracts/ps-source/ test/contracts/presence/` | Exit 0; seven files, 95 tests passed, 22.04 s. Both drift tests ran; CLI parity ran 77 cases |
| `squeal checks`; `squeal status --wait 60000` with both new Rust zone paths and both drift-test paths | First wait timed out during discovery. Later: both selected TS test files current, no failures; exit 3 because Rust files have no TS test closure |
| `squeal status --wait 60000 test/contracts/status-text/status-text.test.ts test/contracts/ps-source/ps-source.test.ts test/contracts/presence/` | Revision 0: three selected test files current, no selected failures. Whole worktree: one known failure outside this diff, 345 of 2,842 files unknown, nothing pending |
| External Rust probe linked against `squeal-ps`, `squeal-text`, `squeal-json` and the real `tests/common` decoder; TypeScript probe through real `createProcSource` | Reproduced B1 and B2 below |
| Rust/Node child-process comparison with `TZ` unset, empty, `Squeal/No_Such_Zone`, `UTC`, `Europe/Warsaw`, `Asia/Kolkata`, `America/St_Johns` | Both production offset implementations, clock text and inverse local-date conversion agreed at all probe inputs, including spring gaps and autumn overlaps. The committed subprocess tests also passed their date-range and 1900 cases |
| Same production probe with POSIX-rule `TZ` values | Reproduced B3 below in both directions |
| Exact-head [Rust CI 48952426114](https://github.com/hearsay-tools/squeal/actions/runs/48952426114) | Passed on Ubuntu x64, Ubuntu arm64 and macOS 26 |
| Exact-head [Rust parity 48952426150](https://github.com/hearsay-tools/squeal/actions/runs/48952426150), [Private material 48952426151](https://github.com/hearsay-tools/squeal/actions/runs/48952426151) | Both passed |
| Exact-head [TS CI 48952426149](https://github.com/hearsay-tools/squeal/actions/runs/48952426149) | Passed: all six Node 22 shards and Node 24/26 jobs; nightly and bundle-version jobs skipped as configured |

`squeal` above means `~/.codex/plugins/data/squeal-hearsay/bin/squeal`. Explicit targeted runs are required by this review brief; no full TypeScript suite was run or requested. On boat, pnpm was invoked through Corepack at the pinned version.

Squeal's unrelated `test/harness/latency.test.ts:274` failed its strict 80 ms bound at the clean candidate: first `session-start: expected 80 to be less than 80`. `squeal retry test/harness/latency.test.ts --reason load` ran once and still failed, now `post-tool-batch: expected 81 to be less than 80`. `squeal why` was read for both results. This range changes none of that hook's TypeScript or bundles; no wave defect is inferred from this timing result. Its failure remains known and is not reported as passing.

The final Squeal pull after writing only this review, revision 1, still had all three selected contract files current, one unrelated latency failure and 193 of 2,842 worktree files unknown, nothing pending. This report-only dirty-tree observation is not substituted for the clean-candidate verification above.

Unverified, not findings: no independent Node 22.19 run was made here. macOS evidence is exact-head CI, not a local Mac. No benchmark comparison was supplied; these helper/source rows change no running daemon, scheduler, hook or store writer, so process step 6c does not require one.

## Blockers

### B1 [proven]: long radix numbers round differently from `Number(text)`

`rust/crates/squeal-ps/src/js.rs:92` handles a radix integer past `u128` by repeatedly multiplying and adding in `f64`. That rounds intermediate values. ECMAScript converts the exact integer with one final rounding. The brief requires JavaScript numeric behavior at its edges, and row 032-18 requires the same result over the same `/proc` tree.

Create `proc/42/stat` under an injected root with:

```ts
"42 (x) S 0x100000000000008000000000000000001" + " 0".repeat(18)
```

Call TypeScript `createProcSource({ root, run: () => null }).processTable([42]).get(42)` and Rust `ProcSource::new(root).process_table(Some(&[42.0]), None)`. Both return a row. Its `ppid` differs:

| Reader | `ppid` as JavaScript numeric text | IEEE-754 bits |
| --- | --- | --- |
| TypeScript, Node 26.13 | `3.4028236692093854e+38` | `47f0000000000001` |
| Candidate Rust, actual public source | `3.402823669209385e+38` | `47f0000000000000` |

`proc_parse.rs:64` calls this converter and `proc_parse.rs:67` accepts the result as an integer, so it is not rejected as a malformed row. The existing small-hex golden case does not cover this branch. The kernel normally writes decimal stat fields, but the contract explicitly exercises the parser's accepted hex/exponent fields and permits an injected tree; this is a break within that tested input domain.

**Fix, 032-18 owner:** convert power-of-two radix literals with one final rounding, retaining guard and sticky bits beyond the significand. Cover the `u128` boundary, this tie-plus-low-bit case, carries and overflow in the real stat golden. Keep the integer acceptance and output types unchanged. Existing converter copies outside this range are not extra blockers; see N1.

### B2 [proven]: wrong command-output types silently decode as `null`

The shared wave rule says: **"a golden decoder fails on a value of the wrong type."** `rust/crates/squeal-ps/tests/common/darwin.rs:125` instead calls `as_str().map(str::to_owned)`: Boolean, number, array, object and null all become `None`. The same issue exists at `tests/golden.rs:57` for initial `ss`, `tests/golden.rs:32` for a changed `ss` output, and `tests/common/darwin.rs:97` for changed macOS output.

The independent probe used the real `common::darwin::darwin_case` and `recorded_zone`, not a copy of the decoder:

1. Load `ps-source.jsonl`, select `ps-fails-and-empty`.
2. Replace only `case.input.outputs.ps`, initially `null`, with each value below.
3. Run the entire case and compare its full serialized result and command log with the stored output.

Actual results:

```text
wrong ps=true accepted; full output matches=true
wrong ps=42 accepted; full output matches=true
wrong ps=[] accepted; full output matches=true
wrong ps={} accepted; full output matches=true
```

These are false green Rust contract replays: no decode failure occurs. The normal drift test still correctly compares generated TS outputs with the file; that does not satisfy the separate decoder rule.

**Fix, 032-18 owner:** introduce a strict required nullable-text reader: only explicit null becomes `None`, only text becomes `Some`, missing or any other type fails with the field path. Use it for every initial and changed command output, and add negative decoder tests for all wrong JSON types and missing fields. Keep valid null failure cases and the generated golden unchanged.

### B3 [proven]: libc's POSIX `TZ` interpretation is not V8's

Row 032-17's outcome requires **"local time that agrees with Node's"**; the local-time section says **"Rust must agree"**. The production implementations directly use libc's `TZ` interpretation at `rust/crates/squeal-text/src/zone.rs:59` and `rust/crates/squeal-ps/src/date.rs:36`. Passing the six named-zone cases does not establish that equivalence for another `TZ` spelling. No POSIX-rule exception is documented.

On the same Linux boat sandbox, with its normal UTC system zone, start a fresh Rust probe and Node 26.13 process with:

```text
TZ=EST5EDT,M3.2.0,M11.1.0
```

Actual results from the candidate's production zones and real Node `Date`:

| Operation | Node | Candidate Rust |
| --- | --- | --- |
| Format instant `1774747800000` (`2026-03-29T01:30:00Z`) | `01:30:00`, offset 0 | `21:30:00`, offset `-14400000`, in both zone implementations |
| Construct local `[2026, 2, 29, 2, 30, 0]` | `1774751400000` (`02:30Z`) | `1774765800000` (`06:30Z`) |

The inverse call is the public `local_time_ms(&LocalZone, fields)`, which `DarwinSource::local_time` uses for `ps lstart`. Another independent spelling, `XXX-2YYY,M3.1.0,M10.1.0`, gives Node text `01:30:00` versus Rust `04:30:00`, and local-date instants `1774751400000` versus `1774740600000`. This is environment resolution, not stale tzdata or a race.

**Fix, shared local-time owner:** reproduce Node/V8's resolution of `TZ` before using the required `localtime_r` backend, for both formatting and inverse conversion. Add a child-process case for a POSIX-rule spelling to both directions; retain the six named zones and unset case. If the intended supported domain is only named IANA zones plus the current explicit fallbacks, obtain and record a spec exception instead of claiming unconditional Node agreement. One worker can own this shared boundary; do not silently pick different policies for text and ps.

## Should-fix notes

### N1 [proven duplication, plausible drift risk; nonblocking]: give JS numbers and zones one owner in Wave 3b

The new converter at `squeal-ps/src/js.rs:34` joins copies in `squeal-presence/src/js.rs:8` and `squeal-sections/src/js_number.rs:6`. The new `Zone`/libc implementation is duplicated between `squeal-text/src/zone.rs:13` and `squeal-ps/src/date.rs:13`. Their NOTES already identify the duplication.

Each `tzset` is protected by its own `Once`; a process using both crates can call it twice, once per implementation. The libc calls are the reentrant reads with stack-owned output buffers. No race or unsafe concurrent environment mutation was established here. Duplication alone is not a blocker, and collapsing a trait solely for style is unnecessary to pass this review. B1 and B3 are the concrete behavior failures.

Wave 3b should put each conversion policy in one shared home and adapt both callers. Preserve injected zones, negative instants, historic offsets with seconds, `TimeClip`, DST gaps/overlaps and the decoder boundaries. Keep one process-level initialization policy rather than making future consumers choose between two `Local` implementations.

### N2 [proven API restriction; nonblocking]: `max` loses its JavaScript numeric domain

`squeal-text/src/words.rs:29` and `words.rs:106` take `usize` for `cap` and `list_paths`; `tests/golden.rs:125` and `:136` cast the TS number to it. Negative, fractional and nonfinite numbers therefore have no faithful input representation. For example, TS `cap("abcdef", NaN)` is `"..."`; the Rust golden's saturating cast produces max 0 and `"abc..."`.

Current status callers use fixed integer caps and the default path limit, so no renderer-reachable failure was found. Document that restriction explicitly or retain `f64` and implement JS slice coercion before expanding these helpers' use. Add edge cases rather than letting the golden cast define the policy.

### N3 [proven documentation/decoder mismatch; nonblocking]: not every enum text is checked

`squeal-text/NOTES.md` promises an unknown enum text fails decode, but `views.rs:255` reads `SlotHolder.kind` as arbitrary text and `views.rs:281` does the same for daemon state. Thus `"bogus"` is accepted. `src/core/types/standing.ts:495` names the holder domain `live|stale|missing|unreadable`; `types/status.ts:552` names daemon state `alive|down`.

Primitive wrong types fail, and no valid-input output divergence follows from this omission. In Wave 3b, enforce these domains at the existing decode boundary and add negative cases, or narrow the NOTES claim. This is separate from B2's explicit wrong-runtime-type rule.

## What fits

- The two contracts call actual TS implementations and compare the entire serialized regenerated file. Rust replays actual helpers/sources. A covered TypeScript behavior change changes the drift result; neither side just echoes stored output. The 458 status-text cases and 27 ps-source cases use fixed clocks, command outputs and injected host values. Linux ownership is recorded as `"self"`, not a host uid; no volatile device/inode key is frozen. Fixture paths and environments contain no private material found in this review; exact-head Private material CI passed.
- Within the ported files, the NOTES map the reachable branches and name unreachable branches or races. Numeric fixtures include signed zero, nonfinite values, exact-double `toFixed` ties, large/tiny decimal output and fractional counts. B1 identifies the uncovered long-radix branch. There is no `toLocaleString("en-US")` call in these five text-helper files; the number formatter for section rendering remains a Wave 3b obligation.
- Dynamic status text keeps `JsString`; stat `comm` and state preserve UTF-16 slicing, including a split surrogate. New numeric output delegates `String(n)` to `squeal-json`. No reachable surrogate loss was found in the helper paths reviewed.
- For the named zones, local formatting and inverse conversion agree with V8, including both sides of Warsaw/St. John's changes. Inverse conversion chooses the earlier instant in an overlap and the pre-change offset in a gap. Tests isolate process `TZ`; golden replay uses injected recorded offsets. B3 limits the broader production claim.
- Moving `standing_groups::group_id` to local time intentionally changes grouping relative to the old Rust UTC implementation. This restores TypeScript's grouping: Warsaw's two fall-back instants share one clock-text group; equal UTC clock times on opposite-offset days can split. The new twelve-case golden and states tests prove this. `status --json` exposes the resulting groups, but the change follows TypeScript's existing `groupId`, not a new output policy. Existing CLI parity passes. Future JSON cases should retain a DST grouping fixture as the assembly grows.
- The touched presence stat and namespace reads delegate to `ProcRoot::host()`. All new source `/proc` reads use the injected root. The pre-existing fixed `/proc/loadavg` in untouched presence load code is outside this row. Presence's golden is unchanged and passes.
- Signed `ss` socket inodes, a bound socket without a file inode from the `/proc/net/unix` fallback, abstract/unbound sockets, missing pressure files, unreadable fd/environ and vanished processes follow TS. Missing reads remain optional. Darwin's process-table failure deliberately remains `TableError`, as TS throws; a failure preserves its last successful table for later cmdline/memory reads. That documented exception is not a violation newly introduced by this port.

## Inputs for the repair and Wave 3b

1. Repair B1/B2 within 032-18's converter, strict fixture decode and focused contract/tests. Repair B3 at the shared time-zone boundary or return an explicit human-approved scope exception. No review finding authorizes changing TypeScript behavior.
2. Status renderers should decode the typed `squeal-text` views once, keep `JsString` through assembly and inject one zone consistently. Do not recover a wrong type with an empty/default value. Preserve the existing unavailable-object diagnostics and optional-store read budgets from prior waves.
3. The next ps layer should consume `PsSource`/`ProcessTable` in Map order, retain `f64` pids, distinguish missing reads from empty lists and retain the Darwin table-error behavior. `host_source` chooses production; fixtures use `ProcSource::new(root).with_runner(...)` and `DarwinSource::new(run, os, now, zone)`.
4. Keep command-runner budgets at two seconds and 16 MiB, the root injection, and the absence of environment capture beyond `SQUEAL_DAEMON_CHILD`. Snapshot/model/CLI wiring remains row 032-20, not a missing deliverable of this wave.
5. Consolidation is N1 for Wave 3b, not an extra blocker on its own. Preserve all currently passing contracts and CLI cases while adding the concrete missing cases above.
