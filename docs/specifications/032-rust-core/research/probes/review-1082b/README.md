# Probes of the second reviewer for row 032-1082

- `fixture.mjs`: a generated Vitest project (161 test files; 7 more for each fault case) and the
  drawn changes. 31 general ones, one kind of import each, and the fault cases (`fault: true`)
  that an earlier head got wrong. The general rounds never draw a fault case.
- `selftest.mjs <vitest[+vite]> <empty folder> [features]`: applies each change alone and runs
  plain Vitest twice: value 1 must pass, value 0 must fail in the feature's own test. Runs
  anywhere. Pass a few features at a time; one takes some seconds.
- `rounds.mjs <built> <vitest[+vite]> <mode> <seed> <rounds> <out>`: only on a GitHub runner.
  Mode `a`: another worktree with one to three changes takes walks over; its keys and inputs are
  compared with those of a clone of its own, its results with plain Vitest, then after a live
  change of another feature, then after an edit of the files that the first changes made relevant.
  Mode `b`: an edit, a SIGKILL, a branch switch, a tsconfig that is another one for a moment, a late
  file name or damaged stored walks. Mode `fault:<name>,...`: like `a` with these fault cases.
  Mode `live:<name>`: like `a`, and the live change is always this one.
  A round is `valid` on a head only where its log shows walks that were taken over.
- `sum.py <folder of downloaded artifacts> [-r]`: totals, with `-r` a line for each round.
- `walk.mts [cases]`: walks and settings of pairs of small projects, straight from the adapter.
  `H=<checkout with node_modules> NM=<its node_modules, absolute> node --import tsx walk.mts <cases>`.
- `mutate.py <checkout> <out> <name>...`: takes one part out and names the repository's tests that
  go red. Only on a GitHub runner. `none` first shows that the tests are green without a change.

All through `.github/workflows/rust-parity.yml` of this branch (never to be integrated):

    gh workflow run rust-parity.yml --ref <this branch> -f head=<commit> \
      -f plan='[{"label":"head","version":"5.0.3+8.4.0","mode":"a","seed":1,"count":15}]'

`label` is `head` or `base`; `build_run` takes the binaries of an earlier run; `mutations` is a JSON
list of texts with names. A round takes 20 to 45 seconds, and a job stops after `MINUTES` (8).

Traps: Vitest 4.1.10 with Vite 7.3.8 shares no walk, so use Vite 8 for heads. The base differs too
in `require` tests and after a live `env` change (notes 1 and 2 in `../../../reviews/row-1082.md`), so
compare a head with the base at the same seed. A `**/` glob is not in the generator: plain Vitest did not end with it.
