FAIL cf5caf6cde0fd360b98e6d857c6b818c602a4a14

One proven blocker, no other findings. Reviewed `b00d5caf39..cf5caf6cde`, candidate `cand/0.1.801-032w0`, against spec D1 to D7 and D11, ADR 0006 and rows 032-01 to 032-04. No product code changed during review.

## Verification

Checks below ran at the exact candidate on a clean tracked tree, before this review file was added. Node was `v26.13.0`; the floor check used `v22.19.0`. `SQUEAL` below means the absolute launcher supplied by this session's SQUEAL messages.

| Command | Actual result |
|---|---|
| `git rev-parse HEAD`; `git status --short` | `cf5caf6cde0fd360b98e6d857c6b818c602a4a14`; empty status |
| `pnpm install --frozen-lockfile` | Exit 0; lockfile up to date; 325 packages reused; pnpm 12.15.0 |
| `pnpm run lint` | Exit 0; 5,192 files checked; 3 warnings and 2 infos in unchanged files |
| `pnpm run typecheck` | Exit 0; `tsrs --fast --noEmit` |
| `pnpm exec vitest run test/contracts/keys/keys.test.ts test/contracts/store/store.test.ts test/contracts/cli/gaps.test.ts test/contracts/cli/test-clock.test.ts test/helpers/squeal-bin.test.ts --maxWorkers=2` | 5 files, 19 tests passed; 4.89 s |
| Same command prefixed with `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH` | 5 files, 19 tests passed; 5.95 s; SQLite experimental warnings |
| `SQUEAL_BIN="$PWD/test/contracts/cli/squeal-ts.sh" SQUEAL_BIN_KIND=typescript pnpm exec vitest run test/contracts/cli/cli.parity.test.ts --maxWorkers=2` | 1 file, 2 tests passed against the committed bundle; 5.78 s |
| Same parity command on the Node 22.19 PATH | 1 file, 2 tests passed; 5.57 s |
| In `rust/`: `~/.cargo/bin/cargo fmt --check` | Exit 0 |
| In `rust/`: `~/.cargo/bin/cargo clippy --locked --all-targets -j 2 -- -D warnings` | Exit 0; four crates checked |
| In `rust/`: `~/.cargo/bin/cargo test --locked -j 2` | Exit 0; four unit tests passed, zero doc tests |
| `git check-ignore rust/target/probe`; `git ls-files rust/target`; `git diff --check` | Target path ignored; no tracked target files; no whitespace errors |

The named Vitest runs are the task's requested targeted checks, not a local full suite. No `pnpm run build` was run, as the brief explicitly prohibits it. Bundle rebuild equality remains CI evidence, not a local claim. No benchmark was run: these rows add fixtures, exports and a CLI test clock, not a store, daemon, scheduler, hook or delivery algorithm change.

`$SQUEAL checks` reported the default test check, e2e excluded, and typecheck/build outside its coverage. The first status wait timed out while four named files were pending. The second command was:

```sh
$SQUEAL status --wait 60000 \
  test/contracts/keys/keys.test.ts test/contracts/store/store.test.ts \
  test/contracts/cli/gaps.test.ts test/contracts/cli/test-clock.test.ts \
  test/helpers/squeal-bin.test.ts test/keys/key-format.test.ts test/version-sensitive.test.ts
```

It exited 0: `Named test files at revision 0: no known failures; 7 test files, each with a current result, after 1.0 s.` The remaining worktree baseline was unknown, not passing.

The broader affected read, `$SQUEAL status --wait 60000 src/cli/main.ts test/daemon/helpers.ts test/integration/wait-daemon.ts test/e2e/harness.ts test/e2e/at-commit-kit.ts`, selected 508 files: 49 current passes and 459 unknown, exit 3. The baseline is lookup-only; those unknown files were not queued. E2e helpers have no verdict of their own. This is **unverified** broader regression coverage, not a finding. No full-suite checkpoint was requested.

