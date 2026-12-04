# Wave 38: Execution pools rename (`pools.json`, `squeal pools`, `remote.allowed: false` with `local` pools)

Approved by the human on 2026-12-04 (task `12115aff`). Contract: `docs/specifications/026-tiered-and-cloud-execution/spec.md` Part 6 (D30) and amended D18.5.

Common rules for every worker:
- Do not edit `docs/board*`, `docs/specifications/026-tiered-and-cloud-execution/{spec,status}.md`, `package.json`, `install.sh`, `plugins/*/dist/`, or `~/.config/squeal/*`.
- Do not run `pnpm run build` (the coordinator builds bundles at integration).
- No test reads real `$HOME`, real `~/.ssh`, or live cloud credentials; never commit absolute home paths (`pnpm run check:private`).
- Do not run a full suite (`pnpm exec vitest run` with explicit touched test paths, plus `pnpm run lint` and `pnpm run typecheck`, plus `squeal status --wait 60000 <changed paths>` if Squeal is running; report any pending/unknown checks honestly).
- TDD: write/update tests first, verify failure where applicable, then implement.
- End your final message with any decisions the spec did not settle and every exported name you added or changed.

---

## W1: Row `026-102` (`pools.json` loader, `remote.allowed: false` honoring `local` pools, prune/summary wording)

- **Role:** Use `/worker`.
- **Shape:** slice.
- **Outcome:** `loadRemoteSettings` reads `~/.config/squeal/pools.json` first and falls back to `remote.json` (with a problem note when both exist), `remote.allowed: false` blocks only non-`local` pools while honoring `local`'s `maxLeases` and `whenFull` on stacks that have a `local` pool, and core prune/summary strings name `pools.json` and `squeal pools sleep` (while still parsing legacy `squeal remote sleep`).
- **Spec:** `docs/specifications/026-tiered-and-cloud-execution/spec.md` Part 6 (D30.1, D30.3) and D18.5.
- **Starting seam:** `src/core/runner-host/remote/settings.ts` (`POOLS_FILE`, `poolsSettingsPath`, `legacyRemoteSettingsPath`, `remoteSettingsPath`, `loadRemoteSettings`) and `src/core/runner-host/remote/daemon-lane.ts` (`createDaemonRemote`) + `pool-router.ts` (`untried`, `walkOnce`).
- **Owned files:**
  - `src/core/runner-host/remote/settings.ts`
  - `src/core/runner-host/remote/pools.ts`
  - `src/core/runner-host/remote/daemon-lane.ts`
  - `src/core/runner-host/remote/pool-router.ts`
  - `src/core/runner-host/remote/prune.ts`
  - `src/core/runner-host/remote/summary.ts`
  - `test/runner-host/remote/settings.test.ts`
  - `test/runner-host/remote/pools.test.ts`
  - `test/runner-host/remote/pool-router.test.ts`
  - `test/runner-host/remote/prune-pools.test.ts`
  - `test/runner-host/remote/daemon-disk-recovery.test.ts`
  - `test/e2e/spec-026-remote.test.ts`
  - `test/harness/user-dirs.test.ts`
- **Sibling-owned (leave alone):** `src/cli/*`, `test/cli/*`, `test/commit-side/*`, `plugins/*`, `test/harness/skill-*.test.ts`, `docs/*`.
- **Exact details:**
  1. `settings.ts`: export `POOLS_FILE = "pools.json"`, keep `REMOTE_FILE = "remote.json"`, export `poolsSettingsPath(env)` (`.../pools.json`), `legacyRemoteSettingsPath(env)` (`.../remote.json`), keep `remoteSettingsPath = poolsSettingsPath`. In `loadRemoteSettings(env)`: check `poolsPath` with `lstatSync` (missing only on `isMissing(error)`). If `poolsPath` is present, load it; if `legacyPath` is also present, append `"remote.json also exists and is ignored while pools.json is present"` to `problems`. If `poolsPath` is missing and `legacyPath` is present, load `legacyPath` with no extra problem. If neither exists, return empty settings with `path: poolsPath` and `problems: []`.
  2. `daemon-lane.ts`: when `!options.policy().remote.allowed`, if `legacy === null && stack.pools.some(isLocalPool)`, do not clear `REMOTE_POOL_TOPIC` and do not return `null`; if `stack.pools.some((p) => !isLocalPool(p))`, call `say(\`remote pools in ${target} not used: this repository's squeal.config.json forbids remote lanes (remote.allowed: false); only local pools apply\`)`; then return `createPoolRouter(...)`. For legacy entries or stacks without a `local` pool, keep existing `return null` and forbidden note.
  3. `pool-router.ts`: in `untried`, if `!isLocalPool(pool) && !options.policy().remote.allowed`, record `passes.pass(\`${name} forbidden (remote.allowed: false)\`, \`${name} forbidden (remote.allowed: false)\`)` and return `true`. In `walkOnce`, if no pool bound and `!options.policy().remote.allowed && !stack.pools.some(isLocalPool)`, bind `{ pool: null, remote: null, slot: null }` with `{ kind: "here" }` so a live flip to `remote.allowed: false` never deadlocks under `whenFull: "wait"`.
  4. `prune.ts`: update `orphaned` and `reattach` strings from `remote.json` to `pools.json`.
  5. `summary.ts`: change `FORCE_TEXT` to `"or at once after squeal pools sleep"`, and make `NEXT_CHECK` match both `or at once after squeal (?:pools|remote) sleep`.
  6. Keep `$XDG_STATE_HOME/squeal/remote-machines.json` untouched.
