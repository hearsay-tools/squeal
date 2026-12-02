# Probes for `../../closure-cache-heap.md` (throwaway)

Throwaway scripts, kept as the record of how the numbers in `../../closure-cache-heap.md` were made. Everything here ran only on one boat.dev sandbox (`/home/user` is the sandbox's home), never on a development host: the scripts start and stop daemons, create worktrees and commit in the probe's repository copy.

They add only a driver to `../daemon-alloc/` (its `patch2.mjs`, `denv2.sh`, `life2.sh`, `collect2.sh`, `gc-phases.mjs`, `table.mjs`, `snap.mjs`, `snap-summary.mjs`, unchanged), `../daemon-busy/denv.sh` and `../watcher-cpu/setup.sh` and `running.mjs`, all pushed to the sandbox's `/home/user/probe` beside the files here.

## Inputs (pushed to `/home/user/in`)

- `repo.tgz`: `git archive squeal--v0.1.735`, the replay's repository, the same as `../daemon-alloc/`'s, so the three edits select the same test files.
- `plugin-rel.tgz`: `git archive squeal--v0.1.737 plugins/claude-code`, the release.
- `plugin-cand.tgz`: `git archive d93bbe9768 plugins/claude-code`, the first candidate `cand/0.1.739`. Its `dist/cli/squeal.mjs` differs from the release's only in the version string and `CompositeGate`'s `closures.set(id, withoutImports(closure))`.
- `plugin-cand2.tgz`: `git archive 8b7b4aa636 plugins/claude-code`, the candidate rebuilt after its review repair (adds `test_file_closure_paths`). Pushed while the first pair ran.

## Scripts

- `boot3.sh <step>...`: `setup.sh` (Node 26.13.0, the repository as one commit, `pnpm install`), both plugins unpacked to `/home/user/plugin-rel` and `/home/user/plugin-cand` with `patch2.mjs squeal.mjs gc` in each (the `gc` layer only observes: `DGC` and `DMEM` lines on the daemon's stderr), the seed (the release daemon of the main checkout runs `squeal run --all --wait` once), then `chain3.sh <step>...`. Detached from one `boat ssh` call.
- `chain3.sh <step>...`: one short life (`SHORT=1 life2.sh <id> gc <port> <none|snap>`) per step `<id>:<rel|cand>:<port>:<prof>`, each after copying that build's plugin to `/home/user/plugin`, so the CLI that asks `status --wait` and the daemon are one version. After each life it stops leftover daemons and removes the worktree; at the end `collect2.sh`, `table.mjs` into `table.tsv`, and for each `snap` life `snap-summary.mjs` of both snapshots and `--who imports` and `--who sha1` of the end one. Everything small ends in `/home/user/p/sum.tgz`.
- `after3.sh <step>...`: the change of plan at 13:40Z. Waits until `chain3.sh` starts its second pair, stops it and that life, unpacks and patches `plugin-cand2`, then runs `chain4.sh <step>...` (steps name `cand2`). So only pair a1 ran against `d93bbe9768`; `boot3.sh`'s other steps (a2 to a4, s5) never ran.
- `chain4.sh <step>...`: `chain3.sh` plus `cpaths.mjs` before and after each life (`cpaths.txt`); snapshot summaries of this chain's lives only.
- `cpaths.mjs <store>`: read-only, whether `test_file_closure_paths` exists, its rows and value bytes.
- `snap-who.mjs <snapshot> --who <property>`: `../daemon-alloc/snap-summary.mjs` whose `--who` folds array indices and object ids out of the retainer chains and prints the total, so the counts add up per chain. Run on the sandbox after the chain, on both end snapshots.

## `out/`

`table.tsv` (`table.mjs` over every life), `gc/<id>.json` (`gc-phases.mjs --json` per life), `snap/` (`snap-summary.mjs` outputs of the two snapshot lives, and `who-folded.txt` from `snap-who.mjs`), `cpaths/<id>.txt`, `seed-phases.jsonl`. No raw logs, stores or snapshots.
