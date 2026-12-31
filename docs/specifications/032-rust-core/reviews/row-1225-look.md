# 032-1225: lint writes found before the event

**PASS ad34f66c6517810b4037d8c4306d48c5f585b4f9** for the agreed scope. Zero open blockers, two resolved findings, one accepted correctness limit below. No nits. The backlog measurement is on the original change, not a repeat on the link repair.

## Link re-review

`git rev-parse HEAD` = `ad34f66c6517810b4037d8c4306d48c5f585b4f9` (R), clean, one commit on `075784c867` (A). Base before A: `856d9f2c7a` (B). `git diff --check 856d9f2c7a HEAD` clean. Compared with the superseded repair, only the method and its callers changed names. R checks the previous and staged listing for both listed and unlisted links before checking the live path (`assembly/in_place.rs:28-35`, `listing/mod.rs:68-72,169-171` in `squeal-engine`). It need not infer file type from a blob.

GitHub Actions 52946329486, probe `883618098c`, built R cleanly on Ubuntu 24.04 and macOS 26 with `cargo build --locked -p squeal-daemon --lib`. Same external driver method as below. The job reports the measurements; success means the driver ran, not that every comparison matched. Private material 52945821069 passed on R. Only link cases repeated on R as requested. No full-suite evidence on R.

| Full look on R, both systems | `pending_writes` at change | Non-stale pair / fresh pair |
| --- | --- | --- |
| Regular to symlink and back, different bytes | unknown each way | FF / FF, both results from call 2 |
| Same two directions, regular file contains the link spelling | unknown each way | FF / FF, both from call 2 at revision 0 |
| Replace linked module imported by the plugin, ESM and `createRequire` | unknown | PP / PP |
| Git-ignored imported symlink to regular file, declared input | unknown | PP / PP |
| Git-ignored regular module to symlink, declared input | unknown | unknown, unknown / PP. No cached result, `problem: true`, also on B (Ubuntu) |

## Known limit: undeclared, Git-ignored plugin symlink

**Proven, accepted as non-blocking by the coordinator on 2026-12-31.** R can store a wrong result in this case. Run 52946329486, `hidden-beside` (`.github/workflows/look.rs:43-48,77,93,101-110` at probe `883618098c`):

1. Ignore `local/`. The project plugin re-exports `./local/flag.mjs`, a symlink to `../flag.mjs` exporting `true`. Do not declare the link as an input. `git check-ignore` succeeds and the direct driver reports `ledger=false`.
2. After lint reads the enabled rule, during the full scan, write `note.txt` and replace the link with a regular file exporting `false`. The old target stays unchanged.
3. R named only `note.txt` on both systems. It kept the first call's FF at revision 1 (`pending: false`, `problem: false`, two failures). A fresh invocation gave PP. B on Ubuntu returned unknown, retried and stored PP. No transitions were emitted in these fixtures. This paired difference is real.

Without the `note.txt` write, B on Ubuntu and R on both systems all kept FF against fresh PP at revision 0. The engine cannot classify a path missing from its listing, extra inputs and ledger (`listing/mod.rs:548-570`). Checking the loaded target does not prove that the import still resolves there. **Remedy tested:** add `"inputs":["local/flag.mjs"]` to `squeal.config.json`. In the isolated replacement control the ledger then contained the path, the scan refused the call, and R stored PP on both systems. This is not a claim that arbitrary ignored imports are covered. A future fix should retain and recheck the import path as well as its resolved target. Keep both controls.

## Resolved findings

1. **Proven on A.** `rust/crates/squeal-engine/src/assembly/in_place.rs:18-33` admitted an interval scan based on the type *after* replacement. A symlink `prior -> note.txt` replaced by a file returned `Some(["prior"])` instead of B's `None` on both systems. This breaks the row's rule that links refuse the call. Ubuntu follow-up 52945041466 (probe `1c6c29d60b`): even writing the literal `note.txt` as the replacement retained both first-call tags on A instead of B's second-call tags. A also misclassified a link at the imported module. Both ESM import and `createRequire` ultimately stored PP as fresh lint did on A and B. The classification and refusal failed, not the final verdict in these examples. The replacement tests both snapshots, including stamp-only changes.
2. **Proven on the first repair `39e63581ce`.** `rust/crates/squeal-engine/src/listing/mod.rs:169` defined a second `Listing::linked` beside `listing/trees.rs:267`. On both runners 52945383754 `cargo build --locked -p squeal-daemon --lib` failed with E0592 and E0034 before any link trial. A and B built with the same command. The replacement renamed the method and its callers.

## Original candidate: verification

