# Beta.8 R3 bounded review

PASS `9ef5d169c70ce739158d7f0c029dcad18fa7e02e`. Zero open blockers. Two proven blockers found on R2 (`b4582e9ea9df8ce79335bc6d28743753ef8b6ccd`) were reported immediately and are closed by R3. One carried upgrade note remains. Reviewed `bcbec8b419..b4582e9ea9`, then the seven-file R3 delta. Skipped `bench/beta-check` as requested.

## Verification

`GIT_NO_REPLACE_OBJECTS=1` was set before commit inspection. Host HEAD and the isolated Boat checkout both matched each pinned candidate. Before probes, the R3 checkout was clean and its index tree matched the candidate tree. Scratch changes added tests only; product sources stayed at the candidate. No Rust work ran on the host. No full suite or benchmark was run; process 6d applies. Packaged Cezar smoke and rollback belong to the coordinator.

R3 commands on Linux x64, repository root unless marked `rust/`:

| Command | Actual result |
| --- | --- |
| `corepack pnpm install --frozen-lockfile` | Exit 0 |
| `corepack pnpm run lint` | Exit 0; existing 3 warnings and 2 infos |
| `corepack pnpm run typecheck`; `corepack pnpm run build`; `git diff --exit-code` | All exit 0; no tracked build drift |
| `rust/`: `cargo fmt --all -- --check` | Exit 0 before scratch tests |
| `rust/`: `cargo clippy --locked -p squeal-engine --all-targets -- -D warnings` | Exit 0 before scratch tests |
| `rust/`: `cargo build --locked -p squeal-cli --bin squeal` | Exit 0 |
| `rust/`: `cargo test --locked -p squeal-engine --test keying trees -- --nocapture --test-threads=4` | 10 passed; timing probe ignored |
| `rust/`: `cargo test --locked -p squeal-engine --test assembly review1 -- --include-ignored --nocapture --test-threads=3` | 8 passed on Node 26.13.0 |
| Same scratch filter on Node 22.19.0, adding `--skip review17` | 7 passed; container case excluded |
| `rust/`: `cargo test --locked -p squeal-engine --test assembly remote::routing::listings -- --include-ignored --test-threads=3` | 4 passed on Node 22.19.0 |
| `rust/`: `cargo test --locked -p squeal-daemon --features dev-harness --test store_and_engine inventory:: -- --include-ignored --test-threads=3` | 11 passed, Node 26 with Node 22 peer |

Squeal's host `checks` reports `Test files now: 0`; it does not cover these Rust checks. The host has no installed dependencies. The final `squeal status --wait 60000 docs/specifications/032-rust-core/reviews/beta-8-r3.md` returned exit 3, `Selection: unknown`, `remote dormant`, and a 60-second deadline. No affected-test pass is inferred from that state.

