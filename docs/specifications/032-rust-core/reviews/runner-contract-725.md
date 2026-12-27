# Review of row 032-725, the fact tables (S1): PASS

Commit `5873533de8e7ace3ef4422480c5f0c6a311e71df`, base `a25bbd8c8f143b6b88b58a8f3c5304e5d3649e17` (beta.113). The reviewer wrote none of it. 2026-12-26.

**0 blockers, 2 should-fix, 6 notes.** No wrong cell was found. All 154 cells were read against the lines they will replace. The two should-fix findings concern what S2 and S3 can rely on, not what this commit does.

Line numbers are those of the commit. "Inventory" numbers are those of `research/runner-branches.md`, read at beta.100. Paths without a folder are under `rust/crates/squeal-engine/src/assembly/`.

## Checks

All Rust ran on one boat.dev sandbox (8 vCPU, Linux x64), in clean clones. The results in this table come from a clone that was never changed; wrong copies had their own clones and target directories. `git rev-parse HEAD` gave the commit and `git status --short` was empty before each group.

| Check | Result |
| --- | --- |
| `cargo fmt --check` | clean |
| `cargo clippy --locked --features squeal-daemon/dev-harness --all-targets -- -D warnings` | clean |
| `cargo test -p squeal-engine --lib facts::`, three times | 26 passed, 1 ignored, about 7 s each |
| The same, six at once on a busy machine | 6 of 6 passed, 10 s each |
| `facts::` with the ignored test `what_a_js_walk_names`, Node 22.19.0 and 26.13.0 | 27 passed on each |
| `--lib routed::tests` (the test-only commit) | passed |
| `--test assembly contract`, without Node | 6 passed |
| `--test assembly contract -- --ignored`, Node 22.19.0 and 26.13.0, Python 3.13 | 33 passed on each, `remote::routing::contract` included |

## Required run 1: wrong cells

One change at a time, then the `facts::` group. All were chosen before the worker's script was opened. **21 of 21 cells turned a test red. None hung.** The slowest took 31 s, the others 4 to 7 s.

| Table | Cell, and its wrong value | Test that failed |
| --- | --- | --- |
| Runner | Pytest `missing_imports_block_reuse` yes | `only_read_pytest_takes_no_stored_result` |
| | Jest `missing_imports_block_reuse` yes | `takes_stored_results` |
| | Vitest `startup_reads` Always | `startup_reads` |
| | Jest `wake_globs` yes; Vitest `wake_globs` yes | `wake_globs` |
| | Jest `slot` One | `slot` |
| | Pytest `own_node` yes | `own_node` |
| | Pytest `dormant_listing` yes | `dormant_listing` (31 s) |
| | Jest `closure_names_imports` yes | `what_a_js_walk_names`, **only with `--include-ignored`** (finding 1) |
| Place | JsRouted `starts_with_machine` no | `starts_with_machine` |
| | PytestRouted `producer_proof` None | `producer_proof` |
| | Container `records_empty_crash` yes | `records_empty_crash` |
| | PytestRouted `host_logs` no | `evidence_and_host_logs` |
| | Process `slot` None | `slot`, `a_place_overrides_only_what_differs` |
| | JsRouted `confirms_refresh` yes; PytestRouted `compares_routed` yes | `confirms_refresh_and_compares_routed` |
| | Process `takes_stored_results` yes | `takes_stored_results` |
| | PytestRouted `cancel` Stop | `cancel` |
| | PytestHere `routable` Yes | `routable` |
| | Process `loss_owner` Lane | `loss_owner` |
| | Container `partial_listing` yes | `partial_listing` |

Seven changes to what `At` and `Host::place` combine. **Six were red:** `dormant_listing` without the place, `own_node` without the place, `startup_reads` without the place, `slot` without the place, `takes_stored_results` without the place, and a routed pytest called `JsRouted`. **One stayed green:** `takes_stored_results` without the runner. It gives the same answer for every runner and place that exists, so it is not a wrong answer (note 3).

