# Wave 10a: the kit and the binary gate

**inferred:** Drive one Rust journal harness in `store_and_engine` from the existing kit's fixtures and verdicts. Gate the public CLI separately. Passing today's CLI contracts does not satisfy D12 Wave 10.

All evidence tags below apply to [Squeal 0.1.812 at 24b29b038d](https://github.com/hearsay-tools/squeal/tree/24b29b038d4f94a6320528bb49de39d11d777c48). Crate paths start at `rust/crates/`. Experiments used disposable roots, not user stores. No full suite, benchmark or full Rust kit run.

## 1. What must play?

**read in source code** (`test/kit/scenarios/{index,types,k*}.ts`, `driver.ts`, `steps.ts`, `worktrees.ts`): every open, including restart, must list all test files. Each run requests all of them. P/F mean pass/fail for the named check, not process exit. Every edit below must reach its reader.

| Case | Fixture, edit and assertions (read in source code) |
| --- | --- |
| K1 | `direct` imports `leaf`; 1, 2, 1 gives P, F, P. |
| K2 | `chain` imports `mid` re-exporting `leaf`; 1 to 2 gives P, F. |
| K3 | Break then repair `leaf` syntax; `loads` gives P, file-error, P. |
| K4 | `loads` lacks `hidden` before running. Compute its import at runtime; P, edit 1 to 2, F. |
| K5 | Same for `hooked`, but startup computes the import and shares its value. |
| K6 | `uses` imports installed `dep`; replace version 1 with 2 including companion files; P, F. |
| K7 | K1, asserting unchanged byte size and restoring mtime with `utimes` on both edits. |
| K8 | Remove stale `holds.started`. First check `cut` passes, second writes marker and blocks. Abort the live run at marker (60 s bound, run timeout 120 s). Assert actual cut and incomplete file (`unknown`), not absent check, file-error or partial pass. Replace file, then P. |
| K9 | `needs` imports absent `later`; file-error, create file, P. |
| K10 | In a, `loads` lacks `hidden`, `spawns` lacks child import `dep`; both P. Open b over same store, never run it. Assert holds for both, then edit each to 2; `dep` must reach `spawns` **directly**. Return to a, close and reopen, repeat holds and edits before running; both F. Clear last report at every switch/restart. |

**read in source code** (`steps.ts`): `lacks` excludes raw closure, keyed closure and all environment files including core additions. `holds` requires raw or keyed closure. In-tree edits send add/change invalidation then ask affected; absolute edits only recheck. Reach accepts direct/transitive affected, raw/keyed path, installed package lookup from importer ancestors, last run observation, recreation with changed environment, or project environment membership. Direct requires affected.direct or a stored direct mark. A final failing check alone proves none of these.

**verified by experiment:** enumerating `forms(SCENARIOS, pack)` gave 12 + 13 + 2 x 11 + 2 x 11 = **69** plays per Node. **read in source code** (`test/kit/{*.test.ts,packs/*.ts,verdicts.ts}`, `test/helpers/{jest,pytest}-env.ts`): each starts with all ten; these are all variants and gaps.

| Pack | Setup and additional forms (read in source code) |
| --- | --- |
| Vitest (12) | TS, link only `vitest`, observe on, K5 `setupFiles`, child `.mjs`. K8 stop plus step-down and `it.fails` step-down with throwing aborted `afterEach`. Only gaps: 011 C12, Vite's own computed import. K4 and K5 `step 2 edit`; K10 `step 4 holds`, `step 6 edit`, `step 10 holds`, `step 12 edit`. Never the child. |
| node-test (13) | ESM `.mjs`, K5 `--import`; add CJS `.cjs` via `--require` and `NODE_OPTIONS='"--require" ./src/setup.cjs'`. K10 fast plus `slow: true`. No gaps. |
| Jest 29 and 30 (11 each) | CJS, link `installJest` copy, K5 `setupFiles` plus `setupFilesAfterEnv`. JS K6 edits `node_modules/dep/index.js`; Jest also writes package version in `package.json`. No gaps. |
| pytest 3.10 and 3.13 (11 each) | `syncFixture(test/keys/validity/python)` external venv, unset `PYTHONDONTWRITEBYTECODE`, `test_<check>`. K5 `-p kit.setup` plus `conftest.py`. K6 edit absolute site-packages `dep/__init__.py`, replace old dist-info `METADATA`. No gaps. |

**read in source code:** default cut is stop. `verdictOf` accepts KNOWN only for a nonempty failure set matching solely listed substrings. Errors and extra failures fail; a clean listed case is UNEXPECTED PASS and fails. **inferred:** require 66 PASS and 3 KNOWN per Node until a documented gap is closed and unlisted, not 69 skips or loose outcome checks.

## 2. Which core, and what is missing?

**read in source code:** replacing `pack.open` still exercises TypeScript `OpenWorktree`, `WorktreeKeys`, SQLite and `observedGrowth`. `squeal-daemon/src/service/{mod.rs,NOTES.md}` offers control/status, not a kit `Stage` with raw reports, closures and marks. `squeal-engine/src/assembly/{config.rs,host/}` already supports Vitest discovery, configured `nodeTest` and `jest` via the committed protocol-1 Node host, and native `pytest` via `host/python.rs` and `squeal-hosts/src/pytest/run/` (observations and bytecode). `squeal-policy/src/facts.rs:113` excludes Jest from listing metadata, not the configured host loop. D14 uses exact `HostStarted.host` for JS and non-Node pytest identity.

**inferred:** a TS-driven bridge reuses the step loop but must replace both `OpenWorktree` and `Stage`, manage stateful IPC and cancel during an outstanding run. A Rust-only port duplicates fixtures and gap policy. Instead split setup from adapter construction under `test/kit/` only. Export temporary per-form project files, links, policy, environment, ordered operations, edit bytes and companion removals from the same renderers. Keep runner names out of the driver (`driver.test.ts`); set `observe.runtimeInputs`, disable unrelated lint/coverage and pass the project argv/env including slow variants. Return ordered Rust facts to shared TS assertion functions and `verdictOf`/`accepted`. Check form IDs, step and assertion counts, including errors and cleanup. No TS `src/` change, new public command or daemon dependency in `squeal-cli`.

| Seam | Evidence and consequence |
| --- | --- |
| Scratch lifecycle | **read in source code:** `squeal-daemon/tests/common/engine/journal.rs` has `Repo::init`, `linked`, `registration`, `read`; `src/journal/mod.rs` seeds ledger, shared inventory and results, owns acknowledgements and fences retirement. **inferred:** generalize private init for real projects. Use one fresh git repo, `Scratch::initialize`, `Writers` and main `store.sqlite` per play. Restore ignored links per linked root. Start a fresh `Journal` per root/incarnation with explicit runtime, cwd, HOME, environment and temp. Hold dispatch through discovery and edits (`hold_until` or deny grant in `step_with`), especially b. Drive bounded steps with real clocks, `sync_shared` only without pending writes, `Journal::poll` to commit, `refresh_shared` and reconcile before assertions. Retire a and reload from disk, never clone its index. |
| Observation and force | **read in source code:** engine `assembly/{scan,complete,writer,run,plan,groups}.rs` relists but drops invalidate replies, does not ask affected in scan and releases discovery data. Requests promote misses, not fresh settled runs. **inferred:** expose a bounded test observer before release/ack. Capture `Write::Inventory` files, index closure paths, project files, raw closure/package/environment/recreation and impact evidence, raw terminal report, learned data, decisions and committed states separately. Add explicit fresh dispatch via `squeal-scheduler/src/queue.rs` (`Work.forced`) for kit runs, including unchanged keys after Vitest K4/K5 misses. Score reach first. Never synthesize edits, results or inputs. Check lockless JS K6 package lookup separately from key change (`squeal-keys/src/packages/mod.rs`: no lock gives `none`). |
| K10 | **read in source code:** `inventory::load` retains `observedDirect.`; engine `keying/{observed,index}.rs` folds direct paths into modules and returns flat impact. **inferred:** use `Repo::read` to assert the exact stored file/path mark plus real keyed effect in b and restarted a. Do not equate any reverse hit with direct. Preserve the distinction in planning if direct priority is required. |
| K8 | **verified by experiment:** Node 26.13.0, actual Vitest held fixture, committed `squeal.mjs runner-host <root> --runner vitest`, protocol 1. After marker, cancel `[id,"stop",null]` answered true but run was still live after 2150 ms. `[id,"signal","stop"]` answered true and yielded cancellation with no completed files. **read in source code:** `assembly/{run.rs,run/flight.rs,host/mod.rs,host/routed/local.rs}` sends JS stop only (default grace 2 s), native atomic cancellation. `src/core/runner-host/host.ts:350` separates controllers. `src/runners/vitest/{adapter.ts:716,run.ts:108}` uses signal and its reason; `jest/adapter.ts:325` and `node-test/adapter-project.ts:214` use stop. **inferred:** thread cause through flight and `squeal-wire/src/runner/run.rs` calls. Stop sends both as `steps.ts` does; step-down sends signal only with reason. Bound and verify delivery, drain terminal evidence before force, prove native cancellation too. Host loss is not a successful cut. |
| pytest | **verified by experiment:** rendered pack files, Python 3.12.3 `python3 -I -S .../assembly/host/graph.py graph.json` (root paths `["."]`, variants `[{}]`, plugin args only for plugin form). Broken K3 exited 1 `SyntaxError: '(' was never closed`. K4/K10 `tests/test_loads.py:5` and K5 `kit/setup.py:4` or `conftest.py:4` flagged `dynamic import_module`; K9 included missing `kit/later.py`. Graph probe only, not pytest runs. **read in source code:** `host/graph.rs` rejects nonzero discovery; `assembly/run.rs:236,283` and `status.rs:261` bar current results for incomplete graphs (`tests/assembly/proof/graph.rs`). **inferred:** contain syntax errors per file so K3 can run and recover. Test raw runner outcomes separately from conservative publication. Never drop incomplete guards to obtain P/F. |

## 3. What actually runs against the public binary?

**read in source code:** `test/helpers/squeal-bin.ts` replaces Node, its flags and script with one executable. `rg 'squealArgv|squealBin\(' test` gives two direct contract users and four launch sites below (excluding helper tests and unrelated evals). Counts are static file reachability, not failed test runs.

| Entry | Coverage and blocker (read in source code) |
| --- | --- |
| `test/contracts/cli/` | Runnable now. `cli.parity.test.ts` runs binary first then TS `main()` (subprocess for locale/ownProcess), pinned `SQUEAL_TEST_NOW_MS`, stdout bytes and exit only. `status-pin.test.ts` checks Rust WAL snapshots. Other files test the harness. |
| `test/daemon/helpers.ts:218` | `spawnCli`, `spawnDaemon`, suite daemon and step-down helpers. 52 daemon files: `rg -l -e 'daemonSuite\(' -e 'stepDownKit\(' -e 'spawnCli\(' -e 'spawnDaemon\(' test/daemon -g '*.test.ts'` minus `start-endpoint`, `start-register`, `suite-hooks`. Require daemon/start/stop, TS socket, process, lock or sentinel behavior. `died-startup` custom driver and versioned predecessors must not be blindly replaced; `escaped` mixes raw Node and routed stop. |
| Same helper, `test/cli/` | Six: `no-daemon-stale`, `remove`, `retry-no-result-daemon`, `run-all-verdict-daemon`, `run-group-daemon`, `warmup`. Missing launches or verbs. In-process `main`/`startCommand` and direct Node calls do not switch. |
| Same helper, `test/e2e/` | All 13 `spec-026-*` through `spec-030-*` depend on daemon setup, including remote fixtures. Pathless reads or pools dispatch alone cannot run these. Spec 030 exec itself uses Node. |
| `test/e2e/at-commit-kit.ts:132` | `at-commit-{proof,proof-own,status}` need top-level `proof`, `status --at`/`--run`, `stop --at`. `ci proof` is not that command. |
| `test/e2e/harness.ts:292` | Only sync `#runCli` for `node-test`, `slow-node-test`, `pytest` init/setup. Async `cli()`, status, hooks and cleanup still use Node/plugin. |
| `test/integration/wait-daemon.ts:76` | `setup-missing-import`, `status-wait-edit`, `status-wait-sync` switch only `daemon`, then await TS socket and use TS reads. |

**verified by experiment:** in an empty scratch git repo with isolated home/XDG, `--version` (0.1.812), help, `checks`, `pools list --json`, `remote list --json`, `pools prune --dry-run` exited 0. Pathless `status` and `code` text/JSON, `impact --json` and `reach --json` exited 1 (unavailable, not usage). Exit 2: `code x`, `code --base HEAD`, `status` with `x`, `--wait 1000`, `--check tests` or `--at HEAD`, `checks --json`, plain `ps`, `start`, `stop`, `daemon .`, `init`, `setup --yes`, `run --all --wait`, `hold -- true`, `exec -- true`, `why x`, `proof x --json`, `retry x`, `warmup`, `remove`, `hook`.

**read in source code** (`squeal-cli/src/main.rs`, command modules, `squeal-ps/src/command.rs`): dispatch also includes `-v`, `-h`/`--help`, pathless `code [--changed|--told] [--json]`, `status [--full] [--notes] [--json]`, `ps [--repo] --json [--full]` or `ps --locks [--repo] [--json]`, `impact`/`reach` paths, `--cut`, `--without-input`, `--group`, `--limit`, `--offset` and `--json`, `ci record/export/publish/proof/select`, `pools`/`remote` with `list [--json]`, `sleep [root]` or `prune [--dry-run]`, hidden `remote-tunnel`. The generic refusal text undercounts. Dispatch does not prove parity.

**read in source code** (`test/contracts/binary-gaps.ts`, `docs/board/active/032-rust-core.md`): only these differences are admitted:

- Wave 11: both binaries `cli/status-text-{codex-bundle,pi,opencode-session}` stdout (`COMMAND_PATH_GAPS`). Separately, `032-57` still needs public `start` over 12 handoff vectors (`test/contracts/start-handoff/cases.json`, `squeal-daemon/tests/live/NOTES.md`). Prove record/claim, timestamps, version, predecessor-only stop, serving successor, no duplicate waiter or residual claim, output and exit. TS replay is in-process.
- Wave 12 D8: Rust `cli/code-code-store-older` exit and/or stdout, `cli/status-{json,text,full,notes}-{code,lint}-store-older` stdout. TS migrates older stores, Rust does not. `SQUEAL_BIN_KIND=typescript` selects wrapper gaps; default Rust.

**inferred:** none of the 80 routed non-contract files is a complete Rust gate as-is. Other missing verbs are neither `032-57` nor KNOWN. Decide ownership and sequencing before claiming D12, not via a TS fallback, blanket gap or daemon timeout.

## 4. Local baseline and proposed rows

**verified by experiment** (Node 26.13.0, pnpm 12.15.0, Vitest 5.0.3; scratch HOME/TMPDIR for parity):

```text
(cd rust && ~/.cargo/bin/cargo build --locked -j 2 -p squeal-cli)
Finished `dev` profile [unoptimized + debuginfo] target(s) in 1m 08s
SQUEAL_BIN="$PWD/rust/target/debug/squeal" pnpm exec vitest run test/contracts/cli/
Test Files  5 passed (5)
     Tests  293 passed (293)
  Duration  65.02s
```

**verified by experiment:** `vitest list test/contracts/cli/ --staticParse=false --json` with the same binary: 277 parity cases (227 status, 45 code, 3 checks, 2 `ci export --parts --out`), 3 status-pin, 7 gaps, 3 clock, 3 collation. **inferred:** 265 exact comparisons + 12 KNOWN, not 293 byte matches. No general stderr or output-file comparison.

**read in source code:** `.github/workflows/rust-parity.yml` runs the CLI directory with Rust on Node 22.19.0, then ignored engine and daemon tests on both Node pairings. It does not install the Python matrix or run the kit against Rust.

**inferred** (proposed landable rows, not gap approvals):

1. `test/kit/`: export pack plans and shared assertions. Pin 69 IDs, variants, reasons, marker and verdict behavior against TS.
2. `squeal-engine/src/assembly/`, existing `tests/assembly`: observer, forced fresh dispatch, lockless K6 and same-stat K7 proofs. Keep raw versus committed facts separate.
3. `squeal-daemon/tests/store_and_engine.rs` + `tests/common/engine/`: one ignored serial kit module. Drive real journals, K1-K7/K9 and two-root K10 with no b run. Assert persisted direct marks and restart.
4. `assembly/run*`, `host/` and existing engine tests: bounded cause-aware cancellation, all K8 forms. No wire protocol change.
5. `assembly/host/graph*`, `tests/assembly/proof/`: pytest K3 syntax recovery and dynamic-import uncertainty, then verify both Python versions through the kit.
6. `test/contracts/cli/` and D6 callers: pin launch manifest and explicit predecessor roles. Add isolated parity cases for uncovered supported commands, including version in its own process. Test side effects on independent clones. Split missing public surfaces into owned rows; keep `032-57` and D8 deadlines.
7. `.github/workflows/rust-parity.yml`: add uv/Pythons as in `ci.yml`, require pinned Jest installs. Run all 69 on Node 22.19 and 26 with `SQUEAL_NODE` and matching PATH. Give the serial kit its own budget and exclude it from the existing broad ignored daemon invocation if run separately. Fail missing forms, unexpected passes and unlisted differences.

**Open (inferred):** decide which public commands must land before the sweep and whether K10 additionally requires direct scheduling priority. Full Rust pack behavior remains unmeasured until the observer and driver exist. D15 rules out hiding either uncertainty.
