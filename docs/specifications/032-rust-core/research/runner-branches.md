# Inventory: where the engine asks what runner it has

For [runner-contract.md](runner-contract.md). Coordinator `1d14fa2f`, 2026-12-25. Read at `afa251cac3` (0.2.0-beta.100). Every line of the first tranche was `read in source code` with its surroundings.

## Method

`probes/runner-branches/check.mjs <commit>` runs two patterns over `rust/crates/squeal-engine/src/assembly/`, leaves out `host/` and comment lines, and compares the result with the classified lines in `branches.tsv`. It exits 1 and names every line that is new or gone.

- **Pattern A** gives the count the planning session reported: 95 lines in 24 files.
- **Pattern B** adds what A misses: 16 lines in 9 files, mostly `Host::Failed`.

Limits: a pattern finds text. It misses a branch on a local variable (`vitest_batch` in `drive.rs`) and a match inside `host/`, which is the seam itself.

## Result

| Class | A | B | All | In protected files |
| --- | --- | --- | --- | --- |
| Runner fact | 17 | 1 | 18 | 1 |
| Place fact | 33 | 3 | 36 | 6 |
| Operation | 39 | 1 | 40 | 4 |
| Exception | 6 | 11 | 17 | 6 |
| **Total** | 95 | 16 | 111 | 17 |

- **Half are facts** (54 of 111), and they ask 24 different questions. A table can answer them.
- **40 are operations**, 9 of them building a host, which has to name the type somewhere.
- **5 exceptions are real.** They stay, each with its reason:
  - `failed-slot`: a slot whose runner could not start. It is a state, not a runner.
  - `vitest-session-beside`: a second Vitest session that runs a long pass while the first one lists.
  - `node-test-prepare`: a node:test project with a `prepare` command cannot be listed while the remote sleeps.
  - `handshake-probe`: the remote check starts an empty node:test session in a private directory.
  - `process-without-admission`: the internal process runner has no install to admit.

## First tranche, line by line

Line numbers are those of `afa251cac3`.

| Runner fact | Lines | Where |
| --- | --- | --- |
| `config_key` | 3 | `config.rs` 70, 71, 72 |
| `separate_pass` | 3 | `drive.rs` 194; `run/launch.rs` 75, 98 |
| `runner_id` | 3 | `gap.rs` 85; `remote/discover.rs` 379, 380 |
| `startup_reads` | 3 | `run/claims.rs` 64, 65, 66 |
| `own_node` | 2 | `config.rs` 196; `gap.rs` 303 |
| `imports_can_be_missing` | 1 | `complete.rs` 69 |
| `native` | 1 | `config.rs` 79 |
| `dormant_listing` | 1 | `remote/dormant/mod.rs` 150 |
| `wake_globs` | 1 | `remote/wake.rs` 27 |

| Place fact | Lines | Where |
| --- | --- | --- |
| `evidence` | 6 | `learn.rs` 151; `run.rs` 50; `run/claims.rs` 68; `run/launch.rs` 24; `standing.rs` 26, 33 |
| `routable` | 5 | `remote/mod.rs` 84, 153, 154, 75, 78 |
| `loss_owner` | 4 | `gap.rs` 212, 226, 252; `run/poll.rs` 74 |
| `producer_proof` | 3 | `complete.rs` 311; `run/poll.rs` 159; `scan/proof.rs` 11 |
| `needs_node` | 3 | `config.rs` 103; `gap.rs` 278; `plan.rs` 50 |
| `partial_listing` | 3 | `scan.rs` 150, 151, 166 |
| `keeps_walks` | 3 | `scan/cache.rs` 41, 73, 74 |
| `exclusive` | 2 | `drive.rs` 215; `plan.rs` 169 |
| `tentative_keys` | 1 | `complete.rs` 65 |
| `records_empty_crash` | 1 | `complete.rs` 135 |
| `confirms_refresh` | 1 | `confirm.rs` 21 |
| `joins_discovery` | 1 | `confirm.rs` 43 |
| `compares_routed` | 1 | `confirm.rs` 56 |
| `first_look` | 1 | `first_look.rs` 62 |
| `host_logs` | 1 | `run/launch.rs` 137 |