Afterwards the worker's `cells.py` ran on the final commit, which the worker had not done in full: **210 of 210 wrong values caught, none hung** (it includes the ignored test).

## Required run 2: the comparisons

**Each fact, and the product line its test really runs:**

| Fact | Line |
| --- | --- |
| conversion | `HostRunner::try_from` of the wire against `Kind::id` of the policy |
| `native` | `config.rs` 79, through `Config::read` |
| `needs_node` | `config.rs` 103, `gap.rs` 278, `plan.rs` 50 |
| `own_node` | `config.rs` 196, `gap.rs` 303 |
| `slot` | `Spec::lane` in `host/mod.rs` |
| `separate_pass` | `run/launch.rs` 111 (inventory 98) |
| `startup_reads` | `run/claims.rs` 64 to 66 |
| `wake_globs` | `remote/wake.rs` 27 |
| `dormant_listing` | `remote/dormant/mod.rs` 150 |
| `closure_names_imports` | pytest: `Discovery::new` in `host/mod.rs`. JS: the real runner hosts |
| `takes_stored_results`, `missing_imports_block_reuse` | `complete.rs` 65, 69 |
| `starts_with_machine` | `gap.rs` 212 |
| `loss_owner` | `gap.rs` 226, 252 |
| `cancel` | `Run::cancel` in `host/mod.rs`, `Flight::request` in `run/flight.rs` |
| `producer_proof` | `scan/proof.rs` 11, `run/poll.rs` 153 |
| `evidence`, `host_logs` | `run/launch.rs` 23, 150 |
| `exclusive` | `plan.rs` 180 |
| `keeps_walks`, `partial_listing` | `scan/cache.rs` 79 and 80; `scan.rs` 152 and 153 |
| `confirms_refresh`, `joins_discovery`, `compares_routed` | `confirm.rs` 21, 43, 56 |
| `first_look` | `first_look.rs` 62 |
| `routable` | `remote/mod.rs` 75, 84, 153, 154 |
| `records_empty_crash` | `complete.rs` 135 |

No comparison uses a copy of a branch's text. Two tests are no comparison with a branch: `only_read_pytest_takes_no_stored_result` holds a constant, and `a_place_overrides_only_what_differs` checks the table against itself (note 4). The worker disclosed the first.

**The less direct ones hold.**

- `startup_reads` sets `f.routed` itself, but only to ask a second line (68). The answer comes from lines 64 to 66.
- `producer_proof` and `records_empty_crash` supply the report, not the decision. Lane and None differ by `f.routed`, which `run/launch.rs` 23 sets, not the test. The wrong cell PytestRouted None was red.

**The other way round: a product branch changed, the tables left alone. 7 of 7 red:**

| Changed branch | Test that failed |
| --- | --- |
| `complete.rs` 65 accepts pytest here | `takes_stored_results` |
| `run/claims.rs` 64 without node:test | `startup_reads` |
| `remote/wake.rs` 27 with Jest | `wake_globs` |
| `confirm.rs` 56 accepts any routed host | `confirms_refresh_and_compares_routed` |
| `gap.rs` 212 for any project | `starts_with_machine` |
| `scan/proof.rs` 11 without containers | `producer_proof` |
| `run/launch.rs` 111 for node:test, not Vitest | `separate_pass` |

Then ten lines that the tests did not seem to reach. **10 of 10 stayed green** (finding 2).

## Required run 3: counts and binary

- `node check.mjs <commit>` exits 0 on base and head, and the output is the same byte for byte, with `--table` too: A 95, B 16, C 255.
- `cargo build --locked --release -p squeal-cli`, base and then head in one path. `.text`, `.rodata`, `.data`, `.eh_frame` and `.gcc_except_table` are equal, and so is the section table. 30 bytes differ: the build id (20), and 10 bytes in `.data.rel.ro`, each larger by 3. That fits the panic locations of `host/mod.rs`, which moved by the three added lines.

## Findings

### Should fix

