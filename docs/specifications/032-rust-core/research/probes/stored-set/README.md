# Stored sets that are not whole

A state that comes back takes its result from the store (032-655, 657). These scripts cut such a stored set and bring its state back. No result may then stand that a direct run does not give. Written for the review `../../../reviews/takeover-114.md`.

- `clean.py PRODUCT ROUNDS [one|several|all] [own|peer]`: the set is cut by stable's own clean-up code, its clock 8 days on. Five steps, in the file's head.
- `cut.py PRODUCT own|peer ROUNDS`: rows are removed by hand: the file's row, the first test, the middle one, the last one, two tests, all tests, all rows, the row of the run, or none.
- `rewrite.py ROUNDS NEW OLD`: `OLD` writes at a key for which `NEW` has a record, then `NEW` comes back; also stable's own commands on such a store. 0.1.812 shares no key with betas whose adapter versions are higher: use `ts` as `OLD`.
- `silent.py PRODUCT [drop|keep]`: row 764. Is each failure and each fix told once in a worktree whose runs the clean-up has dropped, in an old and in a new session, and does no file stay stale? `keep` is the control: the runs stay.
- `gone.py PRODUCT during|together|again|idle ROUNDS`: row 764 in other moments. The clean-up falls into a run, takes the runs of two worktrees at once, or comes again and again. Is a result wrong, does a file stay stale, does a file run without end?
- `twice.py PRODUCT 1|2 ROUNDS`: two clean-ups at one state, with one or two other worktrees. Exits 1 on c9e1dd0650: the files stay stale after the second.
- `imports.py PRODUCT SEED STEPS`: row 719. Another clone runs 10 states and exports each; here two worktrees go through states while the exports come in, amid clean-ups, forced runs and restarts.
- `leftover.py PRODUCT ROUNDS`: row 719. A test fails at a key that an import calls a pass. Does a remainder of the import then count as a pass?
- `cutexport.py EXPORTER IMPORTER clean-up|hand|whole [beside]`: row 719. An export from a store that lost the failure of a set. Exits 1 with `ts` as the exporter and c6aa7710af. Read `cut to` first: if it shows the whole set, the clean-up cut nothing and the run says nothing.

Each prints one `RESULT` line and exits 1 if a result is wrong or a failure is not told. Read three numbers of `clean.py` together: `cut` must be 2 per round (else the case did not happen), `control_taken` 2 per round (else nothing is taken over at all, and the test says nothing), `wrong` 0.

`WORK` names a folder with this content. Use a sandbox, not a shared machine.

- `node/<version>/`: Node, 26.13.0 or what `NODEV` says.
- `pk/<product>/`: the plugin folder of a build, with `bin/squeal`. `PRODUCT` is its name.
- `src/stable/plugins/claude-code/`: the plugin folder of the stable, for `PRODUCT` = `stable`.
- `src/ts/`: a checkout, the plugin folder of its TypeScript daemon for `PRODUCT` = `ts`, with its dependencies installed, and `prune-probe.ts` copied into its `src/`.
- `tpl/`: `package.json`, `package-lock.json` and `node_modules` with Vitest.

    WORK=~/work python3 clean.py head 3
