# Review: Spec 032 Wave 8a (`cand/032w8a`)

- **Candidate:** `2a858cf140d926433f12c58fe9791493fc896bb3` (base `626eebd26455d9aca01a5ebe653577daa0e46361`)
- **Rows:** `032-275`, `032-276` (`032-28`), `032-277`
- **Reviewer:** Codex `gpt-6.3-astra` high (`80ecb8e0`; completed all standalone rlib probes and sent exact findings via coordinator progress messages before hitting a provider filter on final write; recorded verbatim by coordinator `d21c1c3e`)
- **Verdict:** **FAIL**

## CI Status on `2a858cf140`

- `Private material` (`49319817812`): **PASS**
- `Rust` (`49319817889`): **FAIL** on `Cargo (macos-26)` (job `151759639043`: transient `ps` timeout in unchanged `squeal-cli/tests/ps/mod.rs:265` `ps::a_docker_child_holding_stdout_does_not_hold_the_command` exit `Some(3)` before Cargo reached `squeal-hosts`). Ubuntu x64 and ARM passed.
- `Rust parity` (`49319817790`): running at review time.
- Local: `53/53` tests in consolidated `squeal-hosts/tests/hosts.rs`, `fmt`, `clippy -D warnings`, `check:board`, `check:private` passed.

## Blockers (proven by standalone rlib probes against `2a858cf140`)

### Pytest (`032-276`)

1. **B1 (`src/pytest/environment/discover.rs:55-103`):** Always suggests `pdm install` for missing venv + `pdm.lock` even when `pdm.toml` sets `python.use_venv = false`. TS `src/runners/pytest/environment/states.ts:49-54` and `states.test.ts:97` explicitly prohibit suggesting an install command for PEP 582 (`command: null` and the PEP 582 note).
2. **B2 (`src/pytest/run/mod.rs`):** Computes slot from `batch.index + 1` instead of real worker-pool slot permits (`crate::process::pool`): two sequential batches at concurrency 1 observe slots `1, 2` instead of `1, 1`, and concurrent runs reuse slot `1` (spec 027 D1).
3. **B3 (`src/pytest/run/`):** A pytest file retargeted after collection drops an actual failure and reports completed empty; rotating only the events file before the pool returns also erases the failure. Failed outcomes must never be dropped or turned into empty passes when scratch/events files are rotated or retargeted.
4. **B4 (`src/pytest/environment/{config.rs,toml.rs}`, `src/pytest/run/command.rs`):**
   - Project `PYTEST_ADDOPTS=--lf` combined with an empty child override starts a batch instead of refusing.
   - Inline `pytest.toml` `[pytest]` `ini_options = { addopts = "--lf" }` is ignored instead of parsed and checked for refused options.
5. **B5 (`src/pytest/environment/{site.rs,hash.rs}`):** TS accepts code-free `/pkgs` with `RECORD` entries (valid distribution layout), whereas Rust refuses it.

### Container (`032-277`)

6. **B6 (`src/container/{docker.rs,manager.rs,preflight.rs}`):** On a fresh runner with no owned live launch, if fake `ps` lists a stopped stale container and consent is revoked before returning, Rust proceeds to invoke `ps(id)`, `rm` on the stale container, and `ps(name)` despite having no live grant and no owned container. Note the TS distinction (`src/core/runner-host/container/runner.ts`): tearing down a container that this runner itself started/owned when consent is later revoked is intentional, whereas issuing Docker `ps`/`rm` against unowned stale containers after consent revocation violates spec 027 D4.
7. **B7 (`src/container/{batch.rs,runner.rs}`):** When `docker exec` fails at the Docker transport/daemon layer (e.g. `Error response from daemon: container is not running`, exit 1) with no proof the payload ran, Rust attributes it as a payload `Fail(ProcessError)` instead of a container/transport refusal or error.

### CI Gate

8. **B8 (CI):** `Rust` workflow `Cargo (macos-26)` did not complete green on `2a858cf140` (stopped at `squeal-cli` timeout before reaching `squeal-hosts`); repaired candidate must pass all 3 runners (`ubuntu-latest`, `ubuntu-24.04-arm`, `macos-26`) on `Rust`, plus `Rust parity` and `Private material`.
