# 005-171 notes: setup and pools guidance alignment

Repairs from `research/agent-entry-routes.md`: 2 (remote-pool consent), 3 (one trust default) and the Agent37 line of 7.

## Changes

- Setup skill (three identical copies: claude-code, antigravity, codex-runtime):
  - step 2 asks Codex hook trust as its own question when Codex is chosen and the plan's `codexTrust.state` is not `trusted`. The CLI re-reads trust at apply time, after the harness install, and `--yes` answers its trust question `true` (`src/cli/setup/questions.ts`). So `untrusted` at plan time is not the only case that leads to trust.
  - step 3 passes `--no-trust` unless the user expressly approved trust. `squeal setup` has no `--trust` flag: approval means leaving `--no-trust` out.
  - step 3 edits an existing `squeal.config.json` in place and keeps the keys it did not discuss. It used to say "creating or replacing it".
  - step 1 points at `../squeal/references/catalog.md` for every option. The file arrives with 005-170 and the coordinator's generation. Until then the pointer is dangling.
  - 005-163 diagnostics kept and pinned: installed `--version`/`--help`, `config.problems`.
  - Budget raised from 5,250 to 5,550 by the measured excess (5,234 to 5,527 characters).
- `policy.md` (four identical copies): "Ask before you configure remote runs" under "Pools and remote runs". It says what is sent (tracked plus non-ignored untracked files), what runs (install scripts, tests, `remote.setup`) and what is created (Agent37 instance billing, Proxmox clone). The Agent37 provider row now says the instance is shared in turn by a repository's worktrees (spec 026 D16, `agent37/index.ts`). The billing text comes from `agent37/machine.ts` `release`: sleep stops compute, and `worktree-removed` or `unused` deletes the instance.

## Detection boundaries

- The tests pin the wording. They cannot prove that an agent obeys it. A cold trial with isolated agents (research, open questions) is still unrun.
- The catalog pointer is checked as text only. No test checks that the sibling file exists until 005-170 lands.

## Left for the coordinator

- `plugins/codex-runtime/runtime.json` holds the sha256 of `skills/setup/SKILL.md` and `skills/squeal/references/policy.md`. `test/harness/codex/packaging/runtime.test.ts` ("its manifest as the build writes it") and `test/harness/codex/runtime-release/limits.test.ts` fail until `pnpm run build` regenerates it. Bundles were out of this row's scope.
- `plugins/codex/` (frozen) not touched.
