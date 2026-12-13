# 005-169: pools reference

Row 005-169, `tasks/wave-48.md`. Spec 005 D6, amended 2026-12-13.

## What landed

- `reference/pools.json`: 80 entries in the shared format. Order: top level, pools, pool keys in loader order, `diskCheck` children, `providerConfig` keys shared by every provider, then each provider in registry order (`ssh`, `command`, `agent37`, `proxmox`), then `repositories`.
- `test/docs/pools-inventory.ts`: finds the keys the validators accept, then compares them with the reference.
- `test/docs/pools-scopes.ts`: where in `pools.json` each set of keys is checked, and one valid base value for each.
- `test/docs/pools-reference.test.ts`: the real check, mutation cases and fail-closed cases. Offline. It reads no real `~/.config/squeal`, reaches no provider and runs no hook.

## Names

- Dynamic map keys: `pools.<name>` and `repositories.<key>`. Each gets its own entry that says it is a dynamic key, not a setting. The test requires both.
- Provider-specific paths: `pools.<ssh-pool>.providerConfig.<key>`, and the same with `<command-pool>`, `<agent37-pool>` and `<proxmox-pool>`. Names contain no whitespace, because 005-170's renderer rejects it (parent, 2026-12-13). The format check enforces that rule.
- `pools.<name>.providerConfig.node` and `.cache`: one entry each covers every provider. Such an entry is stale unless every provider accepts the key.
- Legacy repository entries take the remote pool keys. `pools.<name>.<key>` covers them, and so do `repositories.<key>.start` and `.listWhenDormant`. The test accepts either form. The `repositories.<key>` description states the rule.
- Aliases are described, not listed separately: `runner` for `runners`, `deleteUnusedHours` for `keepHours`, and `remote.json` for `pools.json`.

## How keys are found

The keys come from validators, not from a hand list. A context is one place in the file: the top level, a `local` pool, a pool of each provider, `diskCheck`, each provider's `providerConfig`, proxmox `tls`, a stacked entry and a legacy entry. For each context:

1. Candidates: every identifier-like word in `src/core/runner-host/remote/{settings,pools}.ts` and `providers/**`, plus every key the validator reads from a traced Proxy over its base value.
2. Accepted: the context's own validator (`poolsLeaf`, `stacksOf`, `laneOf`, `provider.validate`) passes the base with the key added as `undefined`, or with a sample from `PROBE_SAMPLES`.
3. Known but not accepted: the validator's problem differs from its problem for a sentinel key. Such a key must appear in the context's `refused` list (a pool refuses `start` and `listWhenDormant`). Otherwise the inventory throws and asks for a sample.
4. The top level reads the `Shape` that `loadRemoteSettings` passes to `loadConfigFile`, through a spy, the same way `docs-drift.test.ts` does.

Defaults: a default that parses as JSON must equal the value the loader fills in every context and base that lacks the key. Pool values are read after a stack fills them, both alone and beside a `local` pool. Some defaults vary by context, such as `environmentMode`, `planning`, `start` and `onSlowDisk`; those must be written in words. A default of `required` must be in a base, and the base must fail validation without it. Other word defaults are not checked.

## Shown on real source mutations (scratch copy, not committed)

Each mutation was applied in a copy of `3b29da7a2b`. In every case the real check failed and named the cause:

| Mutation | Line printed |
| --- | --- |
| `gpu` added to agent37 `KEYS` | missing `pools.<agent37-pool>.providerConfig.gpu` |
| `budgetMs` allowed in `diskCheck` | missing `pools.<name>.diskCheck.budgetMs` |
| `cpu` removed from proxmox `KEYS` | names `pools.<proxmox-pool>.providerConfig.cpu`, which no loader accepts |
| `weight` added to `STACK_KEYS` | missing `repositories.<key>.weight` |
| `maxHot` added to `ENTRY_KEYS` | missing `pools.<name>.maxHot` and `repositories.<key>.maxHot` |
| `LANE_DEFAULTS.keepHours` 8 to 12 | `pools.<name>.keepHours` has the default 8, but the loader fills 12 |
| `nimbus` provider registered | throws: provider "nimbus" has no base config in `test/docs/pools-scopes.ts` |

## Detection boundaries

- A key accepted only under a condition that no base meets is missed, along with any key whose name is never written as a literal word in the scanned files. Example: a new proxmox `tls` form with a key of its own. The `tls` bases cover the three current forms only. A fourth form needs a fourth base.
- A new nested object inside `providerConfig` (like `tls`) needs its own context. Until it has one, only its parent key is checked.
- A validator that accepts a key and never reads it still counts as accepting it. That is correct for documentation: the file takes the key.
- Word defaults (`none`, `required for ssh`, `the template's`) are not checked against the loader. Descriptions are not checked for meaning. That is the reviewer's job.
- Allowed values (such as `eu`, `us`, `ap-south`) are written in prose and not compared with the validators.
- The check does not run providers or hooks, read the user's file, or read secrets.
- Bases are the only hand-written values. A new provider kind fails closed until it has a base.
