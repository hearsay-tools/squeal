FAIL 21e36346d1c274ac5e224f1038a2b8d3e53d808b

One proven blocker, two nonblocking notes. Reviewed `bde1cbd87c..21e36346d1`, exactly the supplied candidate on `cand/032w2`: nine commits, 48 changed files. Review branch: `cez/392e02c4`. Only this report is committed by the reviewer.

## Verification

Baseline checks ran on the clean candidate. Install and build left no tracked changes. Probes lived outside the repository; mutations used an external snapshot and changed test expectations only. They were restored and their targeted checks passed again. Rust commands ran from `rust/`, on the pinned toolchain through `~/.cargo/bin`, with `nice -n 10` and `-j 2`. No local full Vitest suite or benchmark ran.

In the table, `squeal` means the session launcher `~/.codex/plugins/data/squeal-hearsay/bin/squeal`. Commands requiring local ignored bundles used `squeal hold --`. Targeted parity runs were required by this brief; Rust and external probes are outside Squeal's coverage.

| Actual command | Actual result |
|---|---|
| `git rev-parse HEAD`; `git status --short`; `git log --oneline --name-only bde1cbd87c..HEAD` | Requested SHA; clean tree; row 032-10's three commits and row 032-07's five stay within their ownership. The ninth is the coordinator's workflow integration. No `src/`, frozen surface, bundle or version change |
| `pnpm install --frozen-lockfile` | Exit 0; lockfile up to date; 325 packages reused, none downloaded |
| `pnpm run lint`; `pnpm run typecheck`; `pnpm run build` | All exit 0. Biome: 5,199 files, three warnings and two informational diagnostics. No tracked build drift |
| `nice -n 10 ~/.cargo/bin/cargo build --locked -j 2 -p squeal-cli` | Exit 0; debug binary built, 16.95 s |
| `nice -n 10 ~/.cargo/bin/cargo fmt --check`; `nice -n 10 ~/.cargo/bin/cargo clippy --locked -j 2 --all-targets -- -D warnings`; `nice -n 10 ~/.cargo/bin/cargo test --locked -j 2` | All exit 0; 99 Rust tests passed. Includes 102 reproduced key vectors with 16 pending corpus-key vectors, both 1,200-string collator corpora, policy tests, layout ids, store tolerance/WAL tests and rows round trip |
| `squeal hold -- env SQUEAL_BIN=$PWD/rust/target/debug/squeal timeout 600 pnpm exec vitest run test/contracts/cli/ --maxWorkers=2` | Exit 0; four files, 53 tests passed, including 40 parity cases; 5.98 s |
| Same command with `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH` | Exit 0; four files, 53 tests passed; 7.02 s |
| `squeal hold -- env SQUEAL_BIN=$PWD/test/contracts/cli/squeal-ts.sh SQUEAL_BIN_KIND=typescript timeout 600 pnpm exec vitest run test/contracts/cli/ --maxWorkers=2` | Exit 0; four files, 53 tests passed; 9.51 s |
| `squeal hold -- env -u SQUEAL_BIN -u SQUEAL_BIN_KIND timeout 600 pnpm exec vitest run test/contracts/cli/ test/helpers/squeal-bin.test.ts --maxWorkers=2` | Exit 0; 15 tests passed, 40 parity cases skipped. The helper's default Node/script argv remains covered |
| `squeal hold -- timeout 600 pnpm exec vitest run --config /tmp/032w2-probes/vitest.config.mjs --maxWorkers=2` | External fixture probe: 82 subprocess comparisons against the committed TypeScript bundle; 78 byte/exit matches and four locale mismatches, all B1. Probe deliberately asserted no differences and exited 1 |
| Same Vitest invocation with `/tmp/032w2-probes/locale.config.mjs` | Exit 0; 44 comparisons on a two-function store, covering 11 environment combinations on Node 22.19 and 26.13. Exactly eight expected text/JSON mismatches for empty `LC_ALL` or `LC_MESSAGES`; all other comparisons match. See B1 |
| Same Vitest invocation with `/tmp/032w2-probes/additional.config.mjs` | Exit 0. Each gap fails exactly its listed assertion categories. Corrupt and too-new main stores match in text/JSON, exit 1. Rust preserves seeded database bytes beside open writers. At heartbeat age 10,000 ms with interval 5,000 ms and recorded file hashes, text is identical and has no stale notice |
| `python3` subprocess locale matrix, starting each Node with `LC_ALL`, `LC_MESSAGES`, `LANG` removed before applying the case | Both Nodes: unset, `C`, `C.UTF-8`, `POSIX`, `en_US.UTF-8` resolve to `en-US`; `pl_PL.UTF-8` to `pl-PL`; unsupported `zz_ZZ.UTF-8` to `zz-ZZ` with root sorting. Empty `LC_ALL` or `LC_MESSAGES` resolves to `und` and overrides Polish `LANG` |
| External snapshot: `SQUEAL_BIN=<candidate binary> timeout 600 pnpm exec vitest run test/contracts/cli/cli.parity.test.ts --maxWorkers=2 -t 'cli/code-json$'` | One-character expected-output mutation exits 1; restored test exits 0. Details below |
| External snapshot: `nice -n 10 ~/.cargo/bin/cargo test --locked -j 2 -p squeal-code --test collation orders_the_corpus_as_node_in_the_default_locale -- --nocapture`; corresponding `-p squeal-policy each_key_that_keeps_its_rule_applies -- --nocapture` | Each one-character mutation exits 101; each restored check exits 0. Details below |
| `nice -n 10 ~/.cargo/bin/cargo tree --locked -e features -i sha2`; same for `fancy-regex` | `sha2`'s only direct user is `squeal-keys`; no hash default features. Regex retains `perf`, `std`, `unicode`, without `variable-lookbehinds`. Before/after feature table is in `squeal-keys/NOTES.md` |
| `nice -n 10 ~/.cargo/bin/cargo run --locked -j 2 -p squeal-store --example live_read -- "$(realpath ..)"`; Node with `--import tsx` calling `worktreeIdFor` and `cloneIdOf` | Both give worktree `597f672aa10cc264`, clone `e2b91feeacf7cba7`. Rust reads the TypeScript daemon's worktree row and 87,749 code states. The example needs an absolute worktree argument; an initial relative `..` attempt returned no worktree |
| `python3` running `rust/target/debug/squeal` and `node plugins/claude-code/dist/cli/squeal.mjs`, with session variables removed and one pinned `SQUEAL_TEST_NOW_MS` | Live-worktree `code`, `code --json`, `code --changed`, `code --told`: both exit 0; byte-identical at 8,627, 23,943, 217 and 166 bytes respectively |
| `gh run list --branch cand/032w2 --limit 8 --json databaseId,headSha,name,status,conclusion`; `gh run view 48857882954 --json headSha,status,conclusion,jobs`; `gh run view 48857882954 --job 150240497133 --log-failed` | Exact candidate: Rust [48857882963](https://github.com/hearsay-tools/squeal/actions/runs/48857882963) passed on all three platforms; Rust parity [48857882988](https://github.com/hearsay-tools/squeal/actions/runs/48857882988) and Private material [48857882944](https://github.com/hearsay-tools/squeal/actions/runs/48857882944) passed. CI [48857882954](https://github.com/hearsay-tools/squeal/actions/runs/48857882954) completed **failure**; details below. No listed run remains pending |
| `squeal checks`; `squeal status --wait 60000 rust/crates/squeal-code/src/report.rs rust/crates/squeal-policy/src/policy.rs test/contracts/cli/cli.parity.test.ts` | Exit 3: Rust files have no test closure; the selected parity file is current with no known failures. Last clean-tree read at revision 10: worktree known failures 0; 111 of 2,820 files not current, seven stale and 104 unknown; remote dormant. Background results do not prove Rust parity with `SQUEAL_BIN` set; the explicit runs above do |
| `git diff --check`; `pnpm run check:private -- 21e36346d1c274ac5e224f1038a2b8d3e53d808b`; `git diff 21e36346d1..HEAD --name-only` | Exit 0; report additions pass, with the local private-denylist rule skipped because its environment value is empty. Only this review file differs from the candidate |

CI's only failed job is Node 22 shard 4/6: `test/e2e/run-triggers.test.ts:140`, Claude Code's first Stop expected `null` but received a policy block because `test/e2e/sums.test.ts` was still running after four seconds. The shard reports 3,317 passed, one failed, four skipped. Other active jobs passed. This failure is outside the changed mechanisms; its cause is **unverified**, not a second finding against this wave. It remains unresolved, and there is no passing full-suite CI result for this candidate. A local pass would not override it for release.

No paired boat.dev benchmark comparison was supplied for the new store readers. Performance comparison is **unverified**, not a finding or review gate. The live-store smoke is not a benchmark. No full-suite checkpoint was requested from Squeal.

### Mutation proofs

The external snapshot held the candidate and used the candidate's built binary. Only expectations were changed, one character each, then restored. The reviewed tree was never mutated.

| Check | Mutation | Actual failure, then restoration |
|---|---|---|
| CLI parity, `cli/code-json` | `runInProcess` output prefix `""` → `"x"` | Exit 1: byte 0, expected `"x{"`, got `"{"`, 684 vs 683 bytes. Restored: one passed, 39 skipped |
| Collator corpus | Second line of `collation-en-US.txt`: `<` → `=` | Exit 101: one of 1,199 pairs differs, `""` vs `" "`: expected Equal, got Less. Restored: one passed |
| Policy | Expected `(12.0, 2048.0)` → `(13.0, 2048.0)` | Exit 101: actual threshold 12, expected 13. Restored: one passed |

## Blockers

### B1 [proven]: an empty higher-priority locale variable changes path ordering

Locations: `rust/crates/squeal-code/src/collate.rs:39`, especially the filter at line 42; its test at line 68 asserts the wrong behavior. Spec 032 D10: "TypeScript sorts `code`'s lists with ICU `localeCompare`; Rust uses an ICU collator proven against it." Goal 4 requires byte-identical pathless `code` output.

Rust selects the first **non-empty** variable among `LC_ALL`, `LC_MESSAGES`, `LANG`. Node's ICU selects the first **present** one. An empty value selects the root locale (`und`); it does not fall through. This is reachable with ordinary shell exports, independent of store damage.

Minimal store: use `seed({})`, open its code store, and for each of `ss.ts` and `ś.ts` call `putFile` with `fn("f", 21, 1)` and store a failing complexity state at `changedAt: 2`, threshold 20. Close both stores. Remove session variables, pin `SQUEAL_TEST_NOW_MS` to `NOW`, unset `LC_MESSAGES`, and run both CLIs with `LC_ALL=` and `LANG=pl_PL.UTF-8`. The stores can be created entirely through the production writers used by `test/status/slow-tier-seed.ts` and `test/code/delivery/helpers.ts`.

Both CLIs exit 0. Text lists these functions in this order:

| TypeScript, Node 22.19 and 26.13 | Rust |
|---|---|
| `ś.ts:1`, then `ss.ts:1` | `ss.ts:1`, then `ś.ts:1` |

`code --json` reverses the same two function objects. The mismatch also occurs with `LC_ALL` unset, `LC_MESSAGES=` and Polish `LANG`. With the overriding variables genuinely absent, Polish `LANG` works correctly on both sides. Unset, C, POSIX, en-US and unsupported-locale fallback passed the independent matrix.

**One-worker fix:** distinguish absent from present-empty locale variables, preserve Node's override precedence, and replace the incorrect empty-variable expectation. Add text and JSON regression cases for both empty override variables and a non-empty control. Start the TypeScript oracle in a subprocess with that environment: passing `io.env` to the existing in-process oracle cannot change its initialized ICU default locale. Retain the two existing collation corpora. The collator data itself is not implicated.

## Notes

### N1 [proven, should-fix]: parity workflow separation is sound, but its trigger closure is incomplete

Locations: `.github/workflows/rust-parity.yml:9` and `:17`. Moving parity into its own workflow is a sound deviation from D2/D7: a TypeScript-only change now triggers parity while Cargo's three-platform job remains scoped to Rust and contracts. The exact candidate's new job passed. Record the accepted deviation in D2/D7/D12 and `status.md`.

The path lists still omit inputs the job executes or imports: `package.json` (also Rust's build-time version), `pnpm-lock.yaml`, `pnpm-workspace.yaml`, `vitest.config.ts`, `test/helpers/squeal-bin.ts`, `test/kit/verdicts.ts`, and `test/store/helpers.ts` through the status fixtures. A change to the gap judge, binary launcher, fixture helpers, dependencies or test configuration can therefore skip parity. No actual stdout regression caused by such a change is shown here, so this is nonblocking.

Widen both trigger lists to include these inputs; `test/**` plus the root dependency/config files is easier to maintain than a partial fixture closure. Keep `src/**` and `rust/**`. The workflow's separate location does not require restoring parity to `rust.yml`.

### N2 [proven, nit]: integration documentation still names the previous workflow

Locations: `rust/crates/squeal-code/NOTES.md:3` and its final section; spec D2/D7/D12 and row 032-07's board wording. They still describe a parity job in `rust.yml` or a missing `src/**` trigger after the coordinator moved the job. The board rows remain `running` in the candidate. Bring the coordinator-owned status and workflow references up to date when folding this review. No documentation was repaired by the reviewer.

## What fits

- **Report and text:** the additional fixture has 168 complexity functions across 14 mixed-case/non-ASCII paths, tied transition revisions, 15 CRAP values including decimal rounding boundaries, seven file sizes around KiB rounding boundaries, repeated occurrences and tied decision counts. Coverage on/off, invalid and missing config, empty code stores, multi-consumer `--changed`/`--told` and the live-store smoke agree outside B1. Existing cases also cover singular/plural and parse-error details.
- **Policy seam:** `ConfigFile` distinguishes missing, unreadable, invalid JSON, non-object and object inputs; `Policy::of` applies each valid key independently. The four keys' defaults and wrong-type rules match TypeScript. Problems are not printed by `code`. Row 032-11 can extend these types in place.
- **Read-only seam:** CLI main access goes through `squeal_store::read`; nested code access uses `read_with`, zero retries and a one-second busy timeout matching TypeScript's code opener. Main access retains its bounded retry. Every joined `CodeReads` query uses the supplied `Snapshot::connection()`. No second connection, migration, write, process spawn or socket was found. Existing active-WAL tests still pass. The previously accepted empty-sidecar behavior is unchanged.
- **Gaps:** `cli/status-json` fails exit code and stdout, names D10/032-08/Wave 2b; `cli/code-code-store-older` fails exit code and stdout, names D8/cutover/Wave 12; `cli/code-dead-daemon-hashes` fails only stdout, names D10/Wave 3. Each remains necessary; none unexpectedly passes. The older code store is observed by Rust before TypeScript migrates it.
- **Refused forms:** paths, `--base` and help are absent from D7 cases. All refuse with exit 2 and empty stdout; path/base stderr says "not in this build", help uses the generic unsupported-build message. Broader daemon/e2e/integration launchers can reach unsupported commands through `SQUEAL_BIN`, as D6 anticipates for later waves. They are not a claim that Slice 1a supports those suites. This is acceptable under D10's explicit scope.
- **Row 032-10:** layout calls the existing pure key functions; id vectors, rows and the live TypeScript-daemon ids agree. `sha2` has one direct owner. Trimmed hash features supplied unused boxed/OID metadata; regex patterns use fixed-width lookbehind. Parser changes are documentation only and accurately state the 1,000-level limit and byte offsets. No frozen contract changed.
- **Dependencies:** `icu_collator` 2.4.1 uses compiled CLDR data; `icu_locale_core` resolves to 2.4.0. Both libraries have `build = false`. The collator, normalizer and locale-fallback data crates' build scripts only inspect `ICU4X_DATA_DIR` and emit Cargo configuration directives; no network fetch. `squeal-code`'s direct `rusqlite` uses the same 0.44.0 version and bundled feature as `squeal-store`, for joins on the snapshot connection. Justifications are next to the dependencies.
- **Size:** the worker recorded an unchanged-profile release binary growing from 451,744 to 4,642,240 bytes, stripped 341,584 to 4,188,080. Its isolated probe attributes about 1.35 MB to root ICU data and 35 KB more to locale tailoring; the rest is chiefly newly linked bundled SQLite and this row's code. These are the worker's measurements in `squeal-code/NOTES.md`, not a repeated size experiment by this reviewer.

## Inputs for Wave 2b

| Row | Required seam, order and proof |
|---|---|
| 032-11, full policy | Extend `squeal-policy` in place behind `read_policy`. Preserve independent per-key fallback and `ConfigFile` states. Add the full defaults, `configProblems`, `ignoredConfig` and settlement rules through the planned TypeScript-generated contract. Internal Rust JSON parser errors are not already TypeScript problem text: prove invalid-JSON diagnostics and character positions rather than displaying `NotJson` verbatim |
| 032-12, presence | Reuse layout, `repos::worktree`, liveness and shell/session readers. Preserve the inclusive heartbeat boundary, then add HEAD/refs, daemon-lock marks and the separate lock database's `BEGIN EXCLUSIVE`/`ROLLBACK`, process start identity and `kill(pid, 0)`. Keep those probes outside store writes. Prove alive, late, starting, replaced/dead process and removed-worktree views |
| 032-13, status sections | Add section readers on the passed snapshot, retaining a short main read transaction and the bounded busy retry. Reuse joined code reads on that connection and the current code/meta decoding. Open code/lint read-only through the shared opener; old stores become unavailable rather than migrated. Generate per-section JSON contracts, including absent lazy tables and coverage/pending/unknown provenance |
| 032-08, assembly | Assemble only after 032-11 to 032-13 settle their interfaces. Match unavailable shapes, property order, exit codes and pathless `status --json`. Remove `cli/status-json` only in the same commit that makes it pass; add narrowly scoped old-store and pinned-Node-probe gaps with their closing waves. Use the parity workflow, fixture clocks and clean session environments; include live-store evidence. Do not copy B1's locale selection into new sorting paths |

Carry forward Wave 1's explicit VT-pattern choice and UTF-16 runner-error boundary to the wire/daemon waves; this wave does not resolve them. Fix B1 and run its narrow re-review before accepting Wave 2. Resolve the known CI failure separately before relying on full-suite evidence for a release.
