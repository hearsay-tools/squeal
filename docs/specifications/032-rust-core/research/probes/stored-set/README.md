# Stored sets that are not whole

A state that comes back takes its result from the store (032-655, 657). These scripts cut such a stored set and bring its state back. No result may then stand that a direct run does not give. Written for the review `../../../reviews/takeover-114.md`.

- `clean.py PRODUCT ROUNDS [one|several|all] [own|peer]`: the set is cut by stable's own clean-up code, its clock 8 days on. Five steps, in the file's head.
- `cut.py PRODUCT own|peer ROUNDS`: rows are removed by hand: the file's row, the first test, the middle one, the last one, two tests, all tests, all rows, the row of the run, or none.
- `rewrite.py ROUNDS NEW OLD`: `OLD` writes at a key for which `NEW` has a record, then `NEW` comes back; also stable's own commands on such a store. 0.1.812 shares no key with betas whose adapter versions are higher: use `ts` as `OLD`.
- `silent.py PRODUCT`: row 764. Are failures told in a worktree whose runs the clean-up has dropped?

Each prints one `RESULT` line and exits 1 if a result is wrong or a failure is not told. Read three numbers of `clean.py` together: `cut` must be 2 per round (else the case did not happen), `control_taken` 2 per round (else nothing is taken over at all, and the test says nothing), `wrong` 0.

`WORK` names a folder with this content. Use a sandbox, not a shared machine.

- `node/<version>/`: Node, 26.13.0 or what `NODEV` says.
- `pk/<product>/`: the plugin folder of a build, with `bin/squeal`. `PRODUCT` is its name.
- `src/stable/plugins/claude-code/`: the plugin folder of the stable, for `PRODUCT` = `stable`.
- `src/ts/`: a checkout, the plugin folder of its TypeScript daemon for `PRODUCT` = `ts`, with its dependencies installed, and `prune-probe.ts` copied into its `src/`.
- `tpl/`: `package.json`, `package-lock.json` and `node_modules` with Vitest.

    WORK=~/work python3 clean.py head 3