Exact R3 CI inspected: [Rust 51204650273](https://github.com/hearsay-tools/squeal/actions/runs/51204650273), [parity 51204650293](https://github.com/hearsay-tools/squeal/actions/runs/51204650293), [packages 51204650287](https://github.com/hearsay-tools/squeal/actions/runs/51204650287), and [CI 51204747890](https://github.com/hearsay-tools/squeal/actions/runs/51204747890) were in progress at inspection. Private material 51204651026 passed. This review does not certify pending CI or replace the beta publication checks.

## Blockers found on R2, closed on R3

### B1: skipped node_modules descendants certified as whole

**Proven on R2, blocking there; closed on R3.** R2 `listing/trees.rs:69` skipped every `node_modules` directory without clearing `whole`.

Both inherited `review14_node_modules_descendant_*` probes failed on R2. An ordinary Vitest test calls `fs.readdirSync('data', {recursive:true})` and fails if names contain `node_modules/empty/new`. After adding that directory during the gated run, R2 returned `Accepted`, `Pass`, `current=true`, `same-key=true`. A forced run on the identical final disk returned `Accepted`, `Fail`. Between runs, `confirm_inputs` returned true with the old PASS current and the same key. The fixture directory is not an installed package; no dependency installation changes. An ordinary tree-scanning test can meet this case, so this is a wrong result under process 6d.

Historical package comparison, fresh isolated fixtures in parallel: stable 0.1.812 and beta.7 both returned current/PASS after the mkdir and current/FAIL after force. Beta.6 refused recursive results and returned unknown, including after force. The corresponding during-run attribution follows beta.6's unconditional recursive-evidence refusal and beta.7's incomplete descendant proof; it was not separately repeated on each historical package.

R3 marks reachable `node_modules` and `.git` directories partial. The during-run probe now returns `Unstable`, no states, and no current result. The adapted between-run probe observes the learning discard, three unstable runs, then `Unknown` without a saved result. A further ignored descendant edit does not restart it. Removing the excluded subtree makes it whole and allows an accepted current result. No installation or git metadata is traversed.

### B2: an unlistable historical directory reused an absent-listing key

**Proven on R2, blocking there; closed on R3.** R2 `keying/reads.rs:76` substituted `ABSENT_LISTING` for an unlistable followed descendant, while saved-result trust compared the key and producer rather than tree completeness.

`review15_historical_directory_becomes_unwhole_at_same_key` uses real Vitest, without declared inputs. It first recursively reads `data/sub/deep/two.txt`, permanently learning `deep/`. Replace `deep` with an ordinary file and settle a PASS. Then replace the file with `deep/.git/`. The parent names are unchanged and the historical `deep/` segment was absent in both cases. After refresh, R2 returned `confirmed=true current=true same-key=true`, phase `Settled`, with the prior PASS. The test now sees `sub/deep/.git` and would fail.

Beta.6 cannot establish the initial recursive result. Beta.7 rejects the unknown listing instead of using this new fallback. Stable's disk listing reads `.git` as a changed name rather than the absent marker, so this specific fallback collision is new to beta.8; that exact stable transition was source-checked, not runtime-repeated.

R3 adds a separate partial segment to both local and machine-specific key construction, clears the reusable view and includes `partial` in memo comparisons. The same probe now returns `confirmed=true current=false same-key=false`; the old PASS remains historical. The new keying regression alternates file and nested checkout twice and checks both directions. The copyable independent probe was retained and sent to the coordinator.

## Answers and carried limits

- Original B1 empty-directory addition during a run, addition between runs, and removal/rename controls pass. Empty and ignored descendants are followed. Local and routed execution reject overlapping changes. The container harness also rejects a new directory below an empty descendant; this uses the real Jest adapter and Docker protocol fixture, not a live Docker service. Restart and unequal-worktree empty-directory cases pass through the real journal/store tests.
- A test which creates a directory between two recursive reads and removes it before completion gets `Stale`, no states, and no current verdict. No new wrong result was found in that case.
- A recursive report cannot be saved with partial tree evidence. Prior whole keys do not contain the new segment. Both key-construction paths append it; memo hits compare the partial flag; partial views are absent. A later execution reporting no recursive read remains subject to ordinary report coverage, so the marker is not a universal ban on saving results. No wrong-current scenario from that distinction was proven.
- The scheduler change can stay. Given-up tests are unknown, not current pass/fail. A focused probe gives up `x.test.mjs`, starts another test behind a gate, edits a source imported by `x`, then releases the gate. Both tests become current, and `x` leaves no fifth scratch directory. This passed on R3; the same probe also passed on R2 with Node 26 and 22. Existing explicit-request, restart, source-edit and peer-edit controls pass.
- An ordinary tree keeps its key. A beta.7-saved pass for `data/sub/deep/two.txt`, with no empty or ignored descendants, upgraded to R3 with key `37916ce8758eeac2663b5e188fa48647fa36813e3e34838d7792ae15c00c73d0` unchanged and the run count still 2. A beta.7-saved B1 pass with a newly added empty descendant upgraded to R2 as a true FAIL; beta.7 persists the recursive root that stable lacks. The R3 delta preserves that complete-tree behavior.

**N1, proven carried note, not a new blocker.** Stable persists expanded `observed.*` directories without the recursive-root family. Stable saves a B1 PASS, is stopped, and `data/empty/new` is made. Beta.8 R2 then returns current/PASS; force followed by status returns current/FAIL. The exact stable-to-beta.6 comparison also returns the old PASS before force, then unknown because beta.6 refuses recursive reports. Stable has the underlying stale-PASS defect too. The coordinator explicitly carries this into its own row and beta. Proposed fix: distrust legacy directory-read results until fresh evidence identifies recursive roots, or restore sufficiently conservative proof. One forced execution clears the obsolete pass on beta.8; the first fast checkpoint may say abandoned while the learned key causes the correcting rerun, so read status afterward. R3 does not change legacy observation loading.

The known direct symlink-root limit was not filed anew. In the isolated `alias -> data` upgrade fixture, beta.8 immediately returned unknown/no key; the claimed delay until its first run was not reproduced. Force could not execute while keying was blocked. Replacing the link with a real directory, then forcing and waiting, recovered to the correct current FAIL. Leaving the link can leave the test unknown. The known ordinary-file self-mutation loop and the generic given-up wording remain outside this repair.

Two R2 setup failures were not product findings: the mixed-runtime inventory test requires distinct Node versions, and the imported-source scratch initially reused a single-file positional helper for two files. Corrected setups passed. A floor container save test hit its 12-second fixture deadline during parallel work; an isolated floor run passed. Historical upgrade attempts using the wrong runner entrypoint were discarded. Some old-beta cleanup commands timed out after a newer daemon had taken over; their preceding key/result observations were retained, but no rollback claim is made from those scripts.

No product edits were made by the reviewer. No additional fix wave is required for R3's bounded repair. Publication still needs the coordinator's exact-commit Linux CI and packaged Cezar evidence.
