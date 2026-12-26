# 032-744 part one: PASS

2026-12-26. Base `f65be166db269353241630c597dabe9cc71f51a9`, head `3b5ae4f3842554034c4904b1b7275d794b308203`. Four commits. **No blockers, no changed behaviour or untested affected cell found.** This covers lines 1 and 2 of the task and the test for line 4, not the later replacements.

## Verification

Two isolated boat.dev sandboxes, one clean checkout per side. `GIT_NO_REPLACE_OBJECTS=1 git rev-parse HEAD` gave the SHAs above. `git status --short` printed nothing before the groups and after the runs. I kept deliberate changes in separate scratch clones. Rust 1.100.1, Linux x64. Commands below use `cargo test --locked -p squeal-engine` as `test-engine`.

| Command | Result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Both installed with pnpm 12.15.0. |
| Head: `pnpm run lint`, `pnpm run typecheck`, `pnpm run build` | Exit 0 each. Lint: 3 warnings, 2 infos. No build drift. |
| Head: `cargo fmt --check`, `cargo clippy --locked -p squeal-engine --all-targets -- -D warnings` | Exit 0 each. |
| `test-engine --lib facts::` | Base 26 passed, head 28 passed, 1 ignored each. The ignored test passed separately with Node 26. |
| Head: `test-engine --lib remote::discover::` | 1 passed. |
| Head: `test-engine --lib facts:: -- --include-ignored` and `test-engine --test assembly contract:: -- --include-ignored --test-threads=2` | With `SQUEAL_NODE` and PATH on 22.19.0 and 26.13.0: 29 and 39 passed on each. |
| `test-engine --test assembly -- --include-ignored --test-threads=2 beside_hung:: groups::batch::paired:: remote::routing::discovery::` | 17 passed on each Node on each side, including two concurrent Vitest sessions. |

`gh run list --commit <head> --json name,status,conclusion` returned `[]`. `squeal checks` listed no Rust suite. `squeal status --wait 60000` with the six changed paths twice returned 3: revision 0, remote dormant, selection unknown. No full suite or benchmark run in this review. The worker's `@quick` comparison for these inputs is not verified here.

## 1. Change one answer at a time

I ran `test-engine --lib -- <test filters>` for each change, restored the file, and checked for a named failed test, not just a nonzero exit. **36 of 36 red** after retrying a cold build that timed out. The first 28 were cells and mappings, the last eight were controls in the product. Paths are relative to `squeal-engine/src/assembly` except for the ids in `squeal-policy/src/runners.rs`.

| Change | Red | Test |
| --- | ---: | --- |
| Replace each `Kind::id` with `other`, then redirect each `facts::kind` to another runner | 8/8 | `conversion` and `a_lane_lists_for_its_own_runner` |
| Flip `routable` between `No` and a routable value in each place | 6/6 | `routable` for all six. `a_lane_lists_for_its_own_runner` also failed for JS here, pytest here, container and command. `Spec::at()` never returns a routed place. |
| Set each runner's `startup_reads` to `Never` or, for node:test, `Always` | 4/4 | `startup_reads` |
| Override each place with `Never`, or `Always` for a command | 6/6 | `startup_reads` |
| Invert each runner's `separate_pass` | 4/4 | `separate_pass` |
| Remove the guard in `remote/discover.rs` or compare with `vitest` only | 2/2 | `a_lane_lists_for_its_own_runner` |
| Drop `!f.routed` in `run/claims.rs` or invert the observation check | 2/2 | `startup_reads` |
| In `run/launch.rs` change the first Vitest match to Jest, allow routed pairs, or force just the old or just the new flight's `paired_batch` to false | 4/4 | `two_fast_runs_of_a_part` |

**The expected answers are independent.** I restored the base's production code in `remote/discover.rs` and `run/claims.rs` in a scratch copy of the head, keeping the test-only constructor. `test-engine --lib -- a_lane_lists_for_its_own_runner startup_reads two_fast_runs_of_a_part`: 3 passed. The listing test spells out all four names and expects a panic for a container or command. The reads test checks both the fact and the actual launch snapshot against a written match. The fast-pair test expects both flags only for local Vitest. It forces a second launch with a fresh scheduler; it does not rely on the scheduler allowing a second run for every runner.

The fast-pair test does **not** read `separate_pass`. Production still uses the original match at `run/launch.rs:88`. The slow-pass test catches the four cell changes today by comparing them with that independent branch at line 111. When line 4 moves, give the slow-pass test a literal expectation too.

## 2. Compare projects through the engine

I built the clean engine with `test-engine --test assembly --no-run`, then used `rustc --edition=2024 --test` on an external copy of the assembly harness linked to each build. My temporary `rv_` cases used the same scratch paths, `require_claims`, `pending_claim`, `send_prepared` and the normal writer acknowledgement. `check rv_ --nocapture --test-threads=2`: **12 passed per side** on Node 26.13.0, Python 3.13.14 and pytest 9.2.0.

| Place | Projects | Completed runs per side |
| --- | --- | ---: |
| Here | Vitest, node:test, Jest, pytest, shell command | 20 |
| Container | node:test, Jest, pytest | 12 |
| Routed | Vitest, node:test, Jest, pytest | 16 |

Each project had one file, with `observe.runtimeInputs` false and true, passing and failing each way. Jest and pytest used `batchSize: 3`. The Docker stand-in ran the payloads. The SSH peer in `remote/peer.cjs` supplied the remote inventory and results. I did not use a real Docker daemon or remote provider.

Each side produced 48 single-claim completed runs, all accepted, 24 passes and 24 failures. I also made each remote runner list as `process`. All four had zero claims and the same problem and listing error: `runner host: inconsistent routed inventory`. No command or container can reach that listing through `scan.rs:170-204`: it requires a routed host, and `remote/mod.rs:153-162` prepares those only for JS and eligible pytest. The internal panic wording changed, not a user-facing error.

`grep -oE '(RECORD |TRACE ).*' <log> | sort` grouped independent cases without reordering calls inside a trace. `diff -u` gave no output: 52 records and 20 remote traces matched. Records included claim count, sequence, end, failure, project, path, place, decision, key, checks, outcomes, locations, summaries, fingerprints and listing errors. Traces included starts, file lists, environment calls and runs. I did not compare timings, process ids, complete logs or CLI rendering.

## 3. Count the branches

`node <runner-branches>/check.mjs HEAD` using the probe and TSVs from `origin/main` (probe directory last changed at `2863f56077`). Both exited 1 against the old inventory. The same four unclassified lines and seven missing lines were already present on the base.

| Set | Base | Head |
| --- | ---: | ---: |
| A | 93 lines in 24 files | 88 in 23 |
| B | 15 in 8 | 15 in 8 |
| C | 255 in 83 | 255 in 83 |

Exactly five additional `GONE` entries, no new unclassified line: `remote/discover.rs` 379 and 380, `run/claims.rs` 64 to 66 in the inventory. No change to the launch count was due in this part.
