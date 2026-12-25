# Runner repairs, wave 1: pytest results that are thrown away (032-740), and those not taken over (032-736)

Coordinator `c15c0ec0` (@3118). The human approved both repairs on 2026-12-25 (`askSeq: 2111`). @6524 owns the beta line and joins the result.

## 740. A valid pytest run always leaves a result

Use /worker. Claude Opus, high. Shape: repair.

**Base:** `8d5025e1b82314979e3c40ae9695dde93d6f3e00` (`cez/60735288-line110`, what beta.110 is stamped from; @6524). It goes out alone, as the first beta after 110. This brief is not in that tree: read it with `git show origin/main:<path>`.

**The fault.** `assembly/host/graph.py` marks a test file incomplete for two reasons. `run.rs` 104 then refuses to save its result, and `run.rs` 209 reports it unknown. `graph.py` reads the files that a test can reach before it runs.

| Reason | What the user sees (beta.99 and beta.102) | Stable 0.1.812 |
| --- | --- | --- |
| "does not parse": a syntax error in a test file or a module it reaches | **No alert.** Status says 0 known failures and 1 stale file; `run --all` exits 3, "checkpoint ended abandoned" | FAIL in 2 s, and "recovered" after the repair |
| "dynamic import_module": a computed import in a test, a module or `conftest.py` | The tests pass and never have a result. One line in `conftest.py` stops its whole folder | Every file has a result; a note says "keyed by what their runs import" |

Evidence: [pytest-jest-causes.md](../research/pytest-jest-causes.md), probes `syn.mjs` and `dyn.mjs` beside it.

**Outcome:** both give the result that stable gives, and no pass is saved that an unknown import could make wrong.

**Red tests first**, in `rust/crates/squeal-engine/tests/assembly/proof/graph.rs`:

1. `k3_syntax_break_runs_and_recovers` expects the fault today: turn it round. A syntax error in a module gives an accepted failure of the file, and the repair a pass. The same for the test file itself, a helper two imports away, and `conftest.py`.
2. A project that already has a syntax error at the first start gets the failure from its first run.
3. A computed import in a test, a module, `conftest.py` and a plugin: the run's result is accepted and current, also after a restart. An edit to the module that only the computed import names runs the test again and it fails. `dynamic(...)` and `dynamic_import_only_marks_its_own_closure_incomplete` expect the opposite today.
4. **The run that must be refused:** the hidden module changes while the first run is under way, so no key named it yet. Its result is not saved, and the next run has the right one. Hold the test open with a file, not with a sleep. Also with two worktrees or two runs at once, if they can share the observation.
5. Imports whose name comes from outside the source: a folder listing (`for f in os.listdir("plugins"): import_module(...)`, then a new file in that folder), a data file, an environment variable. Run each on stable first. Where stable runs the test again, Rust must too. Where stable does not, write it down as a shared limit.
6. A computed import that the first run does not reach (an `if`) and a later one does.

**Keep:**

- The reason for the guard (`285d8d1124`, 032-279): a key that misses an input must not certify a pass. `outcomes/mod.rs` already refuses an input that moved after the run began (032-671). Prove that it covers point 4; do not assume it.
- The other user of the same mark: `remote/dormant/mod.rs` 243 to 260 writes "unverified runtime inputs" into `scan.incomplete`. That one still bars a result.
- `peer_results` in `complete.rs` skips marked files. What a computed import loads can differ between two worktrees at one key, so a file with one is still not taken over from another worktree. Row 736 decides about that later.
- The text in status, as a note and not as a reason for no result.

**All readers of the mark**, to be decided one by one, with the answer in the notes: `run.rs` 104 and 209; `complete.rs` 53, 192, 348, 371; `owed.rs` 71 and 83; `writer.rs` 95; `status.rs` 324 and 337; `plan.rs`; `scan.rs`; `scan/cache.rs` 96; `scan/proof.rs` 57; `remote/discover.rs`; `remote/dormant/`. Line numbers are of `cez/60735288-runners-734` and may differ by a few.

**Owns:** `assembly/host/graph.{py,rs}`, the lines named above, `tests/assembly/proof/graph.rs`, and tests in `kit.rs`, `native.rs` or `python.rs` that expect the fault. **Leaves alone:** `squeal-hooks`, `squeal-store`, `squeal-scheduler`, `squeal-wire`, Cargo files, `complete.rs` 65 to 67 (row 736), `host/report.rs` (731). Pytest in a container and on another machine uses the same graph: say what changes there and test the container case.

**Overlap:** `cez/60735288-runners-734` (`bb0aefcee5`) keeps the import graph over runs, in `host/graph.rs`, `scan/cache.rs`, `scan/proof.rs` and `plan.rs`. Do not merge it. Read it and say in the final message whether the kept graph could keep a "does not parse" mark after the repair of the file, with the lines @6524 must watch when joining.

**Checks:** build and run on your own boat.dev sandbox, never here; delete it at the end. Red output of each new test on the base, green on your head. `cargo test -p squeal-engine --test assembly` with the names of `proof`, `python`, `kit` and `native`, on Node 22.19 and 26. Then `cargo fmt --check` and clippy. Then the real build: `syn.mjs` (`module`, `test`, `wrong`) and `dyn.mjs` (`test`, `module`, `conftest`, `plain`) against stable 0.1.812. After restoring a broken copy, `cargo clean -p squeal-engine`.

**Done when:** all of the above hold; a few commits, tests with their change; the final message lists each case in which a saved pass could now be wrong because an import is unknown, how stable handles it, and the test that covers it.

**Review:** Codex `gpt-6.1-sol`, high. Three required runs: point 4 against a copy without the refusal; the syntax cases on the real build; the folder listing of point 5 against stable.

## 736. A second worktree takes over pytest results

Use /worker. Claude Opus, high. **Blocked** until @6524 names the joint head of the take-over chain (649, 655, 663, 657, 651), after 734.

- **Outcome:** a second worktree with an equal environment takes over the results of pytest, and of every runner in a container, without a run.
- **Place:** the condition at `complete.rs` 65 to 67.
- **Still refused:** another package in the environment; a changed source file; whatever `index.is_current` and `squeal-daemon/src/results/dormant.rs` refuse; node:test in a container with an import it cannot name, as local node:test is today; a pytest file with a computed import, unless the worker proves that the key names what the run loaded.
- **Red test:** two worktrees at one commit, the first has run all; the second inherits every file and records no run. For pytest here, pytest in a container and node:test in a container.
