# Spec 026 Wave 24.5: repair of review 0.1.676 (row `026-59`, issue #330)

## W1: row `026-59`. Shape: **repair**. Use /worker. Harder row.

**Outcome.** Candidate 0.1.676 passes re-review. B1, B2 and B3 of `reviews/0.1.676.md` are fixed, and S1 too.

**Read.** `reviews/0.1.676.md` in full (each blocker names its reproduction and its fix), `tasks/wave-24.md`, spec 026 D15.3–D15.5.

**Fixes, in this order, one commit each, every one with its regression test first (red on the candidate):**
- **B1** `machine-share.ts`: a failed removal must never leave a delete obligation that outlives this share's lease. Lead: before a retained `unremoved` machine is deleted or forgotten (`exitLeased`), require this worktree's registry claim on it (D15.3); a later owner's record survives. If fencing costs more than it saves, replace only a machine this share holds the lease for, and say which you chose.
- **B2** `lane.ts` `down`/`report`: a disk refusal becomes eligible at its own `recheckAt`, independent of the connection backoff. Genuine connection failures keep the backoff. Test six consecutive refusals at and just before each 5-minute boundary.
- **B3** `remote-outage-text.ts`: carry the target worktree into the force-check text. For a commit daemon (proof, `status --at`), print `squeal remote sleep <shell-quoted worktree>`.
- **S1** `retry-unlisted.ts`: pass the outage to `recoveryText`.

**Rules and ownership:** as in `wave-24.md` W1, plus `src/cli/retry-unlisted.ts`, `src/cli/proof-green.ts`, `src/cli/status-at-unlisted.ts`. Keep `selection.unknown` and its reason strings unchanged (peer row 011-443 builds on them). Do not edit `docs/` or `plugins/*/dist`, and do not run `pnpm run build`.

**Done when:** the reviewer's reproductions pass as tests. Then lint, typecheck, the touched tests on Node 22.19, and one `squeal status` read (report anything pending as pending). List any changes to `named-listing.ts`, `named-path-lines.ts` or `named-print.ts`.
