# Wave 0 briefs (spec 032: scaffold, contracts and the binary hook)

Four rows on disjoint files, run in parallel. Standing worker model (`docs/board.md`): `--runner claude --model opus`, effort per row. Every worker reads `docs/vision.md`, `docs/styleguide.md`, `docs/specifications/032-rust-core/spec.md` (the D sections named) and the research file named, then uses `/worker`. Rust is at `~/.cargo/bin` (not on `PATH`); build with `-j 2` on this shared host. Do not run `pnpm run build` in the worktree. Affected checks: `squeal status --wait 60000 <changed-path>...`.

## Row 032-01: Cargo workspace and its CI job (effort medium)

- **Outcome:** `rust/` builds, lints and tests under a pinned toolchain in a `Rust` workflow, and the TypeScript side neither sees nor runs it.
- **Read:** spec D1, D2, D11; `research/toolchain-and-platform.md` 1, 5, 6.
- **Shape:** slice.
- **Starting seam:** `rust/Cargo.toml` (workspace, resolver 3, edition 2024, `[workspace.lints]` with `unsafe_code = "deny"`), `rust/rust-toolchain.toml` (channel `1.100.1`, components `clippy`, `rustfmt`), then `cargo new --lib` for `squeal-json`, `squeal-keys`, `squeal-store` and `--bin` for `squeal-cli` (binary name `squeal`, `main` exits 0). One trivial test per crate. No runtime dependency yet.
- **Owns:** `rust/**`, `.gitignore`, `.github/workflows/rust.yml`, `.github/workflows/ci.yml` (the two `paths` lists only). Leaves `test/**`, `src/**`, `package.json` alone.
- **Done when:** the board row's done-when; `actionlint` if available, else a note that the workflow ran on the candidate. Name the cache key and how long a cold and a cached job took once CI ran.

## Row 032-02: golden key vectors (effort high)

- **Outcome:** `test/contracts/keys/vectors.jsonl` pins every key and hash byte layout, generated from TypeScript and guarded by a drift test.
- **Read:** spec D3, D4; `research/frozen-store-and-keys.md` 2, 3 and its probe `probes/frozen-store-and-keys/golden-keys.mjs`.
- **Shape:** slice.
- **Starting seam:** `test/contracts/keys/generate.ts` exporting `generateKeyVectors(): string[]`, reusing `test/keys/validity/harness.ts` `key()` and the corpus `test/keys/validity/cases/key/*.ts`; `keys.test.ts` compares its output to the file. The file is written by `pnpm exec tsx test/contracts/keys/generate.ts --write`.
- **Owns:** `test/contracts/keys/**`; in `src/`, only adding `export` to `bodyHash` (`src/core/code/count/walk.ts`) and `storeFailureText` (`src/core/store/repos/results.ts`) or a pure wrapper beside each. Leaves `test/contracts/store/**`, `cli/**`, `binary-gaps.ts` to rows 032-03 and 032-04.
- **Done when:** the board row's done-when. Paths in vectors use `/home/user` or relative paths (`pnpm run check:private`).

## Row 032-03: store schema snapshot and typed row dump (effort high)

- **Outcome:** `test/contracts/store/schema.sql` and `rows.jsonl` pin what the three stores hold and how encoded columns decode.
- **Read:** spec D3, D5, D8; `research/frozen-store-and-keys.md` 1, 4 and `probes/frozen-store-and-keys/dump-schema.mjs`.
- **Shape:** slice.
- **Starting seam:** `test/contracts/store/generate.ts`: open fresh `store.sqlite`, `code.sqlite`, `lint.sqlite` in a temp common dir with `create: true`, call every lazy `ensure*` path listed in the research's table 1, dump `sqlite_schema` sorted by type and name plus the pragmas. Then a second function writes rows through the real repositories with a fixed clock and dumps them as typed JSON (integer and real apart, blobs hex, decoded forms beside encoded columns).
- **Owns:** `test/contracts/store/**`. No `src/` change; if a lazy table can only be made through an unexported path, stop and report it.
- **Done when:** the board row's done-when; generation is deterministic across two runs (no random ids or clock values left in the output).

## Row 032-04: `SQUEAL_BIN`, the test clock and the parity harness (effort medium)

- **Outcome:** any spawn site can run the CLI from a binary named by `SQUEAL_BIN`, and a parity harness compares TypeScript's in-process output with that binary's, byte for byte.
- **Read:** spec D6, D7; `research/wire-and-cli-contracts.md` 3, 4, 5; `test/kit/verdicts.ts`.
- **Shape:** slice.
- **Starting seam:** `test/helpers/squeal-bin.ts` `squealArgv(script: string): string[]`; replace the argv prefix in `test/daemon/helpers.ts` `spawnCli`, `test/e2e/harness.ts` `#runCli`, `test/e2e/at-commit-kit.ts` `squeal()`, `test/integration/wait-daemon.ts`. Then `SQUEAL_TEST_NOW_MS` where `src/cli/main.ts` builds `io.now` (failing test first). Then `test/contracts/cli/` with a case format and `cli.parity.test.ts`, skipped when `SQUEAL_BIN` is unset.
- **Owns:** the files named, `test/helpers/squeal-bin.ts`, `test/contracts/cli/**`, `test/contracts/binary-gaps.ts`. Leaves `test/contracts/keys/**` and `store/**` alone.
- **Done when:** the board row's done-when; the notes show the harness run with `SQUEAL_BIN` set to `node plugins/claude-code/dist/cli/squeal.mjs` through a small wrapper script.

## Coordinator, beside the wave

- Before dispatch: `~/.cargo/bin/rustup toolchain install 1.100.1 --component clippy rustfmt` on this host.
- After approval: the maintenance-mode wording in `docs/process.md` (spec D13), as the human approves it.
- After landing: tell coordinator `8cbd81f3` that row 025-58 regenerates `test/contracts/store/` in its own commit (spec D3).