- **Done when:** All owned tests pass on Node 26 and Node 22.19 (`PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH pnpm exec vitest run ...`), covering `pools.json` primary, `remote.json` fallback, both-exist note, unreadable `pools.json` no-fallback, `maxLeasesOf` live read on both files, `remote.allowed: false` matrix (`["local"]`, `["local", "lan"]`, `["lan", "local"]`, `["lan"]`, live flip), prune messages, and `nextCheckOf` parsing both `pools` and `remote` sleep text; lint and typecheck pass.

---

## W2: Row `026-103` (`squeal pools` CLI, hidden deprecated `squeal remote` alias, and CLI wording)

- **Role:** Use `/worker`.
- **Shape:** slice.
- **Outcome:** `squeal pools list|sleep|prune` is the primary CLI command, `squeal remote ...` is a hidden deprecated alias (`HELP_OF.remote = "pools"`, stderr deprecation notice unless `--json`, matching `src/cli/reach.ts`), and CLI output strings name `pools.json` and `squeal pools`.
- **Spec:** `docs/specifications/026-tiered-and-cloud-execution/spec.md` Part 6 (D30.2).
- **Starting seam:** `src/cli/main.ts` (`HELP`, `COMMANDS`, `HELP_OF`), `src/cli/remote.ts`, `src/cli/remote-list.ts`, `src/cli/remote-outage-text.ts`. Compare with `src/cli/reach.ts` for the exact deprecation alias pattern.
- **Owned files:**
  - `src/cli/main.ts`
  - `src/cli/remote.ts`
  - `src/cli/remote-list.ts`
  - `src/cli/remote-outage-text.ts`
  - `test/cli/remote.test.ts`
  - `test/cli/remote-pools.test.ts`
  - `test/cli/remote-outage-retry.test.ts`
  - `test/cli/remote-refused-selection.test.ts`
  - `test/cli/commit-force-check.test.ts`
  - `test/commit-side/decide-listing.test.ts`
- **Sibling-owned (leave alone):** `src/core/runner-host/remote/*`, `test/runner-host/remote/*`, `test/e2e/*`, `plugins/*`, `docs/*`.
- **Exact details:**
  1. `src/cli/main.ts`: replace the three `squeal remote ...` entries in `HELP` with `squeal pools list [--json]`, `squeal pools sleep [<worktree>]`, and `squeal pools prune [--dry-run]`; register `pools: poolsCommand` and hidden `remote: remoteAliasCommand` in `COMMANDS`; set `HELP_OF = { reach: "impact", remote: "pools" }`. Keep `remote-tunnel` untouched.
  2. `src/cli/remote.ts`: export `REMOTE_DEPRECATED = "squeal remote is deprecated: use squeal pools, which gives the same answer.\n"`, `poolsCommand`, `remoteAliasCommand` (prints `REMOTE_DEPRECATED` to stderr unless `args.includes("--json")`, then calls `poolsCommand`), and keep `export const remoteCommand = poolsCommand` for direct callers. Update `USAGE` to `"usage: squeal pools list [--json] | sleep [<worktree>] | prune [--dry-run]\n"`, error prefixes to `squeal pools:` and `squeal pools sleep:`.
  3. `src/cli/remote-list.ts`: update header to `Pools and machines (${read.path}):\n`, empty line to `No pools or remote machines tracked (${read.path}).\n`, orphan pool line to `pool ${name}: orphaned, pools.json has no such pool\n`, expired slot hint to `` `squeal pools prune` ``, and removed-worktree tail to `` `squeal pools prune` ``. Keep `--json` payload shape (`path`, `machines`, `slots`, `pools`) unchanged.
  4. `src/cli/remote-outage-text.ts`: update `checkText` to print `` `${command} pools sleep` `` and `` `${command} pools sleep ${shellWord(worktree)}` ``.
  5. Note on tests: W1 updates `prune.ts` (`pools.json`) and `summary.ts` (`squeal pools sleep`) in parallel. In your worktree (branched before W1 lands), `test/cli/remote.test.ts` and `test/cli/remote-pools.test.ts` will see `prune.ts`'s current `remote.json` string on `reattach`/`orphaned` until integration; match `/(?:pools|remote)\.json/` only on those two `prune.ts` lines (`test/cli/remote.test.ts:539` and `test/cli/remote-pools.test.ts:251`) and the coordinator will tighten them to `pools.json` after integrating W1 + W2. Check `test/cli/commit-force-check.test.ts` too: it calls `nextCheckText` from `summary.ts` (W1), while `checkText` comes from `remote-outage-text.ts` (W2). Verify your CLI tests pass cleanly in your own worktree.
