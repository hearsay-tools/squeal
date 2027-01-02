# Beta.269, part c: the proof at restart

FAIL 1b24ba4f09f25216b9cbd382683503026ec7760a

One proven blocker. A saved pass survives a change in what an import resolves
to. The same test fails after the same restart on the review
base `1d12f53e0c415cae38bbedbb648e54ade37375d2`. This is the second read of
1413 A+C (`7ff8c09ece`), 1425 (`d4cb951a9a`) and 1395 shared (`65eeb6e914`),
not the wider matrix in part a.

## Verification

- `git rev-parse HEAD`: the source above. `git status --short` and
  `git diff --check 1d12f53e0c..HEAD -- rust`: no output.
- `squeal stop --until-start .`, `squeal checks`, `squeal status --wait 60000`
  naming `shared_walks/mod.rs`, `status_wait/own_proof.rs` and `drive/shared_look.rs`:
  no verdict, daemon stopped at revision 0, 2,443 of 2,974 unknown. No local Rust checks.
- Run 53278477460, probe `3f5354201b8f24deba417ed82af26182f0fe8083`,
  `.github/probe/scene.py`. The workflow verified that the comparison
  ran, not that the candidate passed. Separate clean checkouts printed the exact
  SHAs above. On Linux, Node 26.13.0, `pnpm install --frozen-lockfile`, then
  in `rust`, `rustup toolchain install` and
  `cargo build --locked -p squeal-cli --bin squeal` exited 0 on both.
  `python3 -u ../probe/.github/probe/scene.py` exited 0 on both.
- Candidate `pnpm run lint`: `Checked 5712 files in 6s. No fixes applied.`
  28 warnings, 2 infos. `pnpm run typecheck`, `pnpm run build`: exit 0.
  `git status --short; git diff --exit-code`: clean.

## Proven blocker: 1413 A trusts a mark after the import changed

1. Vitest 5.0.3, `baseline.onStart: lookup-then-run-missing`. Set
   `rates/package.json` to `{"name":"rates","main":"../lib/defaults.mjs"}`.
   `lib/defaults.mjs` exports default `1`. `lib/price.mjs` says
   `export {default} from '../rates';`. `tests/invoice.test.mjs` imports that
   price and expects 1. `tests/control.test.mjs` always passes.
2. `node node_modules/vitest/vitest.mjs run tests/invoice.test.mjs` exits 0.
   `squeal start`, `squeal run tests --wait 30000`: both files pass.
   `squeal stop`. `git switch -qc release`. Add and commit only `rates.mjs`
   with `export default 2;`. No edits to installed files, importer or old target.
3. `squeal start`. Issue the first five `squeal status --wait 18000 --json`
   calls together. Wait two seconds after all return, then ask for the test
   again. Last, `squeal run tests tests/invoice.test.mjs --wait 20000`.
   Each cell shows exit code and elapsed wall milliseconds, one observation.

| Request | Base | Candidate |
| --- | ---: | ---: |
| `tests/invoice.test.mjs` | 1 / 1350 | 0 / 1352 |
| `tests` | 0 / 359 | 0 / 363 |
| `lib/price.mjs` | 1 / 1349 | 0 / 1349 |
| `rates.mjs` | 1 / 1348 | 3 / 1349 |
| Invoice and control | 1 / 1348 | 0 / 1349 |
| Invoice at rest | 1 / 28 | 0 / 27 |
| Group run naming invoice | 1 / 79 | 0 / 74 |

Every status had `wait == selection`, `complete: true`, no reported
`unconfirmedImports` and `code` equal to the exit code. At revision 1 the
candidate called invoice `current`, `pass`. It matched no test to `rates.mjs`.
The base selected invoice for both sources and reported its failure. The
first folder wait wrongly passed on **both** trees. That early answer is not
the regression. The pass that persists at rest and through a group request is.

Both group requests queued zero files. The store's `select count(*) from runs`
read 1, 3, 3 on base and 1, 1, 1 on candidate (seed, rest, group request).
After `squeal stop`, the same standalone Vitest command exited 1 on both:
`AssertionError: expected 2 to be 1 // Object.is equality`.

### Why the wait cannot correct the mark

Base logged `the one of tests/invoice.test.mjs is another here` and
`1 the same, 1 not`. Candidate logged `2 of 2 marked as made here`, then on
restart `0 made here in all; 2 of those taken over were made here before`.

- `src/runners/vitest/resolution-inputs.ts:101-107,231-233` collects subpaths
  and bare imports, not this relative directory entry. The old resolved file
  is outside `rates/`. Looking at nearby names and parents of that file in
  `rust/crates/squeal-engine/src/assembly/shared_walks/print.rs:541-572`
  does not cover the new `rates.mjs` beside `rates/`.
- In that directory `mod.rs:208-216,504-509` now accepts a matching print and
  local mark as `own` and calls `unconfirmed.know`. A previous local walk
  does not prove that the same target wins now. This is the change in
  `7ff8c09ece` that removes the base's correcting confirmation.
- 1425 checks the confirmation flag in `rust/crates/squeal-cli/src/status_wait/selection.rs:174-178`
  and `own_proof.rs:216-220`. It has no outstanding confirmation to wait for.
  1395 shared in `rust/crates/squeal-daemon/src/registration/drive/shared_look.rs:35-58,77-79`
  projects each call separately and rejects a moved shared view. Neither
  recovers an omitted resolver input. The probe does not establish which
  waits shared a comparison. No independent blocker attributed to either row.

### Repair and retest

Drop A or require runner confirmation on restart for walks whose relative
resolution inputs cannot be proved. Do not honor existing marks for those
walks. To permit reuse, record the directory manifest and higher-priority
candidate names, including absent files, at resolution. Retain the scene:
until confirmation no wait may call invoice current and passing. After it,
both sources must select invoice, invoice must fail and control must pass.

## Not tested here

Stopped at the first blocker. No wider restart matrix, hooks, remote, second
worktree, Vitest 3, macOS, rollback or repaired candidate. Full CI belongs to
the coordinator and was not verified here. No full suite or benchmark in this
review (process 6d).
