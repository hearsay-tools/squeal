# Stored sets that are not whole

A state that comes back takes its result from the store (032-655, 657). These scripts cut such a stored set and bring its state back. No result may then stand that a direct run does not give. Written for the review `../../../reviews/takeover-114.md`.

- `clean.py PRODUCT ROUNDS`: the set is cut by stable's own clean-up code, its clock 8 days on. Five steps, in the file's head.
- `cut.py PRODUCT own|peer ROUNDS`: one row is removed by hand: the file's row, the first test, the middle one, the last one, the row of the run, or none.

Each prints one `RESULT` line and exits 1 if a result is wrong. Read three numbers of `clean.py` together: `cut` must be 2 per round (else the case did not happen), `control_taken` 2 per round (else nothing is taken over at all, and the test says nothing), `wrong` 0.

`WORK` names a folder with this content. Use a sandbox, not a shared machine.

- `node/<version>/`: Node, 26.13.0 or what `NODEV` says.
- `pk/<product>/`: the plugin folder of a build, with `bin/squeal`. `PRODUCT` is its name.
- `src/stable/plugins/claude-code/`: the plugin folder of the stable, for `PRODUCT` = `stable`.
- `src/ts/`: a checkout with its dependencies installed, and `prune-probe.ts` copied into its `src/`.
- `tpl/`: `package.json`, `package-lock.json` and `node_modules` with Vitest.

    WORK=~/work python3 clean.py head 3
