# Spec 032, Wave 1 repair (review FAIL at 1b768ad5d1)

One repair worker on the candidate `cand/032w1` (`1b768ad5d1`), answering `reviews/wave-1.md` (review commit `15c4b18222`). Read that file first; it holds every reproduction.

Ownership: `rust/crates/**` and `rust/Cargo.lock`. Nothing outside `rust/`. Do not edit `test/contracts/**`, `rust/Cargo.toml` or any TypeScript.

## Repairs

1. **B1, ECMAScript number text.** One number formatter, in `squeal-json`, that gives `Number::prototype::toString` digits (shortest round-trip, ties resolved as ECMAScript does; Ryu/Grisu shortest output differs on 45 of ~200k finite values). Keep the `1e21` / `1e-7` thresholds and `-0` → `0`. Regressions: `1.00000762939453125` → `1.0000076293945312`, `1797000653556.03125` → `1797000653556.0312`, and a table of at least 2,000 values (random bit patterns plus edge values) whose expected text you generate once with real Node and commit under the crate's `tests/` as data, so the test needs no Node at run time.
2. **B2 and B3, JavaScript strings.** A string value in `squeal-json` that holds UTF-16 code units, lone surrogates included, in values and object keys (WTF-8 or `Vec<u16>`, your choice; say why). `parse` accepts `"\ud800"` as `JSON.parse` does; the writer re-emits an unmatched surrogate as `\ud800` (lowercase, as `JSON.stringify`). Convert to UTF-8 lossily only where Node does: hashing a JS string (`createHash().update(string)`) and binding it as SQLite TEXT. `squeal-keys` drops its private JSON encoder/parser (`json.rs`) and uses `squeal-json` (review N1, JSON half). The failure summary's 300-unit cap slices code units and keeps a lone half through `JSON.stringify`. Regressions: the store-error row with `\ud800` in an error message decodes; `resolved_config = {"argv":["\ud800"]}` gives TypeScript's descriptor (`argv` → `69119aac…035106`); the emoji cap case gives failure-text id `bd55461b…c2c8d`. Compute every expected value from the real TypeScript functions with `tsx` (Node 26 and Node 22.19 at `~/.nvm/versions/node/v22.19.0/bin`) and pin it.
3. **B4, terminal-colour stripping by Node version.** Node's `stripVTControlCharacters` pattern changed between 24.15 and 24.21. Make the pattern an explicit argument of the fingerprint and summary API (an enum: the Node 22.19–24.15 pattern, the Node ≥ 24.21 pattern), no default. Test both against the review's `A\x1b[38:2:1:2:3mB` case with values from real Node 22.19 and Node 26. Which pattern the Rust daemon uses is a later decision (it goes to the human before the daemon wave); write that in `squeal-keys/NOTES.md`.
4. **N2, N3.** `parse("-9223372036854775808")` must not panic. `Value::Int` cannot hold an integer outside ±(2^53−1): enforce it at construction, or write such a value through the Number formatter.
5. **B5 is not repaired (coordinator ruling).** TypeScript's `withStatusStore` read (`src/core/status/open.ts`) creates `-wal` and `-shm` on a clean WAL store exactly as the Rust read does (probe with node:sqlite, 2026-12-11), and D8 does not forbid it. Add tests only: a clean-WAL store (read works, database bytes unchanged) and an active-WAL store with an idle writer (a committed row not yet checkpointed into the database file is visible, an INSERT fails read-only, database and WAL bytes unchanged). Document the sidecar behaviour, and that `src/core/ps/work.ts` `openReadOnly` has a no-sidecar path (immutable when no WAL), in a comment on `read`.

Out of scope (Wave 2 briefs): one owner for worktree/clone id hashing (N1, ids half), default-feature trimming (N4).

## Done when

- `cargo fmt --check`, `cargo clippy -j 2 --locked --all-targets -- -D warnings`, `cargo test -j 2 --locked` clean from `rust/` (toolchain at `~/.cargo/bin`, run with `nice`).
- Still 102 vectors reproduced, 16 `corpusKey` pending; `rows.jsonl` round-trips byte for byte.
- Each regression above fails when its expected value changes by one character (show one per blocker), then passes again.
- One commit per blocker group (B1; B2+B3; B4; N2+N3; B5 tests), messages `fix(032-05)`/`fix(032-06)` naming the blocker.
