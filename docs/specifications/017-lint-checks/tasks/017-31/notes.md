# 017-31 notes

Worker 2db8f932, 2026-12-03. Option P from `tasks/017-29/notes.md`, as spec D5's 2026-12-03 amendment states it. Code: `src/core/lint/pass/{session.ts,run.ts}`; tests: `test/lint/pass/grown.test.ts`.

## What changed

- `run.ts`: `seedOf` reads the cursor's inputs record (019-21) and hands its `files` to `session.ready` when the record's environment is the cursor's; else `null`.
- `session.ts`: `ready(..., recorded)`. Only when a provider opens (`#open` succeeded), `#seed` checks that no path changed since the cursor is a config or install path (`isConfigOf(tool)`, `isInstall`) and that every recorded `[path, blob]` matches the pass's blob (listing, or disk through `Unlisted.read`). Then the recorded paths less the declaration's config files go in `#seeded`, which `#extend` joins to every snapshot (as P3's held paths). An `instance` or `thread` refresh (before `#extend`) and a new open empty `#seeded`; nothing re-seeds then, so the refreshed provider finds its own closure and keys `config`.
- `#seeded` paths never enter `#readByLint`: `observe` adds only paths a report's closure gained, and seeded ones are already there. A report closure never "loses" a seeded path, since `#extend` joins it again.
- Held-byte checks (`disagreement` in `#look`, `spoiled` in `lint-part.ts`) are untouched.

## Tests (`grown.test.ts`)

- "after a restart at an unchanged revision keys nothing and lints nothing": replaces 017-29's "after a restart keys every check once more" (`["config"]` became `[]`; 0 lint calls; `readKeying` seq unchanged). Its validity half (online edit of `rules/two.json`, then `rules/one.json`) is kept with the same expectations: the edit refreshes at `thread`, drops the seed, keys `config`.
- "a source file edited while stopped lints alone as an edit": calls `[["src/f10.js"]]`, no full keying.
- "%s edited while stopped keys as config" (`rules/two.json`, `eslint.config.js`): one `config` keying, seq + 1, outcomes and `unheld` correct.
- Red before the fix: the first two failed (restart gave `["config"]`); the offline-edit cases already passed.

## Decisions the spec did not settle

1. The seed is checked against the changed paths since the cursor and the recorded blobs only; a changed `package.json` alone (not an install lockfile) does not block the seed. It moves no recorded blob unless it is a config input; `mayTurnOn` paths are not checked.
2. Seeding happens once per open; a `none` refresh keeps the seed, and an `instance` or `thread` refresh drops it before `#extend` (so dropped lazy inputs leave the key immediately).

## Cost (accepted in Option P)

An input a lint call once read stays in every key after a restart until an `instance` or `thread` refresh; its edit re-keys every check meanwhile. Conservative for validity.

## Type changes

`ProviderSession.ready` gets an optional fifth parameter `recorded: KeyInputs["files"] | null` (default `null`). No key format, `LINT_KEY` or `PROVIDER_VERSION` change.
