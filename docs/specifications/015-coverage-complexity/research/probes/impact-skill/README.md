# Probes for `impact-skill.md` (row 015-133)

Throwaway. Read only: every store these scripts open is a copy under `/tmp`, and `open-copy.ts` refuses any other path. Nothing here is product code.

Setup used on 2026-12-07 (15:00Z): `store.sqlite*` and `code.sqlite*` (with `-wal` and `-shm`) copied from `~/projects/squeal/.git/squeal/` and `~/projects/cezar/.git/squeal/` to `/tmp/is133/<repo>/squeal/`. The TypeScript probes import Squeal's own modules from this worktree's `src/` (commit `8a2a9def5`, 0.1.776) and run with the main checkout's `node_modules/.bin/tsx`; no install in this worktree. The worktree root passed in is a live worktree of that repository, read for bytes only (es-module-lexer, `hasBytes`); its id is sha256 of its real path, so the copied store answers as `squeal impact` would there.

- `open-copy.ts`: opens a copied store read only, as `status/open.ts` does, plus the code store through `codeSource`, inside one read transaction.
- `report.ts <copy> <root> <out.json> [named path]`: the product's `readSnapshot` and `buildReport` (the `squeal impact --json` answer, `v: 2`) with each phase timed and the one-minute load.
- `cut.ts <copy> <root> <out.json> [top N]`: single-path gateway claims (`gatewayEntries`) against multi-path counterfactual cuts. For each gateway it removes the import edges from the gateway to the next module on the chains of the pairs it groups (`edgeCut`), or all of the gateway's outgoing edges (`nodeCut`), in every test walk and setup walk, keeps every other route (other imports, setup, declared inputs, runtime reads, child loads), and sums the seconds the window's edits no longer re-run. `savedUncalled` and `savedNoRecord` split that by the newest coverage record of the test file at any key (coverage is off at current keys in both repositories). Also: every gateway of one path kind cut at once (`byKind`), the three best cuts together (`combined`), and Spearman's rho between claim and saving.
- `prim.mjs <copy> <worktree id> [from] [to]`: the cost floor of the same facts read with plain `node:sqlite` (keys, durations, walks, setup walks, edits, reach index, per-edit re-run seconds, one edge cut), without the product's per-pair classification. Approximate: no manual-group filter and no `hasBytes` filter, so cezar's totals differ; squeal's match the product within 0.05%.
- `profile-summary.mjs <cpuprofile>`: self time by function and file.

Outputs in `out/`: `cut-squeal.json`, `cut-cezar.json` (top 100 gateways each), `prim.jsonl` (5 runs per repository), `impact-*.txt` (first 40 lines of the product text), `profile-squeal.txt` (one `report.ts` run under `--cpu-prof`; it runs `analyze` three times, so read shares, not totals).

Worktrees read: squeal `~/projects/squeal/.ai/squawk/worktrees/282d7e4d-*` at `0330ac714`; cezar `~/projects/cezar/.ai/squawk/worktrees/27aa2cc4-*` at `59a5983f4`. Two earlier picks were removed by their owners mid-probe; their numbers are not used.

Clean up: `rm -rf /tmp/is133`.
