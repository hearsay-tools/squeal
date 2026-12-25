# Runner contract, wave 2: the runner facts replace their branches

Slice S2 of [the design](../research/runner-contract.md), row 032-743. Written by `c15c0ec0` (@3118) on 2026-12-26. Row 725 has its [PASS](../reviews/runner-contract-725.md) (`5873533de8`). The rules for every row are those of [wave 1](runner-contract-1.md), except that this slice changes product lines.

**Outcome:** the lines below ask the fact tables, and nothing that a user can see changes: the same verdicts, the same runs in the same order, the same texts.

## 743. Runner facts replace branches

Use /worker. Claude Opus, high. Shape: slice.

- **Base:** the newest published beta that holds 725's commits. The coordinator fills in the SHA at the start, after agreeing with @6524 that no open row holds these files (613 and 621 do now).
- **Owns:** the lines below, `host/facts.rs`, `host/facts/`, and one line in `.github/workflows/rust-parity.yml`.
- **Leaves alone:** the six protected files, and `complete.rs:65-70`. That branch goes last and alone, once the take-over chain and row 736 are published, because both change its answer.

| Order | Lines (at 725's head) | Asks | Watch for |
| --- | --- | --- | --- |
| 1 | `config.rs:79`, `gap.rs:85`, `remote/discover.rs:379-380` | `native`, the runner's name | a command has no runner: its text stays `process`, and `accept` still refuses it and a container |
| 2 | `config.rs:196`, `gap.rs:303` | `At::own_node` | node:test in a container has its own Node; both lines change in one commit |
| 3 | `run/claims.rs:63-67` | `At::startup_reads` | the condition `!f.routed` stays beside it; a container always reports |
| 4 | `host/mod.rs:82-92` | `At::slot` | where `batchSize` is read stays there; a command has a slot of one |
| 5 | `run/launch.rs:86-89` and `:111` | `separate_pass` | `"beside:vitest"` at line 93 is a stored text and stays. No test of 725 reaches line 88: add one of today's answer first |
| 6 | `remote/wake.rs:27`, `remote/dormant/mod.rs:146-150` | `wake_globs`, `At::dormant_listing` | the order of the rules; one container or pytest project still stops the dormant listing for all |

- **One commit for each line of the table.** Each can be taken back alone.
- **The tests must not end up comparing the table with itself.** The tests of 725 compare each cell with the running branch. When the branch reads the table, that comparison always passes. So in the same commit, write the expected answer of each cell into its test, as the base gives it, and keep driving the product function. Show it as in 725: change each affected cell once, and a test fails.
- **One helper for host and project.** `Spec::at()` says "here" for a JavaScript project that a machine runs, so `spec.at().takes_stored_results()` compiles and is wrong (note 7 of the review). No line of this slice needs what runs now; the first line that does gets a helper that takes both the host and the project.
- **Conversion:** the runner comes from `facts::kind`, not from a string. `host/routed.rs:84-87` may change with order 1.
- **CI:** `rust-parity.yml` does not run the engine's ignored `--lib` tests, so 725's `what_a_js_walk_names` runs in no job. Add `cargo test --locked -p squeal-engine --lib facts:: -- --ignored` with `SQUEAL_NODE` to its engine step. The review proved the gap: three wrong cells stay green in CI today.
- **If a line needs a new fact or an exception, stop at that line** and report it. The table is then wrong, and the design decides.
- **Checks**, on your own boat.dev sandbox: the tests of 725 and the contract groups on Node 22.19 and 26; the existing tests of each file touched, by name; `cargo fmt --check`; clippy with `-D warnings` for all targets; `check.mjs`, whose count goes down by exactly the replaced lines; one `@quick` run with `--rust <base>` and one with `--rust <head>`, for correctness only.
- **Done when:** all of the above; the mark for unused code covers only what is still unused, and its comment says when it goes (it cannot go in this slice); the final message lists each replaced line with its test.

**Review:** one independent session (Codex `gpt-6.1-sol`, high). Three required runs: every affected cell changed once, each caught; `node:test` with its own Node, Jest and pytest with a `batchSize`, and a container, driven through the base and the head with equal runs and verdicts; `check.mjs` on both.

## Not in this slice

- **`takes_stored_results` of the runner decides nothing today**, and after row 736 every runner says yes. That row, or the first one after it, removes it.
- **Before S3, a decision:** a pytest project that should run on another machine, and whose listing fails there, is tried again on this machine (`gap.rs:207-213`). JavaScript projects wait for the machine. The table records both as `starts_with_machine`. First find out what the stable does and whether a user can notice it.
- **Recorded, no row:** the `include` of a Jest project does not wake a sleeping machine (`remote/wake.rs:27`). It matters only for test files with an unusual extension, because `.ts`, `.js` and the like always wake it.
