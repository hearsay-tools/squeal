# Runner contract, wave 2: the runner facts replace their branches

Slice S2 of [the design](../research/runner-contract.md), rows 032-743 and 032-744. Written by `c15c0ec0` (@3118) on 2026-12-26. Row 725 has its [PASS](../reviews/runner-contract-725.md) (`5873533de8`). The rules for every row are those of [wave 1](runner-contract-1.md), except that this slice changes product lines.

**Outcome:** the lines below ask the fact tables, and nothing that a user can see changes: the same verdicts, the same runs in the same order, the same texts.

## 743. Runner facts replace branches, the free files

Use /worker. Claude Opus, medium. Shape: slice. Started on 2026-12-26.

- **Base:** `4e8f6f3e69de109916eb24ef8c83b471d7b6fba2`, @6524's line for beta.120 (local branch `cez/60735288-line120`), which holds 725's three commits. The line can still move; the coordinator joins the result.
- **Owns:** the lines below, `host/facts.rs`, `host/facts/` with its tests, the comment and the mark at `mod facts` in `host/mod.rs`, the re-exports beside it, and one line in `.github/workflows/rust-parity.yml`.
- **Leaves alone:** every other line of `host/mod.rs`, the files of row 744, the six protected files and `complete.rs`. @6524 has open rows in them.

| Order | Lines (at the base) | Asks | Watch for |
| --- | --- | --- | --- |
| 1 | `config.rs`, `if kind == HostRunner::Pytest` after the container test; `gap.rs`, `Spec::runner` | `native`, the runner's name | a command has no runner: its text stays `process` |
| 2 | `config.rs`, `attempt`; `gap.rs`, `record_bad_nodes` | `At::own_node` | node:test in a container has its own Node; both lines change in one commit |
| 3 | `remote/wake.rs`, `for key in ["nodeTest", "pytest"]` | `wake_globs`, with the key from `Kind` | the same globs; the order of the rules changes no answer, so say why in the commit |
| 4 | `host/routed.rs`, the runner found by its text and `unwrap` | `facts::kind` | the same lane for each runner |

The rules, checks and review below hold for this row and for 744.

## 744. The same, in the files that others hold

Use /worker. Claude Opus, medium. It starts when the take-over chain, 736, 696, 710, 713, 714, 715, 716 and 718 have left these files (@6524 names the base). They are all in the beta line since 2026-12-26: base `f65be166db` (end of the line, has 741). Lines 1 and 2 of the table start now. Lines 3 to 6 wait for 784, 787 and 891, which change those files (@6524 says when); line 4's new test can be written before. The line numbers below are of `e9641c30ea`.

| Order | Lines (at `e9641c30ea`) | Asks | Watch for |
| --- | --- | --- | --- |
| 1 | `remote/discover.rs:388` and the arm above it | the runner's name | `accept` still refuses a command and a container |
| 2 | `run/claims.rs:64-66` | `At::startup_reads` | the condition `!f.routed` stays beside it; a container always reports |
| 3 | `host/mod.rs:80-91` | `At::slot` | where `batchSize` is read stays there; a command has a slot of one |
| 4 | `run/launch.rs:88` and `:111` | `separate_pass` | `"beside:vitest"` at line 93 is a stored text and stays. No test of 725 reaches the first one: add one of today's answer first |
| 5 | `remote/dormant/mod.rs:147` | `At::dormant_listing` | one container or pytest project still stops the dormant listing for all |
| 6 | `complete.rs:88-92` | `missing_imports_block_reuse` | last and alone; `stands_at` (741) stays as it is, see below |

- **Two things have the name `takes_stored_results`, and they answer differently.** The cell says no for JavaScript on a machine; `Host::takes_stored_results`, from row 663, says yes there once the lane has shown the install. Do not swap one for the other: it costs runs, and two tests of `remote::taken` fail. 744 adds one sentence about it at `Host::takes_stored_results`.
- **The runner's own field of that name decides nothing since 736**, because all four runners say yes. 744 removes it.

From the [review of 743](../reviews/runner-contract-743.md), for this row:

- `closure_names_imports` is asked by no line of any slice, so the comment in `host/facts.rs` that says when the marks go is not true for it. Correct the comment.
- `squeal-cli/src/status_wait/wake.rs` has its own list `["nodeTest", "pytest"]`, the same question as `wake_globs`. It is in another crate and in the inventory (set C); leave it.

## Rules for both

- **One commit for each line of the table.** Each can be taken back alone.
- **The tests must not end up comparing the table with itself.** The tests of 725 compare each cell with the running branch. When the branch reads the table, that comparison always passes. So in the same commit, write the expected answer of each cell into its test, as the base gives it, and keep driving the product function. Show it as in 725: change each affected cell once, and a test fails.
- **One helper for host and project.** `Spec::at()` says "here" for a JavaScript project that a machine runs, so `spec.at().takes_stored_results()` compiles and is wrong (note 7 of the review). No line of this slice needs what runs now; the first line that does gets a helper that takes both the host and the project.
- **Conversion:** the runner comes from `facts::kind`, not from a string (rule 2 of the design).
- **CI:** `rust-parity.yml` does not run the engine's ignored `--lib` tests, so 725's `what_a_js_walk_names` runs in no job. Add `cargo test --locked -p squeal-engine --lib facts:: -- --ignored` with `SQUEAL_NODE` to its engine step. The review proved the gap: three wrong cells stay green in CI today.
- **If a line needs a new fact or an exception, stop at that line** and report it. The table is then wrong, and the design decides.
- **Checks**, on your own boat.dev sandbox: the tests of 725 and the contract groups on Node 22.19 and 26; the existing tests of each file touched, by name; `cargo fmt --check`; clippy with `-D warnings` for all targets; `check.mjs`, whose count goes down by exactly the replaced lines; one `@quick` run with `--rust <base>` and one with `--rust <head>`, for correctness only.
- **Done when:** all of the above; the mark for unused code covers only what is still unused, and its comment says when it goes (it cannot go in S2); the final message lists each replaced line with its test.

**Review:** one independent session (Codex `gpt-6.1-sol`, high; Claude Opus, high, while Codex does not answer). Three required runs: every affected cell changed once, each caught; projects that meet each replaced line (for 743: node:test with its own Node, valid and not valid, pytest here and in a container, a sleeping machine woken by an `include`; for 744: Jest and pytest with a `batchSize`, a container, two Vitest sessions) driven through the base and the head with equal runs and verdicts; `check.mjs` on both.

## Not in this slice

- **Before S3, a decision:** a pytest project that should run on another machine, and whose listing fails there, is tried again on this machine (`gap.rs:207-213`). JavaScript projects wait for the machine. The table records both as `starts_with_machine`. First find out what the stable does and whether a user can notice it.
- **Recorded, no row:** the `include` of a Jest project does not wake a sleeping machine (`remote/wake.rs:27`). It matters only for test files with an unusual extension, because `.ts`, `.js` and the like always wake it.