- **Done when:** All owned CLI tests pass (`squeal pools list|sleep|prune`, `squeal remote` deprecated alias text + `--json` quiet + `--help`, updated wording), lint and typecheck pass.

---

## W3: Row `026-104` (Docs and plugin skill policy reference updates)

- **Role:** Use `/worker`.
- **Shape:** slice.
- **Outcome:** All four identical plugin `policy.md` copies, Spec 029, Spec 021 D9, and the skill policy tests document `~/.config/squeal/pools.json` (with `remote.json` fallback), `squeal pools list|sleep|prune` (with `squeal remote` alias), and `remote.allowed: false` honoring `local` pools and their `maxLeases`.
- **Spec:** `docs/specifications/026-tiered-and-cloud-execution/spec.md` Part 6 (D30.4).
- **Starting seam:** `plugins/claude-code/skills/squeal/references/policy.md` (line 71 `remote.allowed` row and lines 86–265 `## Remote runs` through `### Proxmox VE`), mirrored identically to the other three plugin copies.
- **Owned files:**
  - `plugins/claude-code/skills/squeal/references/policy.md`
  - `plugins/antigravity/skills/squeal/references/policy.md`
  - `plugins/codex-runtime/skills/squeal/references/policy.md`
  - `plugins/pi/skills/squeal/references/policy.md`
  - `test/harness/skill-pools.test.ts`
  - `test/harness/skill-remote-defaults.test.ts`
  - `docs/specifications/029-proxmox-remote-provider/spec.md`
  - `docs/specifications/021-remote-store-and-execution/spec.md`
- **Sibling-owned / peer-owned (leave alone):**
  - Do NOT edit `policy.md` rows for `containers`, `observe.runtimeInputs`, `pytest`, `jest`, or the `## Coverage` section (peer coordinator `3ea875a0` Wave 41 owns those).
  - Leave `src/*`, `plugins/*/skills/setup/*`, `plugins/*/dist/*`, `docs/board*`, `docs/specifications/026-*` alone.
- **Exact details:**
  1. In `policy.md` (all 4 copies byte-identical):
     - Row `remote.allowed`: update `~/.config/squeal/remote.json` to `~/.config/squeal/pools.json` (or legacy `remote.json`), and note that `false` forbids remote pools and legacy remote lanes while still honoring a `local` pool and its `maxLeases` when a stack includes one.
     - Rename section heading `## Remote runs` -> `## Pools and remote runs` (keeping `### Pools: several machines tried in order`, `### Proxy`, `### Proxmox VE` underneath).
     - Explain `~/.config/squeal/pools.json` (under `$XDG_CONFIG_HOME` when set), with `~/.config/squeal/remote.json` read as fallback when `pools.json` is absent (and ignored with a note when both exist).
     - Update all `squeal remote list|sleep|prune` references to `squeal pools list|sleep|prune` (noting `squeal remote` remains a deprecated alias).
     - Update the `remote.allowed: false` sentence in `### Pools` to match D30.3 (blocks remote pools while honoring `local`'s `maxLeases` and `whenFull`; a stack with no `local` pool or a legacy entry runs locally uncapped).
     - Update `remote.json` in `### Proxy` to `pools.json`.
  2. Update `test/harness/skill-pools.test.ts` and `test/harness/skill-remote-defaults.test.ts` for the renamed `## Pools and remote runs` heading, `pools.json` (fallback `remote.json`), `squeal pools`, and the updated `remote.allowed: false` rule.
  3. Update `docs/specifications/029-proxmox-remote-provider/spec.md` (`pools.json` with `remote.json` fallback, `squeal pools list|sleep|prune` with `squeal remote` alias, `remote.allowed: false` blocking non-local pools).
  4. In `docs/specifications/021-remote-store-and-execution/spec.md` D9, add one short dated amendment cross-reference pointing to Spec 026 Part 6 D30 (`pools.json`, fallback `remote.json`).
  5. Writing style (`docs/styleguide.md`): short sentences, data over adjectives, no em-dashes, no absolute home paths.
- **Done when:** `pnpm exec vitest run test/harness/skill-pools.test.ts test/harness/skill-remote-defaults.test.ts test/harness/skill.test.ts test/runner-host/remote/policy.test.ts`, `pnpm run lint`, `pnpm run typecheck`, and `pnpm run check:private` all pass.
