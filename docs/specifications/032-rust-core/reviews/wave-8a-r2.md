# Spec 032 Wave 8a R2: FAIL

**3 proven blockers** (R1 B3, B1/B4 together, B8), **1 should-fix**, **0 nits**.
Rows 032-275, 032-276 including 032-28, and 032-277. Bounded by [R1](wave-8a.md) and `git diff 2a858cf140..0446bc59a7`. Paths below are relative to `rust/crates/squeal-hosts/` unless otherwise stated.

## Verification

Clean `cand/032w8a-r2` content, 2026-12-14. No product edits. Commands and output excerpts:

```text
export GIT_NO_REPLACE_OBJECTS=1
git rev-parse HEAD
0446bc59a74770b42b3b12a1b9a606b746e71cf1
git merge-base HEAD 626eebd26455d9aca01a5ebe653577daa0e46361
626eebd26455d9aca01a5ebe653577daa0e46361
pnpm install --frozen-lockfile    Done in 202ms using pnpm v12.15.0
pnpm run lint                    Checked 5483 files in 2s. No fixes applied. 3 warnings, 2 infos.
pnpm run typecheck               tsrs --fast --noEmit (exit 0)
pnpm run build                   tsrs --fast -p tsconfig.build.json && pnpm run build:plugin (exit 0)
git status --porcelain           (empty)
git diff --check 626eebd264..HEAD (empty)
cd rust
~/.cargo/bin/cargo fmt --check   (exit 0)
~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-hosts --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 9.89s
~/.cargo/bin/cargo test --locked -j 2 -p squeal-hosts
Running tests/hosts.rs: 69 passed; 0 failed; 0 ignored (Linux). Unit and doc tests: 0 each.
~/.cargo/bin/cargo test --locked -j 2 -p squeal-hosts --test hosts pytest::real -- --nocapture
live pytest 9.2.0 on fixture copy; 1 passed; 0 failed; 68 filtered out
```

`squeal checks` lists no Cargo suite. From the repository root, `squeal status --wait 60000 $(git diff --name-only 626eebd264..HEAD -- rust)` timed out during discovery, then exited 3: `No verdict: no test file's closure holds` the Rust paths. Worktree: 0 known failures, 1 of 2,892 files unknown (`test/checkout/left-under.test.ts`, not selected). No local full suite. No live Docker claim: the tests use the executable stub. No step 6c subsystem changed. No benchmark claim.

`gh run list --commit 0446bc59a74770b42b3b12a1b9a606b746e71cf1` and `gh run view <id> --json headSha,status,conclusion,jobs,attempt`: all three matched that exact SHA. Attempt 1, 2026-12-14 16:48 Europe/Warsaw:

| Workflow | Run | Status / conclusion |
|---|---:|---|
| Rust | 49324555806 | completed / failure. Ubuntu 24.04 x64 and ARM passed. macOS 26 failed, job 151776742227. |
| Rust parity | 49324555870 | in_progress / no conclusion yet |
| Private material | 49324555801 | completed / success |

## Blockers

### B3, proven: failed events still become empty completions (032-276)

`src/pytest/batches.rs:14-18` pins the real path at split. `src/pytest/run/mod.rs:147-185` keeps the event file open and parses it before the caller's exit hook. The four `tests/pytest/provenance.rs` cases pass locally, including rotation, retargeting after collection and truncation with exit 1. But `run/report.rs:208-245` treats zero matching items as completion even with unmatched failed phases. `run/finish.rs:100-116` checks only exit 1 and accepts **any** reported failure as sufficient for the batch. This loses actual results (007 D3/D6, 032 D15).

I linked a temporary `rustc --edition 2024` driver against the clean Cargo test build's `squeal_hosts` rlib. I used `tests/pytest/{mod,real}.rs` setup, `read_environment`, default `run_pytest` and an `ended` callback reading the JSONL. Real pytest 9.2.0, two independent reproductions:

1. One file, two tests. The first uses the same in-place replacement as `provenance.rs:74`, then fails. The next raises `KeyboardInterrupt`.

   ```python
   import os, pathlib
   def test_a():
       pathlib.Path(os.environ['SQUEAL_PYTEST_EVENTS']).write_text('{"type":"collected","items":[]}\n')
       assert False, 'failed after truncate'
   def test_b():
       raise KeyboardInterrupt()
   ```

   The stream still has `test_a.py::test_a` call `failed`, session 2. Rust: `Completed failure=None, exit=Some(2) files=[("test_a.py", [], false)]` (last field: file error present).
2. One batch, two files. `test_a.py` runs `import os; os.unlink('test_a.py'); os.symlink('other.py','test_a.py')` at module import, before collection finishes, then defines a failing test. `other.py` contains `pass`. `test_b.py` defines another failing test. The plugin collected A at `other.py`, logged **both** failed calls and session 1. Rust: `Completed failure=None, exit=Some(1) files=[("test_a.py", [], false), ("test_b.py", [Fail], false)]`.

**Repair:** reconcile failed phases and collection errors with the actual reported files. If attribution is uncertain, withhold ambiguous completions and surface a runner failure. Do not infer identity from a later filesystem lookup or rely on exit 1 alone. Add both cases, retaining the completed-before-cancellation control.

### B1 and B4, proven: valid unrelated TOML restores both original failures (032-276)

`src/pytest/environment/toml.rs:214-249` ends a multiline string at the first triple quote. With a final content quote next to the delimiter, `fields` sees a stray suffix at lines 97-99 and discards the document. Lines 9 and 32 treat that as no PDM setting and no pytest arguments. This changes the recommended command and whether Python starts, not wording (032 D15, 007 D6).