`git rev-parse HEAD` in the clean review checkout: `075784c867db9363be0caab2f714ab5ec2a4e148` (A). Parent `856d9f2c7a1a301875cdeb8bc256b886b045a0ba` (B). The worker started at `d9324486e7`, not A. Used a separate checkout and checked out each exact SHA with a clean status on the runners. `GIT_NO_REPLACE_OBJECTS=1`.

- GitHub Actions 52943147394 on A: Ubuntu `pnpm install --frozen-lockfile`, `pnpm run lint`, `pnpm run typecheck`, `pnpm run build` exited 0, `git status --short` empty. On Ubuntu and macOS `cargo test --locked -p squeal-engine --test assembly pending_writes -- --ignored --nocapture`: `1 passed; 0 failed` each. The run failed to link my external probe. I supplied Cargo's per-crate search paths in the next run. No product change.
- 52943799512, probe `bf9f1ec891` on `probe/review-1225-look-c4fe`: `cargo build --locked -p squeal-daemon --lib`, `rustc --edition=2024` against those artifacts and the external driver, then the driver at A and B. Ubuntu 24.04 and macOS 26 succeeded. Inspected the measurements, not just the job exit. Native watchers, Node 26.13.0 and 22.19.0, isolated stores.
- `gh run list --commit` on A: Private material 52939631487 succeeded. No full-suite result seen. `squeal status --wait 60000` on the three changed paths returned 3 at revision 0 on the original worker checkout (remote dormant, no verdict). Not candidate evidence. No local builds or tests, full suite or boat benchmark. This is a focused beta review, not the stable release gate (process 6d, spec 032 D15).

## What the full scan found

My Git wrapper made the edit at `git status` during `reconcile`, after the drain that started the scan. I logged `pending_writes` and the trigger before acknowledgement. Separately I started a registration with a Node stand-in for oxlint, the real preload, two failing files and a local plugin importing `flag.mjs`. After it read both files, it marked the call and slept 1.5 s. I armed the same edit and requested a refresh. For watch loss I moved the watched root, wrote in it and moved it back instead. The direct driver saw `DroppedEvents` for loss and `Interval` for every other change.

A and B had the same final non-stale `lint.sqlite` states on both systems. A separate Node invocation on disk gave the same pair each time (48/48 comparisons). P = pass, F = fail, in `src/00.js`, `src/01.js` order. I checked `results` for first-call diagnostic tags too. These initial judgments created no `transitions` rows. Substituting F for the stored P after the source edit was detected on both builds on both systems.

| During the call | A: pending writes | Stored / fresh | First call kept on A |
| --- | --- | --- | --- |
| Edit first source | `src/00.js` | PF / PF | Second file only |
| Turn off rule | `.oxlintrc.json` | PP / PP | Neither |
| Change imported module | `flag.mjs` | PP / PP | Neither |
| Edit first source then restore bytes after 20 ms | `src/00.js` | FF / FF | Second only, first from call 2 at unchanged revision |
| Append unrelated ignore pattern | `.gitignore` | FF / FF | Neither |
| Write plus create | unknown | FF / FF | Neither |
| Write plus remove from tree | unknown | FF / FF | Neither |
| Write plus rename | unknown | FF / FF | Neither |
| Write plus replace regular file with symlink | unknown | FF / FF | Neither |
| Write plus switch to different commit | unknown | FF / FF | Neither |
| Lost events | unknown | FF / FF | Neither |
| Unrelated write | `note.txt` | FF / FF | Both |

B returned unknown throughout and kept no first-call result. A distinguishes changed stamps even with unchanged hashes. The caller filters skipped revisions (`registration/analysis/mod.rs:181`); `commit_part` removes written misses and `Round::commit` includes remaining files and observed inputs. `LintNeeds::reach` covers dotfiles. `Backend::write_with` rechecks inside the transaction. No frozen surface changed.

## Backlog on macOS

Ten independent roots per SHA. First settle 48 files. Change `.oxlintrc.json`, then write `note.txt` every 200 ms, without a forced scan. Stop at 48 new non-stale passing keys or 50 writes. Each lint call sleeps 1 s. Elapsed ms in round order (`-` = 0/48 at the 10 s cutoff, not proof it never completes):

- B: `- - 2800 1601 - - - - 4800 -`. 3/10 completed. Each miss started eight or nine calls of 48.
- A: `1600 1800 1600 1601 1801 1800 2002 1601 2003 2201`. 10/10 completed, one call of 48 each, median 1800 ms.

## Limits of this review

No installed oxlint binary, live user stores, harness acknowledgement, same-commit branch switch, same-clock-tick restore, or synthetic kernel queue overflow. Watch loss was a real root move. Ignore-file coverage checks rejection after a pattern edit, not a change to lint membership. The hidden-path base control ran only on Linux. Keep the 5 Hz test and the equal-byte swaps in regression coverage.
