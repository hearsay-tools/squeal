# 032-1413: restart with marks off

PASS e0118c6254984cad09ad19956b314a61978683b2

No blockers. One documentation note.
Range `74d10a2e1a58f16a25ff161ac14b6af99b606048..e0118c6254`.
This reviews the fallback, not the wider name comparison.

## Verification

- The source checkout of each job checked `git rev-parse HEAD` against the
  full SHA above. `git diff --check 74d10a2e1a..e0118c6254`: clean.
  The review checkout is separate. Its `squeal status --wait 60000` for
  `shared_walks/marks.rs` and the CLI's `run/shared_walks.rs` gave no verdict:
  daemon stopped at revision 0, 2,443 of 2,974 unknown. No host builds.
- GitHub Actions 53284741256, probe `74dcca416293d2d7c2bf819d88b1838b01576d98`,
  `.github/probe/off1413.py`. On Linux, Node 26.13.0, Vitest 5.0.3:
  `pnpm install --frozen-lockfile`, `rustup toolchain install`,
  `cargo build --locked -p squeal-cli --bin squeal` succeeded, as did
  `pnpm run lint` (5,712 files, 28 warnings, 2 infos), `pnpm run typecheck`
  and `pnpm run build`. `git status --short; git diff --exit-code`: clean.
  `cargo test --locked -p squeal-cli --test cli -- run::shared_walks::named::a_new_file_that_takes_an_import_over_is_found_by_the_next_daemon --ignored --exact --test-threads=1`:
  1 passed. The run is red for one assumption in the probe, explained below.
- Only the private-material check was available on the fallback branch
  (53280212056, passed). No full suite or benchmark here. The cost estimate
  on the task page, 54–56 rather than 9.6 CPU seconds for a known worktree,
  comes from earlier measurements, not a new measurement of this SHA.

## Reproduction

`lib/price.mjs` re-exports `../rates`. `rates/package.json` leads out to
`../lib/defaults.mjs`, which exports 1. Invoice expects 1; control imports
nothing from the project. Seed with a passing standalone Vitest run, `start`,
`run tests --wait 30000` and a passing named wait. Commit `rates.mjs`
exporting 2 without changing either the importer or the old target.

In run 53283946094 the broken `1b24ba4f09` returned 0 for invoice at rest and
through `run tests tests/invoice.test.mjs --wait 20000`, both after a restart
and with the daemon still running. Standalone Vitest exited 1, expected 2 to
be 1. The daemon counted both borrowed lists as made here. On beta.268
(`4dda60178d`), the first folder wait passed prematurely after restart, but
invoice, both sources, the settled result and `run` all failed as expected.

## Fallback results

For each edit I started five `status --wait 18000 --json` requests together:
invoice, its folder, the importer, the new source, and invoice plus control.
Then I asked again for invoice and the new source after two seconds, checked
control, ran the group naming invoice and compared with standalone Vitest.

| Change | Restart here | New worktree, first still running | New worktree, daemon stopped before edit |
| --- | --- | --- | --- |
| `../rates` as above | 1 | 1 | 1 |
| `@app/rates?plain`, alias to the project root | 1 | 1 | 1 |
| TypeScript `import('../rates' as const)` | 1 | 1 | 1 |
| `../cost.js` with `cost.ts` present, then `cost.js` added | 1 | 1 | 1 |
| `../active/rates` through a directory link, new `v1/rates.mjs` | 1 | 1 | 1 |

Each 1 means all five first calls, both later waits, the group request and
Vitest exited 1. Vitest reported `expected 2 to be 1`. Control passed.
Invoice still passed in the unchanged first worktree. The `.js` change
caused one list to be refused and one confirmed. For the other four forms
both were borrowed and the daemon logged `1 the same, 1 not`. With no edit,
both were confirmed equal, even though no test needed to run again. No
marks file appeared.

### Earlier stores

I seeded three stores per earlier build (original edit, alias edit and no
edit). Then I stopped the old daemon and started the fallback on the same
path and store. Both edits exposed the failure at each invoice check. With no edit,
invoice passed. The deliberately absent `rates.mjs` got exit 3.

- `1b24ba4f09` wrote `2 of 2 marked as made here` in all three. The 116-byte
  marks files were unchanged by digest. The fallback took both lists but
  counted **zero** as made here before. It confirmed both, including the
  unchanged pair.
- `4dda60178d` wrote both lists and no marks. The fallback took **zero**
  lists and made both itself in all three scenes. The first probe at line 168
  wrongly required `all confirmed here` on the unchanged case. That message
  applies only to borrowed lists; the log instead said `2 made here in all`.
  Run 53285567537 (probe `648606333a7d8e43b55daa20cc196b005b489eee`)
  required zero lists taken, two made and zero marks written. It passed
  all three upgrades. It also checked the original edit with the fallback
  daemon running throughout: all five first calls, the later invoice and
  source waits, the group request and standalone Vitest exited 1, control 0.

### Random check

`cargo test --locked -p squeal-daemon --features dev-harness --lib --no-run`
then `hunt::random_steps --exact --ignored --nocapture` with `HUNT_LISTS=1`,
`HUNT_SHADOW=1`, `HUNT_STEPS=40`. Seeds 319 and 407 both printed `HUNT CLEAN`:
1,606 and 1,916 results compared, 1 and 3 restarts, 3 and 2 shadow steps.
The hunt skips comparisons during confirmation and counts the known
032-1208 exception separately (7 and 5 observations). It does not replace
the five early waits above.

## Why a mark cannot settle a result here

- In `squeal-engine/src/assembly/shared_walks/marks.rs:37-59,79-88`,
  `BELIEVED` is false in the library used by the CLI and daemon. No project
  enters `Here.packages`; `Marks::mark` therefore returns `None` for every
  project. This applies to **both** `take` and `marked` in `mod.rs`. Old marks
  may be read, but cannot put anything in `Taken.own`. Writing an empty set
  leaves old files alone (`squeal-daemon/src/walks/marks.rs:30-34`).
- `scan.rs:464-490` can still borrow lists for the first keys. But
  `shared_walks/mod.rs:501-511` puts **each** in `unconfirmed.take`, never
  `know`. `confirm.rs:192-255,286-357` asks this runner, bars results for a
  difference, forgets the old walk and lists again. `status_wait/selection.rs:174-178`
  and `own_proof.rs:209-221` do not treat an unconfirmed pass as current.
- Part C only shares compressed bytes.
  `squeal-daemon/src/inventory/capture.rs:24-42` resolves local path ids and
  serializes both static and dynamic edges. `inventory/packed.rs:12-56`
  shares by the hash of that entire text, through weak references inside
  one process. It neither supplies a runner closure nor changes confirmation.

## Notes for a later change

**Proven, non-blocking:** `squeal-engine/src/assembly/NOTES.md:630` still
says the next daemon asks nobody. Label that design as suspended while
`BELIEVED` is off. Engine unit tests compile with marks **on**; the CLI
reuse test and the engine marks integration module are compiled out. Keep
the real CLI test that restarts on a changed import. Before restoring marks,
also test an old store and an unchanged tree: a correct pass alone cannot
tell whether the runner was asked. This fallback does not prove a stronger
name comparison.
