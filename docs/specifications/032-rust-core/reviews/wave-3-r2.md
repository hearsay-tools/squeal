# Wave 3, round 2 review: FAIL

Candidate: `5990767127121c7f66c465ad917b940a5fd323fa`, branch `cand/032w3`.
Repair range: `ce02173d01..5990767127`, rows 032-17 and 032-18.
Prior findings: `reviews/wave-3.md`.
Verdict: **FAIL**, one proven blocker: round-1 B3 remains in the system-zone fallbacks. Round-1 B1, B2 and N3 are fixed. Three nonblocking notes below include the two deliberately deferred notes. Review only; this file is the only repository change.

## Verification

`git rev-parse HEAD` returned the requested candidate; `git status --short` and `git diff --check` were empty. Heavy checks ran on a fresh, owned boat.dev Ubuntu 24.04 sandbox, with Node 26.13.0, pnpm 12.15.0 and Rust 1.100.1. The transferred tracked tree was independently indexed: `git write-tree` equalled the candidate tree, `aa30b38aefdadef444e160853abb9f3806e4d55a`. Writing the original commit object reproduced the candidate SHA. All gates below ran before the probes changed sandbox system files. Builds and final `git status --short` left no tracked drift.

| Command or evidence | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile`, locally and on boat | Exit 0; lockfile unchanged; pnpm 12.15.0 |
| `pnpm run lint` | Exit 0; `Checked 5294 files in 5s. No fixes applied.` Three warnings and two informational diagnostics in unchanged files |
| `pnpm run typecheck` | Exit 0; `tsrs --fast --noEmit` |
| `pnpm run build` | Exit 0; no tracked drift, including plugin bundles |
| From `rust/`: `nice ~/.cargo/bin/cargo fmt --check` | Exit 0 |
| From `rust/`: `nice ~/.cargo/bin/cargo clippy --locked --all-targets -j 2 -- -D warnings` | Exit 0; dev profile finished in 11.87 s |
| From `rust/`: `nice ~/.cargo/bin/cargo test --locked -j 2` | Exit 0; 183 passed, zero failed, one ignored helper. Includes Darwin recorded and production-zone replays, the `status-states` golden, enum refusal tests, strict command-output tests and all three crates' Node zone comparisons |
| From `rust/`: `nice ~/.cargo/bin/cargo build --locked -j 2` | Exit 0 |
| `SQUEAL_BIN=$PWD/rust/target/debug/squeal timeout 600 pnpm exec vitest run test/contracts/cli/ test/contracts/status-text/ test/contracts/ps-source/ test/contracts/presence/` | Exit 0; seven files, 95 tests passed, 16.14 s; includes all 77 CLI parity cases |
| `squeal checks`; `squeal status --wait 60000 rust/crates/squeal-zone/src/lib.rs test/contracts/status-text/status-text.test.ts test/contracts/ps-source/ps-source.test.ts test/contracts/presence/` | Revision 0: all three selected contract files current, no failures. Exit 3 because Rust has no TS test closure. Worktree: zero known failures, one of 2,842 files unknown |
| Same Squeal status pull with just the three contract paths | Exit 0; three current results, zero failures; one unrelated worktree file still unknown, nothing pending |
| External probe linked against the candidate's actual libraries and real `squeal-ps/tests/common`; old source modules from `ce02173d01` compiled separately into that probe | B1, B2 and N3 old/new results below. No candidate source was replaced |
| External Rust/Node comparison, both directions, eight instants and five local field sets per environment | 121 environment combinations, 1,573 comparisons. 55 `TZ` settings including unset on the default host; six settings each with symlink and regular-file system zones Warsaw, UTC, GMT, WET and Etc/UTC; six settings with `/etc/localtime` missing. The two round-1 rules were included throughout. B3 failures below |
| Additional short-ID probes | 12 environments, 156 comparisons: symlink system IDs `WET`, `Eire`, `Cuba`, `Europe/Warsaw`, each with the two round-1 rules and unset. Raw-offset acceptance/rejection agrees with Node; WET's historical data difference is N3 |
| Exact-head [Rust CI 48955566240](https://github.com/hearsay-tools/squeal/actions/runs/48955566240) | Passed on Ubuntu x64, Ubuntu arm64 and macOS 26 |
| Exact-head [Rust parity 48955566176](https://github.com/hearsay-tools/squeal/actions/runs/48955566176), [Private material 48955566149](https://github.com/hearsay-tools/squeal/actions/runs/48955566149) | Both passed |
| Exact-head [TS CI 48955566187](https://github.com/hearsay-tools/squeal/actions/runs/48955566187) | Still in progress when inspected; Node 26 passed, Node 22 shards and Node 24 pending. No full-suite pass claimed |

`squeal` means `~/.codex/plugins/data/squeal-hearsay/bin/squeal`. Explicit targeted runs are required by the review brief; pnpm on boat was invoked through Corepack. No full TypeScript suite was run or requested. Unverified, not findings: no independent Node 22.19 run; macOS evidence is exact-head CI. These helper/source changes require no daemon/store/scheduler/hook benchmark under process step 6c.

After writing only this report, the final Squeal pull at revision 1 still showed all three selected contracts current, zero worktree failures and one unrelated unknown file. This report-only dirty-tree observation does not replace the clean-candidate gates above.

The system-file probes used child-process environments, saved and restored `/etc/localtime`, and left the host untouched. For the four-character check, absent legacy aliases `Eire` and `Cuba` were temporarily materialized as regular copies of the sandbox's `Europe/Dublin` and `America/Havana` files, then removed. This preserves the four-character name through `realpath`; a symlink alias resolving to a longer canonical name would not test that branch.

## Prior findings verified

### Round-1 B1: fixed, with a failing old case

The public `ProcSource` probe again read `proc/42/stat` under an injected root:

```text
42 (x) S 0x100000000000008000000000000000001 + eighteen " 0" fields
```

Both TypeScript's real `createProcSource({ root, run: () => null }).processTable([42]).get(42)` and candidate Rust returned `ppid=3.4028236692093854e+38`, IEEE-754 bits `47f0000000000001`. The old converter from `ce02173d01`, on that same literal, returned `47f0000000000000`. The candidate now accumulates exact significand, guard and sticky bits and rounds once. The committed stat golden includes this literal, binary/octal, the `u128` boundary, carries and overflow; the converter tests and golden passed.

### Round-1 B2: fixed, with four failing old cases

The independent probe again selected `ps-fails-and-empty`, replaced `input.outputs.ps` with each of `true`, `42`, `[]`, `{}`, and called the real `common::darwin::darwin_case`:

```text
ps=true new rejected=true old false green=true
ps=42   new rejected=true old false green=true
ps=[]   new rejected=true old false green=true
ps={}   new rejected=true old false green=true
```

The old decoder replayed every entire result and command log equal to the stored output. The new decoder fails with the output's path. All initial Darwin outputs, changed Darwin outputs, initial `ss` and changed `ss` now call the strict reader at `rust/crates/squeal-ps/tests/common/mod.rs:99`. Committed tests mutate each initial command field and both replay families' changed-output boundaries with all four wrong types and a missing field. Valid null and text still decode. The complete Darwin and Linux goldens pass.

### Round-1 N3: fixed, with failing old cases

The independent old/new probe decoded `{"revision":1,"daemon":{"state":"bogus"}}`, then a header whose holder had `kind:"bogus"`. The old `TierHeader::decode` accepted both; the candidate rejected both. `HolderKind` and `DaemonState` enforce the TypeScript domains; formatting callers use those enums. The candidate also enforces literal `true` for `self`, `pausesOnly` and `noEarlierPass`. The four new decoder tests pass, including every valid holder/daemon value and false/null/unknown-name refusals.

### Round-1 B3: repaired for the original host, incomplete for other system-zone forms

On the sandbox's original `/etc/localtime -> /usr/share/zoneinfo/Etc/UTC`, both original rules now agree with Node in both directions. At `1782907200000` (2026-07-01T12:00Z), both production consumers read offset 0; local fields `[2026,6,1,12,34,56]` map to `1782909296000`. The old production implementations read respectively -4 h and +3 h, mapping those fields to `1782923696000` and `1782898496000`. The independently compiled old text and ps zones both reproduce the old error. Symlink and regular Warsaw also agree now. The remaining counterexamples follow.

## Blocker

### B1 [proven; round-1 B3 remains]: copied and missing system-zone files bypass ICU's remaining resolution steps

`rust/crates/squeal-zone/src/icu.rs:116` converts a regular `/etc/localtime` directly to `HostId::Contents`, and `icu.rs:183` returns its rules without recovering an ID or applying the 3-to-4-character raw-offset check. A missing file becomes `HostId::Utc` and unconditional UTC at `icu.rs:182`, omitting ICU's libc-abbreviation/remapping fallback. Neither shortcut matches Node. The coordinator explicitly retained **"local time that agrees with Node's"**, without a scope exception.

On the same isolated Ubuntu host and Node 26.13.0, using the unchanged candidate libraries, the original round-1 rules give:

| `/etc/localtime` | `TZ` | Offset at 2026-07-01T12:00Z, Node / Rust | Local `[2026,6,1,12,34,56]` to epoch ms, Node / Rust |
| --- | --- | --- | --- |
| Regular copy of `Etc/UTC` | `EST5EDT,M3.2.0,M11.1.0` | -18,000,000 / 0 | 1782927296000 / 1782909296000 |
| Regular copy of `Etc/UTC` | `XXX-2YYY,M3.1.0,M10.1.0` | +7,200,000 / 0 | 1782902096000 / 1782909296000 |
| Missing | `EST5EDT,M3.2.0,M11.1.0` | -14,400,000 / 0 | 1782923696000 / 1782909296000 |
| Missing | `XXX-2YYY,M3.1.0,M10.1.0` | +7,200,000 / 0 | 1782902096000 / 1782909296000 |

Reproduce the system setups only on a sandbox, saving/restoring the original file:

```sh
sudo rm /etc/localtime
sudo cp /usr/share/zoneinfo/Etc/UTC /etc/localtime
# Start a fresh Node and Rust process per TZ; then repeat after removing /etc/localtime.
```

In Node, compare `-new Date(1782907200000).getTimezoneOffset() * 60000` and `new Date(2026,6,1,12,34,56).getTime()`. In Rust, compare `Local.offset_ms(1782907200000.0)` and `local_time_ms(&Local, [2026.0,6.0,1.0,12.0,34.0,56.0]).0`. The shared re-exports make both text and ps consumers use the same failing resolver.

This is resolution, not disagreement between timezone database releases. UTC has the same zero-offset data in both. ICU's `uprv_tzname` searches a copied file for its system ID, then `detectHostTimeZone` checks short IDs against the actual rule's raw offset. With a missing file, ICU falls through to `remapShortTimeZone`/`tzname`, not assumed UTC: the EST/EDT pair resolves to New York, whereas the unknown XXX/YYY pair eventually uses a fixed +2 h. These branches are explicit in ICU `release-78.1`, `icu4c/source/common/putil.cpp`, `uprv_tzname` and `remapShortTimeZone`.

The length rule itself works when a name survives the resolver: symlink WET (three characters), Eire and Cuba (four) agree under both original rules. Eire rejects the mismatched raw offsets; Cuba keeps its DST rules when its -5 h raw offset agrees, and rejects the +2 h rule. Longer Warsaw keeps its system rules. A copied file bypasses that otherwise working rule. Regular WET also reproduces the failure at modern instants. A regular GMT copy happened to agree here; that does not make direct content use equivalent to ICU's ID search.

**Fix, one 032-17 owner:** complete the system-ID resolution in the shared crate. Recover the ID for a copied localtime file and feed it through the same known-ID/raw-offset decision; model the real abbreviation and remapping fallback when localtime cannot be resolved/read. Keep environment reads free of mutation and keep the injected `Files` boundary. Add explicit copied-UTC and missing-file cases under both original rules, with Node-derived forward and inverse expectations; the current symlink-only unit fixture and normal-host subprocess test cannot detect these omissions. Re-run the existing goldens. The NOTES disclosure that `searchForTZFile` is not ported is not an approved parity exception.

## Nonblocking notes

### N1 [proven duplication; deferred by decision]: Number converter copies

Round-1 N1's number-converter work remains for Wave 3b. The zone half is resolved: both consumers now use `squeal-zone`, including the inverse conversion. No additional consolidation is required by this review.

### N2 [proven API restriction; deferred by decision]: `cap` and `list_paths` use `usize`

Round-1 N2 remains for Wave 3b. The new NOTES correctly state the restricted input domain. This review does not reopen it.

### N3 [proven, nonblocking disclosure]: host TZif and ICU data can disagree

This limitation is documented, not hidden: `rust/crates/squeal-zone/NOTES.md:30` gives a Node-22 historical example; `NOTES.md:34` explicitly names database-version and absent-legacy-ID differences. The text and ps NOTES also point to it. The review sandbox actually had host tzdata **2026a**, while Node 26.13 used ICU 78.3/tzdata **2026e**.

The expanded default-host probe found historical differences under CET, EET, MET, WET, EST, HST and Iceland. For example, WET at epoch 0 reads offset 0 from Rust and +3,600,000 from Node, and at 1900-01-01 reads 0 versus -2,205,000. The inverse 1900 midnight differs too. These are concrete examples of the documented data/alias limitation, kept separate from B1's modern UTC-resolution failures. Preserve the disclosure; these results do not establish parity across database releases.

## What fits and inputs for the next wave

- The new crate has no runtime dependencies, unsafe code, FFI, environment setters/removers or process-global cwd changes. Its only production environment access is a `TZ` read inside `OnceLock`. Tests set environments on child commands. Source inspection confirms the safety requirement.
- Original B1, B2 and N3 are closed. All required gates and the previously passed Darwin, states and CLI regressions remain green. Other round-1 conclusions were not re-prosecuted.
- Repair the remaining system-zone resolution once in `squeal-zone`; keep `Zone` injection and both consumer re-exports. No TypeScript behavior change is authorized. Wave 3b still inherits the prior renderer/ps interfaces, decoder rules and command budgets, plus the deliberately deferred N1/N2 work.
- No further nits. Candidate TS full-suite CI remained pending at the last inspection; it is not supplied by the targeted passes above.