**1. Three cells can be wrong with every CI job green. Proven.** `closure_names_imports` of Vitest, node:test and Jest is compared only in `what_a_js_walk_names` (`host/facts/tests/adapters.rs`), which is ignored. `rust.yml` runs no ignored tests. The engine step of `rust-parity.yml` names six `--test` programs and no `--lib`.

- Case: set node:test or Vitest to `false` and run the ordinary group: 26 passed. For Jest the ordinary run skips the same test.
- Harm: none now. Once `learn.rs` asks the fact, a wrong "yes" could let a run count without a new listing.
- Fix: add `cargo test --locked -p squeal-engine --lib facts:: -- --ignored` with `SQUEAL_NODE` to that step. The worker reported the gap and does not own the file.

**2. Ten lines that S2, S3, S4 and S6 will replace have no comparison here, and the worker's list names only some. Proven.** Each was changed alone and the whole group stayed green:

| Line | Inventory | Fact | In the worker's list |
| --- | --- | --- | --- |
| `run/launch.rs` 88 | 75 | `separate_pass` | no: it names 98, which **is** driven |
| `drive.rs` 220 | 215 | `exclusive` | no |
| `scan/cache.rs` 47 | 41 | `keeps_walks` | no |
| `scan.rs` 168 | 166 | `partial_listing` | no |
| `run/poll.rs` 74 | 74 | `loss_owner` | no |
| `run/poll.rs` 164 | 159 | `producer_proof` | no |
| `complete.rs` 323 | 311 | `producer_proof` | no |
| `run.rs` 50 | 50 | `evidence` | no |
| `learn.rs` 188 | 151 | `evidence` | yes |
| `standing.rs` 26 | 26 | `evidence` | yes |

`drive.rs` 199 (inventory 194), `quiet.rs` 276 (222) and `standing.rs` 33 are in its list and were not changed here. `quiet.rs` 276 has the contract tests of row 722.

- Read, each of these lines gives the answer of its cell for every form it meets. So the cells stand; what is missing is the proof at that line.
- Case: S3 replaces `drive.rs` 220 with the wrong fact. The facts group stays green, and a listing may start in a container that is running tests. Whether another engine test would see it was not tried.
- Fix: no change to this commit. Put this list in the S2, S3 and S6 rows: each line needs a test of the old answer in the commit that replaces it (compatibility rule 5).

### Notes

3. **The runner half of `At::takes_stored_results` decides nothing.** Pytest is the only "no", and both of its places say no too. Row 032-736 makes it "yes" for all four runners. Remove the runner fact in that row, or say what will ever set it to no.
4. **Two tests are not comparisons.** `only_read_...` is a constant, as its name says, and 736 removes the need for it. `a_place_overrides_only_what_differs` is a rule about the form of the table. It is the only catcher of overrides that change no answer, so it does work, but it proves no cell.
5. **S2 cannot remove the mark for unused code**, though the comment in `host/mod.rs` says so. `cancel`, `exclusive`, `evidence` and others are first read in S3 or later. Tried: mark removed and three branches replaced, and `cargo check` gives 6 warnings, among them "multiple fields are never read"; CI denies warnings. Move the mark to what is still unused, or say "the last caller".
6. **After a replacement the group proves nothing for that branch.** With three branches replaced (below) it passed, because table and branch are then the same thing. `tests.rs` says that the test goes with the branch. S2 must put the old answers there as literals, for every form, or a wrong cell is no longer seen.
7. **`Spec::at()` answers `JsHere` for a project that a machine runs.** `spec.at().takes_stored_results()` compiles and says yes for routed JS, where today's branch says no. The comment warns of it; the compiler does not. A helper that takes the host and the project would remove the trap. Plausible, not a fault now.
8. **One comment is wrong.** `tests/home.rs` ("the container's too") and `tests/adapters.rs` ("here and in a container") say every native listing starts at `Discovery::new`. pytest in a container does. node:test and Jest in a container are decoded in `host/container/js/observations.rs`, which takes `imports` from the container. The cells are right.