Append these two lines to each original file, with **four** quotes after `hi`:

```toml
[other]
example = """say "hi""""
```

- `pdm.toml` starting with `python.use_venv = false`, empty `pdm.lock`, no venv: the Rust driver above called `discover` and got `Run pdm install`. `node --import tsx --input-type=module` calling `src/runners/pytest/environment/states.ts` `environmentState` returned `command: null` and the PEP 582 note.
- `pytest.toml` starting with `[pytest]` then `ini_options = { addopts = '--lf' }`: TypeScript `configArgs(readConfigValue(..., 'addopts', text))` returned `['--lf']`. Rust `args=[] batches=1 failure=None`. The real failing fixture ran. Without the suffix: `args=["--lf"] batches=0`, refusal `--lf (in addopts)`.

**Repair:** consume legal four- and five-quote endings in both multiline string forms while preserving the content quotes. Add the suffix to the discovery and refusal regressions and keep the malformed metadata control. One parser fix covers both findings.

### B8, proven: macOS fails inside the new host crate (032-275)

`gh run view 49324555806 --log-failed`: `test result: FAILED. 30 passed; 38 failed; 0 ignored` in the macOS host binary. Not R1's `ps` timeout. `tests/process/group.rs:46` got `Some("group 30359: Operation not permitted (os error 1)")` instead of `None` after the expected exit 7. `tests/pytest/editables.rs:31` got `code: Some(0)` **and** group EPERM on the interpreter query. `tests/container/lifecycle.rs:36` got `DockerUnreachable` instead of `ImageMissing` after the same error on `docker version`.

`src/process/group.rs:206-222,260-264` combines `waitid(EXITED | NOWAIT)` and post-exit group cleanup into one error. The log does not identify which call returned EPERM. **Repair:** distinguish these operations, test normal exits and surviving descendants on macOS, and fix group handling without masking real permission failures or giving up group reaping. Require fresh exact-SHA CI on all three platforms, parity and Private material.

## Should-fix (delta note, not another R1 blocker)

**S1, proven.** `src/container/docker.rs:126-147` unconditionally reports `CommandMissing` for matching 126/127. In the existing `tests/container/fixture.rs` fake Docker setup I set `payload.sh` to `echo 'ran payload' >&2; exit 126` and then 127. Both returned `Err(Refusal { state: CommandMissing, note: "container backend: docker exec: ran payload" })`. The payload ran. `src/process/command.rs:47-52` distinguishes a nonzero payload from failure to execute. The shell's numeric status alone does not prove which occurred. Distinguish launch failure from an actual payload exit, or qualify ambiguous evidence rather than asserting absence. Test both against the vanished-command control. No D15 exception assumed.

## What fits and inputs for the next wave

- **B1/B4 controls:** `environment/discover.rs:72-100` and `tests/pytest/discovery.rs:172` give `command: None` and the PEP 582 note for plain local false, including dotted, table and inline forms. A supported venv still wins. `run/command.rs:45-59` checks the keyed `PYTEST_ADDOPTS` before child overrides. `tests/pytest/options.rs:9,28` confirms zero batches for project `--lf` plus an empty override and for the simple inline config. Keep these alongside the suffix cases.
- **B2 resolved:** `src/pytest/run/slots.rs` shares lowest-free permits by real root and project. `tests/pytest/slots.rs` saw `1,1` sequentially, `1,2` concurrently and `7,8` with supplied `ProcessPoolSlots`, both returned. Pass one shared capped pool for a configured `slots.max`. All six `pytest-argv` vectors ran under `tests/pytest/path_bounds.rs` (032-28). Keep the 16 KiB UTF-8 plus separator bound.
- **B5 resolved:** `src/pytest/environment/stage.rs:7-104` requires readable `RECORD`, checks recorded `.pth` and finder evidence, excludes checkouts and bounds the scan at 10,000 entries. `environment/mod.rs:88-98,122` repeats admission. `tests/pytest/editables.rs` accepts the code-free stage, refuses missing evidence and detects later source, finder or checkout changes. Re-admit and re-key on drift.
- **B6 resolved:** `src/container/docker.rs:150-204` checks live consent at each unowned `ps` and `rm`, including name cleanup. `manager.rs:164-166,203-207` rechecks reuse and skips launch cleanup on refusal. Only the recorded live ID (`runner.rs:52,165`) retains teardown authority. `tests/container/consent.rs:104-174` stops at the revoking call, leaves unowned stale entries alone and removes the owned ID after revocation.
- **B7 exit 1 resolved:** `src/container/batch.rs:129-142` passes argv to the wrapper. `docker.rs:99-143` requires an exact separate exit record for success or failure. `tests/container/execution.rs:176-235` rejects missing or mismatched evidence including daemon exit 1 and preserves `Fail` for the same stderr and confirmed payload exit 1. Keep refusals distinct from test results. Preflight before selection, reselect on `Rekey`, call `close` to observe cleanup errors.
- `git diff 626eebd264..HEAD -- rust/Cargo.lock` adds only the local crate. No new third-party packages. `git ls-files 'rust/crates/squeal-hosts/*.rs' | xargs wc -l`: 57 files, maximum 284 (`src/container/consent.rs`). One integration binary, `tests/hosts.rs`. No `unsafe` in the crate. Write sites are runtime scratch, cache and supplied logs, not live TypeScript stores. No engine, shipping or frozen-surface edits.

No nits. Do not land this SHA. Re-review the repairs and their delta before integration.