| Operation | Lines | Where |
| --- | --- | --- |
| `build` | 9 | `config.rs` 67, 76, 80, 87, 92, 137, 149, 177; `remote/dormant/list.rs` 90 |
| `list` | 6 | `scan.rs` 161, 200, 203, 204, 205, 326 |
| `cancel` | 3 | `quiet.rs` 222; `run/flight.rs` 158, 202 |
| `ended` | 3 | `rest.rs` 35, 36, 38 |
| `instance` | 3 | `run/launch.rs` 101, 112, 243 |
| `stage` | 3 | `run/launch.rs` 127, 162, 177 |
| `affected` | 2 | `edit.rs` 33, 34 |
| `widths` | 2 | `plan.rs` 182, 183 |
| `settle` | 2 | `run.rs` 173; `run/poll.rs` 61 |
| `prove` | 2 | `run/poll.rs` 142, 148 |
| `attempt` | 1 | `config.rs` 195 |
| `place` | 1 | `remote/mod.rs` 296 |
| `retire` | 1 | `run/flight.rs` 230 |
| `options` | 1 | `run/launch.rs` 147 |
| `peer_install` | 1 | `remote/discover.rs` 228 |

| Exception | Lines | Where |
| --- | --- | --- |
| `failed-slot` | 11 | `confirm.rs` 19, 22; `drive.rs` 273; `gap.rs` 131, 236, 242, 321, 371; `rest.rs` 37; `scan.rs` 141; `status.rs` 253 |
| `vitest-session-beside` | 3 | `complete.rs` 211; `drive.rs` 223; `run/launch.rs` 102 |
| `node-test-prepare` | 1 | `remote/dormant/list.rs` 93 |
| `handshake-probe` | 1 | `remote/mod.rs` 107 |
| `process-without-admission` | 1 | `scan.rs` 224 |

## How fast it goes stale

The same check on two other trees, 2026-12-25:

- `origin/main` (`464d0b4d60`): 89 lines in 23 files. One line is new and nine are gone, because main is behind the beta line.
- Row 613's branch (`3a8344e008`): 94 lines in 25 files. It adds a new branch in a new file, `folders.rs:31`, and removes three.

So run it again on the freeze SHA, before S1.

## Second tranche: the other crates

302 lines in 94 files name a runner outside the engine's assembly. They are counted, **not classified** (row 032-724). The pattern also takes string literals, module paths and inline unit tests, so the number is an upper bound: 7 of them are only the module name `failed_runners`.

```sh
git grep -nE 'HostRunner::|RemoteRunner::|REMOTE_RUNNERS|\bKind::(Vitest|NodeTest|Pytest|Jest)|runners::|"(vitest|jest|node-test|pytest|nodeTest)"' afa251cac3 -- 'rust/crates/*/src/**/*.rs' 'rust/crates/*/src/*.rs' \
  | grep -v 'squeal-engine/src/assembly/' | grep -vE ':[0-9]+: *//' | grep -vE '/tests?(\.rs|/)'
```

| Crate | Lines | Crate | Lines |
| --- | --- | --- | --- |
| `squeal-cli` | 105 | `squeal-ci` | 50 |
| `squeal-policy` | 48 | `squeal-daemon` | 23 |
| `squeal-remote` | 17 | `squeal-engine` | 10 |
| `squeal-ps` | 8 | `squeal-wire` | 8 |
| `squeal-hooks` | 6 | `squeal-hosts` | 6 |
| `squeal-code` | 5 | `squeal-impact` | 5 |
| `squeal-states` | 4 | `squeal-sections` | 3 |
| `squeal-status` | 2 | `squeal-store` | 2 |

First leads, from the matching lines alone:

- **Names are written again** in `squeal-code/src/words.rs` 87 to 90, `squeal-cli/src/setup/block.rs` 136 to 138 and `squeal-wire/src/tags.rs` 54 to 57, beside the table in `squeal-policy/src/runners.rs`.
- **Lists without Jest** are in `squeal-policy/src/checks.rs` 14, `deferred.rs` 11, `facts.rs` 70 and `squeal-cli/src/status_wait/wake.rs` 156. Some are deliberate: `checks.rs` has a hint for Jest. Each needs its reason written down.
- **`squeal-hooks/src/before/command.rs`** recognises each runner's commands, which is `describe.ts` in TypeScript (016 D5). It is protected until the freeze.
