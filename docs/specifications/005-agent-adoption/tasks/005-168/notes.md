# 005-168: repository and host settings reference

`reference/repository.json` (135 settings of `squeal.config.json`) and `reference/host.json` (6 settings of the user-level `config.json`) hold every setting the two loaders take, nested entries included. Each entry has a name, a one-line description and a default, in display order. `test/docs/settings-reference.test.ts` compares the files with the loaders in ordinary offline CI. A failure names each missing, stale or wrong entry and the file to edit.

## How the settings are found

Nothing restates the list of settings.

1. The fixed keys come from the loader's `Shape`, read from its own `loadConfigFile` call as 005-165 does (`leafPaths`, here `shapeLeaves`).
2. Some leaves check a list or a map of entries: `checks`, `nodeTest`, `pytest`, `jest`, `runtimeFiles`, `containers`, `requires.commands` and `capacity.projects`. The test calls each leaf with recording proxies, and every key the leaf reads becomes a setting. Every leaf gets six probes: an object, a list of objects, and maps of an object or a list, keyed `probe` and `/probe`. Every key found is probed again the same way, until no new key appears. That reaches `checks[].limits.deferUnderLoad.maxDeferMs`, `nodeTest[].prepare.command` and `requires.commands.<glob>[].version`.
3. `test/docs/settings-plans.ts` holds only probe inputs:
   - seeds, entries each leaf accepts, for validators that stop at the first missing required key;
   - the placeholder of each map's dynamic key (`containers.<name>`, `capacity.projects.<path>`, `requires.commands.<glob>`);
   - one typed list, described below.

A dynamic map key is never a setting. Its placeholder appears only in the names of its entries' keys. A map of plain values, such as `env`, is one setting.

## Defaults

- A fixed key's default is its value when the loader reads an empty file. The host file is loaded as on a 4-CPU and a 64-CPU machine; a value that differs between them, `capacity.hostSlots`, must be words.
- A nested key's default is what the leaf keeps of a seed without that key. When the leaf rejects that seed, the entry must start with `required`. When the leaf leaves the key unset, the entry must be words, not JSON.
- A default in JSON must equal the loader's value. So `"lookup-only"` is checked, while `none` or `automatic` only claims that the loader applies no fixed value.

## Fail-closed checks

The discovery reports a problem, not a shorter list, when:

- a seed is rejected, for example when a key becomes required;
- a nested entry with keys never got a value the loader accepts, so keys behind a required key could be missed (add a seed);
- a key is read below a map with no placeholder;
- a leaf throws on a probe;
- a path runs deeper than 8 segments;
- a typed key is not accepted with any simple value, or the leaf accepts an unknown key.

`settings-discovery.test.ts` pins each of these against the real `checks`, `containers` and `pytest` leaves. It also pins the file-format errors: not an array, unknown key, multi-line text, a repeated name, Markdown in a name or default, and a table, link, HTML or heading in a description.

A real mutation was checked on 2026-12-13 and reverted:
- adding `user` to `policy-containers.ts`'s fields reported `missing "containers.<name>.user"`;
- removing `jest`'s `warmMemoryLimitMb` reported it stale;
- changing `DEFAULT_POLICY.runner.tierSize` to 5 reported the default.

## Detection limits

- `pytest[].slots` looks keys up in its own table (`SLOT_FIELDS`), which a proxy does not see. Its keys come from `SLOT_KEYS` in `settings-plans.ts`; the compiler holds that list to `keyof SlotPolicy`, and the table `satisfies` the same type. A key added to `SlotPolicy` fails `pnpm run typecheck`, not the test.
- A key the validator checks but never reads by name is not found: for example one handled only after `Object.keys` with a hand list and never read by name. Today every entry validator reads its keys by name, except `slots`.
- A nested default that depends on other settings, for example `checks[].limits.deferUnderLoad.maxDeferMs` falling back to `slow.maxDeferMs`, is checked only as "not one fixed value". The description carries the rule.
- Descriptions are not checked against behaviour; they were written from the loaders, `src/core/types/policy*.ts` and `check-groups.ts`, seeded by the site's configuration page (web `3f75319`). The site gave `stop.waitMs` a 1500 ms cap; the only such cap found in source is OpenCode's `STOP_WAIT_CAP_MS`, so the description leaves it out until someone confirms it for each harness.
- `~/.config/squeal/containers.json`, the container consent file written by `squeal setup --allow-container`, and `pools.json` (005-169) are not covered here.

## Updating

When the test reports a missing or stale name, edit the named file: add an entry or remove one. When it reports a default, copy the loader's value as JSON, or words when the loader leaves the key unset. When it reports a seed or placeholder problem, edit `settings-plans.ts`.