## What was read

**Against the design.** Every cell equals the design's tables. The additions and differences are the seven the worker reports, and each reason holds in the code:

1. `starts_with_machine`: `gap.rs` 207 to 213 asks for a JS project while a machine is bound. A failed routed pytest is tried again here, because `Config::attempt` builds it with `Host::native`.
2. Overrides: a command has slot One; `own_node` and `dormant_listing` name `Spec::Js`, so a container says no; `complete.rs` 65 turns a container away before 69 is asked.
3. `tentative_keys` is `complete.rs` 65.
4. `wake_globs`: the list in `remote/wake.rs` 27 has no Jest.
5. A computed import is `Gap::Learned`, and `complete.rs` 53 skips it for any runner.
6. `host/routed.rs` still converts by string and `unwrap`. Outside this row.
7. The ignored `--lib` test: finding 1.

Names ask the question of the branch. `needs_node` also answers for `node_modules`; its comment says so.

**Usable by S2 to S6.** These three replacements were written, compiled and passed the group on a throwaway copy:

```rust
// complete.rs 65 to 72
let runner = self.config.hosts[part].at().runner;
let at = self.hosts[part].place().map(|place| host::At { runner, place });
if !at.is_some_and(host::At::takes_stored_results)
    || !index.is_current(&self.ledger, key)
    || (runner.is_some_and(|k| host::runner(k).missing_imports_block_reuse) && c.imports.is_none())

// confirm.rs 20 to 24
h.place().is_none_or(|p| p.facts().confirms_refresh && h.omitted().is_some())

// run/claims.rs 63 to 67
match self.config.hosts[f.part].at().startup_reads() {
    host::StartupReads::Never => false,
    host::StartupReads::Observed => self.config.policy["observe"] == Value::Bool(true),
    host::StartupReads::Always => true,
}
```

| Form | `complete.rs` 65 | `confirm.rs` 21 | `run/claims.rs` 64 |
| --- | --- | --- | --- |
| JS here | yes; node:test only with imports | if nothing is omitted | node:test never, others if observed |
| JS routed | no | no | as JS here; line 68 then asks `f.routed` |
| pytest here, routed | no | no | always |
| Container | no | no | always |
| Process | no | no | never |
| Failed | no | yes | no run starts there; the project answers |

All are today's answers. S2 has to re-export the names from `host/mod.rs`: `facts` is private there.

**Row 032-736** needs three cells and no new rule: Pytest `takes_stored_results` yes, PytestHere yes, Container yes. PytestRouted stays no. node:test in a container is then barred without imports, by the cell it has already. The proof of the local Python that `plan/evidence.rs` wants is not a fact and stays that row's work.

**The rest.**

- No `_` arm over runners or places in the product code. The mark for unused code stands once, in `host/mod.rs`.
- `host/routed/tests.rs`: same script, same mode, same assertions. Only `cp` writes the program now. The test still proves that a retiring host drains both answers.
- `git diff --stat f8ed48641b..5873533de8`: `bed.rs`, `configured.rs` and `peer.sh`, all under `host/facts/tests/`. So the benchmark's correctness PASS on `f8ed48641b` stands for this commit. It was read in the worker's scorecard, not run again.
- Size: 417 lines of tables, 1,295 of tests. Over-built: only note 3. Every fact but `closure_names_imports` has a line in the inventory, and that one was asked for by the row.
- After the runs no process and no `squeal-facts-*` directory was left.

## Not tested

- macOS, and real Docker. The containers are stand-ins in the facts tests and in the contract tests.
- Hosted CI: no run was found for this commit.
- The full engine suite. For finding 2, only the facts group ran against each changed line.
- Speed. Nothing calls the tables, and the code sections are equal.

## For the coordinator

Land S1. Give finding 1 to whoever owns `rust-parity.yml`, before a slice makes `learn.rs` ask the fact. Copy the table of finding 2 and notes 5 and 6 into the S2 brief.