### CI at the candidate

`gh run list --commit cf5caf6cde0fd360b98e6d857c6b818c602a4a14 --json databaseId,name,status,conclusion` and `gh run view <id> --json status,conclusion,jobs` were read. At 2026-12-11 17:56 Europe/Warsaw:

- [Rust, 48829556295](https://github.com/hearsay-tools/squeal/actions/runs/48829556295): success on `ubuntu-24.04`, `ubuntu-24.04-arm` and `macos-26`, including fmt, clippy and tests. Cold job durations were 28 s, 20 s and 46 s respectively. All three caches missed. The key is `${runner.os}-${runner.arch}-cargo-${hashFiles('rust/rust-toolchain.toml', 'rust/Cargo.lock')}`. A cached-job duration is **unverified**; this review did not dispatch another run for timing.
- [Private material, 48829556210](https://github.com/hearsay-tools/squeal/actions/runs/48829556210): success.
- [CI, 48829556050](https://github.com/hearsay-tools/squeal/actions/runs/48829556050): still in progress. Node 26 version-sensitive had passed; Node 24 and the six Node 22 shards were pending completion. Full-suite and build-drift success are **unverified**. This report does not authorize release without the required exact-commit CI result.

A subsequent read before committing this report showed CI completed with conclusion `cancelled`. Rust and Private material stayed green. Full-suite and build-drift evidence therefore remain **unverified**.

## Blocker

### B1, proven: the meta-family contract bypasses its production encoder

Location: `test/contracts/store/rows.ts:207` through line 210. Related drift assertion: `test/contracts/store/store.test.ts:106`.

D3 freezes stored encodings, including "the meta families that feed keys." Goal 2 requires that "A change on either side that breaks equality fails CI." D5 says TypeScript writes these rows "through the real repositories."

The fixture directly calls `store.meta.set(key, JSON.stringify(...))` for `observed.`, `observedDirect.`, `observedModules.` and `globListings.`. Their real writers use `SharedPaths.write()` and `formatEntries()` in `src/core/keys/shared-paths.ts`. Calling the raw meta repository preserves the fixture's hand-written representation even if that production representation changes. The key vectors never call the shared-path writer either.

A scratch esbuild probe bundled the two generators and the production encoder from this candidate. Its baseline reproduced all three committed files. For the mutation only, an `onLoad` transform replaced the map encoder's expression:

```ts
Object.fromEntries(Object.entries(entries).sort(([a], [b]) => compare(a, b)))
```

with:

```ts
{ v: 2, entries: Object.fromEntries(Object.entries(entries).sort(([a], [b]) => compare(a, b))) }
```

It called `formatEntries({"test/a.test.ts": ["src/ledger.ts"]}, "map")`, regenerated schema/rows/vectors, and compared their full text with the committed files. Both executions exited 0:

```text
BASELINE {"productionMap":"{\"test/a.test.ts\":[\"src/ledger.ts\"]}","schemaMatches":true,"rowsMatch":true,"keysMatch":true}
MUTATED  {"productionMap":"{\"v\":2,\"entries\":{\"test/a.test.ts\":[\"src/ledger.ts\"]}}","schemaMatches":true,"rowsMatch":true,"keysMatch":true}
```

Thus a breaking change to these frozen stored bytes leaves every generated contract identical. A Rust implementation could remain green against stale bytes while TypeScript writes the new shape. This proves an anti-drift failure, not a claim that today's production encoder is broken. The transform was confined to throwaway bundles outside the repository, retained each module's original `import.meta.url`, and left source files untouched. Scratch files were deleted. No second mutation proof was run.

**One-worker fix:** own `test/contracts/store/rows.ts`, its contract files and focused tests. Seed these families through `ObservedSets`, `ModuleSets` and `GlobListings`, including their `write()` calls, instead of reimplementing serialization. Use nonempty direct evidence and multiple out-of-order entries/paths; the current empty direct entry would not exercise a real write. A glob recipe should produce listing paths through the production API. Regenerate deliberately, then show that an encoder-only change changes the generated row contract and fails its equality check. No product source change is needed. Retain the twice-generated determinism and load-back checks. Re-review this finding and the repair delta before Wave 1.

## Should-fix and nits

None beyond B1. Unknown CI/affected results above are evidence limits, not findings against the wave. Wave 0 rows remain running on the candidate before acceptance; that is consistent with the review still being open.

## What fits

- D1/D2/D11: the four crates are intentionally stubs with no runtime dependencies; workspace lint inheritance, exact toolchain, locked builds, platform matrix and target ignore work. Rust consumes the contracts in Wave 1, not in this scaffold.
- D2 path filters, checked by source and GitHub's ordered include/exclude semantics: `rust/**` alone selects Rust and excludes CI; `test/contracts/**` selects both; ordinary `docs/**` selects neither; `docs/**/probes/**` still selects CI. No isolated push was made to test trigger delivery, so that empirical trigger check remains **unverified**. Candidate Rust success verifies the actual workflow commands and platforms.
- D4: 118 vectors cover every function named by research section 3, the validity key corpus, null/listing hashes, SHA-256 blobs, empty environments, Unicode order/whitespace and the stat-time formula. Inputs carry pinned Node/platform values rather than the host's. The unchanged key-format and version-sensitive guards have current passing Squeal results.
- D5: 31 main-store tables, nine code-store tables and six lint-store tables, including `worktree_listing_views`, are forced into the schema. Typed storage classes, deflated values, trigger normalization and load-before-trigger ordering pass round trip. `VIEW_ENCODING` is `/7`. The exception is the meta encoder bypass in B1.
- Determinism: generators match on Node 26 and 22.19. A separate `node --import tsx --input-type=module` probe regenerated all three files after setting `TMPDIR` to a new directory containing spaces; output was `{"alternateTmpdir":true,"keysMatch":true,"schemaMatches":true,"rowsMatch":true}`. This checks an ordinary alternate root, not every possible nesting of temp paths.
- D6: all four changed spawn sites preserve the exact previous executable, Node flags, script and CLI argument order when `SQUEAL_BIN` is absent. The e2e warning flag and integration `VERSION_ARGS`/tsx prefix remain in place. The helper also treats an empty variable as unset.
- D7: with no environment pin and no explicit `io.now`, `withTestClock` returns the same IO object and the `code` wrapper passes empty options, preserving its `Date.now` default. The real CLI entry supplies no explicit clock. With a pin, the clock reaches status and code. Both parity cases pass against the actual rebuilt bundle on both Node versions.
- The gap list reuses `verdictOf`/`accepted`; tests prove KNOWN is limited to listed failures, runtime errors fail, and a listed passing case is rejected as UNEXPECTED PASS.

## Inputs for the next wave

Repair B1 first; keep the schemas and key format unchanged. Rust readers should consume the existing `schema.sql` section/row procedure: pragmas and tables, typed row inserts, replacement `sqlite_sequence` values, then indexes/triggers. Preserve raw-deflate decoding and typed INTEGER/REAL distinction.

Wave 1 must implement all vector kinds, UTF-16 ordering, JavaScript whitespace and f64 stat conversion. Build the binary's version from `package.json`; the scaffold's `0.0.0` package versions are not the product version. D8 still requires column names, missing-lazy-table tolerance, extra-column tolerance, unknown meta tolerance, refusal of non-1 user versions, one short read transaction and a 5 s busy budget. Rust must write nothing to the live stores.

Wave 2 adds parity execution to a Linux Rust CI leg with the built binary, and must close or explicitly list each gap. Wire framing contracts remain Wave 4 work. The passing full-suite CI result for the final repaired release commit remains the coordinator's release prerequisite.
