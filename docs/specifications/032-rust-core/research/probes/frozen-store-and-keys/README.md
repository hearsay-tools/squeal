# Throwaway probes for research topic frozen-store-and-keys

Throwaway. Not product code, not tests. Kept only as evidence for `../../frozen-store-and-keys.md`. None writes to a store.

- `dump-schema.mjs <db>...`: opens SQLite files with `node:sqlite` `readOnly: true` and prints pragmas, `sqlite_schema` and `meta` rows.
- `ro-concurrency.mjs <store.sqlite> [n] [gapMs]`: short read-only transactions on a live store while TS daemons write; prints latency, busy errors, distinct `data_version` values, and the error a write attempt gets.
- `ts-loader.mjs`: a resolve hook that maps `./x.js` to `./x.ts`, so Node 26's type stripping loads the key modules without a build.
- `golden-keys.mjs <repo root>` (run with `node --import ./ts-loader.mjs`): the real `environmentHash`, `checkKey` and `blobHash` against an independent re-implementation of the byte layout, plus sort-order and `\s` edge cases.
- `stat-ms.mjs <dir>`: checks Node's `mtimeMs`/`ctimeMs` against `sec*1000 + nsec/1e6`.
