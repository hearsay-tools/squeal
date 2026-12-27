PASS 57765c695f1bde38ed78815737a69afc750da50f

Independent review of beta.137 (`17897e4c3c`) through `57765c695f`, against spec 032 D18.
No proven new blocker in normal use. This verdict does not replace passing release CI.

## Scope and method

Step 1 inventoried 817 commits through `de0ce9ad1c`, 113 source-touch rows and their independent reviews.
Read all 50 unmatched patches, the cumulative product diff file by file, and the five-commit final delta.
This includes missing-review rows 717, 998, 1010, 1021 and 1022, plus post-review changes and the unnumbered shutdown change.
Reviewed interactions across key validity, observed/declared inputs, worktree ownership, hook receipts, stop/start and rollback.
The final delta changes status liveness, concurrency-test load, CI timeout and macOS lint handling; no additional blocker found.
Inventory: artifact `87a49668`. Source, fixtures, raw results, logs and CI snapshots: `review-next-evidence.tar.gz`, artifact `bb46245d`.

## Verification

All heavy checks used one reused Boat machine; no full suite ran locally.
Exact checkouts used `GIT_NO_REPLACE_OBJECTS=1`; controls were beta.137 and stable 0.1.812 (`ace84ed8f3`).
At `de0ce9ad1c`: `pnpm install --frozen-lockfile`, `pnpm run lint`, `pnpm run typecheck`, `pnpm run build` passed; generated bundles had no drift.
Lint reported seven warnings and two informational notices, with no fixes applied.
Fresh `cargo build --locked --release -p squeal-cli` and `cargo fmt --check` passed.
At final `57765c695f`: release build and formatting passed; final binary SHA-256 `0990207167e6eb164b6ee3daa7ad41ba9b0478ba455fef811ce6f8597f06fc26`.
`cargo test --locked --release -p squeal-cli --test cli status_wait::alive -- --test-threads=1`: 7 passed, 0 failed.
An initial targeted attempt failed setup because the custom target directory lacked runner-bundle discovery; linking its installation bundle fixed setup without source changes.
The report-only sparse worktree's `squeal status --wait 60000 <report>` returned no daemon/no verdict; no affected-test pass is claimed. Full-suite evidence comes from CI below.

## Real-program interaction checks

The main matrix used `de0ce9ad1c`; final status tests and the final idle/wake check used `57765c695f`.
Each result comparison used the real runner directly, with separate homes for versions and fixtures.

| Pair exercised | Head result | Controls |
| --- | --- | --- |
| Worktree links + ignored subprocess inputs + shared-folder edits; two worktrees, six alternating edits, restart; Node and Vitest | 128/128 current answers matched direct runs | beta.137 had 19 wrong answers; stable had 18 |
| Actual external npm link + ignored subprocess input, two worktrees | 32/32 current answers matched | beta.137 and stable each had 6 wrong answers |
| Nested git repository manifest `main` switch + extension candidate + restart; Node and Vitest | 36/36 current answers matched | beta.137: 12 current, 24 not current; stable: 8 wrong current answers |
| Kept Docker runner + child server + four fail/pass edits + Stop + removed worktree + daemon SIGKILL/restart | Four isolated Docker judges matched; Stop/removal cleaned their containers; old server container gone before the new run | beta.137 retained the killed daemon's old container and the removed worktree's container |
| Four Claude/Codex sessions + both Claude Stop phases + failure/recovery/wake, Node and Vitest | Each session received exactly two failure transitions and one recovery; no repeated transition; all six direct comparisons matched | Earlier same-case controls retained stable faults; no new head loss shown |
| Stable used store → packaged native update → work/edit → rollback to 0.1.812, with active Docker runner | Update and rollback exited 0; active container removed; stable resumed and caught the next bad edit | beta.137 also passed this sequence |

Final-head idle/wake check: pass → Stop in four sessions → idle → bad edit/prompt wake → recovery.
A passive native Stats snapshot before the Vitest wake showed `quiet=true`, `hosts=0`, `idleDue=true`, no running/pending work and no owner/cleanup failures.
Both final-head runners matched seed/failure/recovery (6/6); every session received exactly one failure and one recovery.
One Codex prompt hook reported unavailable; later events delivered both transitions. No lost result or notification was demonstrated.
Earlier empty TypeScript-only rest-marker queries were discarded as native-rest evidence.
Node's shared-folder subprocess fixture explicitly declares that input; an earlier undeclared-input fixture is excluded from passing counts.

## CI at the release version stamp

beta.233 `50211844ed13eb747d4875be7d0fb1cf0c171521` is the reviewed line plus its version stamp.
- [Parity 52028216181](https://github.com/hearsay-tools/squeal/actions/runs/52028216181): passed, all 14 jobs.
- [CI 52028216172](https://github.com/hearsay-tools/squeal/actions/runs/52028216172): pending at 01:35 Europe/Warsaw, 27 December 2026; Node 22 shard 5/6 retry running, other required Node jobs passed.
- [Rust 52028216186](https://github.com/hearsay-tools/squeal/actions/runs/52028216186): Ubuntu x64 passed; ARM failed in `age_the_note` at `tests/daemon/hung.rs:94`; macOS failed and is nonblocking under the coordinator's instruction.
ARM code diagnosis: `Slot::open(create=true)` exposes `.unheard` before the 16-byte write; the test reads and unwraps its first eight bytes without waiting.
The production short-note read returns `InvalidData`; `unheard` ignores that error and rewrites the note. Test and waiter-lock code are unchanged since beta.232.
The coordinator reported the Node retry follows its install-test socket-helper setup failure; this review does not claim that retry passed.
Release CI is therefore not fully green at this report; the coordinator owns the remaining CI decision.

## After stable

- Pre-existing in head, beta.137 and 0.1.812: declare ignored `local/**`, read through its internal symlink in a subprocess, edit the linked target; file/folder variants each retain two wrong current passes, including after restart.
- Pre-existing in all three: `npm link` an external package that reads `data.log`, change only that file; the old current pass remains after edit and restart (two wrong answers per version).
- Investigate the single transient Codex prompt-hook unavailability above; following hooks delivered the expected failure and recovery once each.
- Harden the ARM test helper to wait for a complete note; its current panic is not evidence of a wrong product verdict.

No product edits proposed. The integration path keeps the reviewed ownership and invalidation rules; the remaining faults above do not establish a new regression over either control.
