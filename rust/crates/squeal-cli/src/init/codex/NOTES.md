# Codex launcher, trust and runtime (row 032-336)

Ports `src/cli/codex/{launcher,hash,trust,runtime}.ts`, `src/cli/setup/codex-runtime.ts` and
the read and selection parts of `src/harness/codex/adapter/**`.

## Seams

- `mod.rs`: the entry points `init` and `setup` call: `launcher`, `trust`, `read_trust`,
  `runtime`, `prepare`, `installed`.
- `hash.rs`: Codex 0.160.1's trust hash, pinned in unit tests to the `hooks/list` Codex recorded
  in spec 002's `q3-trust.txt`.
- `launcher.rs`: `--print-launcher-config`. The fixed plugin is found from the executable
  upward (a native binary at `<plugin>/bin/squeal`, or `plugins/codex` of a checkout), then in
  Codex's plugin cache.
- `app_server.rs`, `trust.rs`: the `codex app-server` conversation (`hooks/list`, then
  `config/batchWrite`). Codex writes its own config. Squeal opens nothing under `CODEX_HOME`.
- `manifest.rs`, `store.rs`, `publish.rs`: `runtime.json` checks, readiness, seed retention and
  monotonic selection. Selection takes the adapter's own lock, a SQLite `BEGIN EXCLUSIVE` on
  `<data>/runtime/current.json.sqlite`, with busy timeout 0.
- `runtime.rs`: setup's `codexRuntime` fact and `prepare`.

## D15 differences

1. **No runtime update.** TypeScript `prepareCodexRuntime` downloads the latest release when no
   local runtime (current or seed) is complete (`runUpdate`, `src/harness/codex/runtime-update`,
   `runtime-release`). The native `prepare` does not download. It exits 1 with
   `squeal setup: no complete Codex runtime here (<why>); this native build does not download one:
   run squeal codex-runtime update --plugin-root <root>, or reinstall the plugin (codex plugin add
   squeal@hearsay)`. This is a gap, not wording: the action differs. The `command` field of the
   fact still names `squeal codex-runtime ensure|update`, which this binary does not answer yet.
   The selection itself (ensure: current or seed, seed retention, `current.json`) matches
   TypeScript.
2. **The Node version.** TypeScript checks a runtime's `nodeFloor` against its own
   `process.versions.node`. The native binary has no Node, so it runs `node --version` once on
   `PATH`: the Node the plugin's hooks run (`node ...` in `hooks.json`). Without a `node` on PATH,
   every runtime reads `unsupported-node` with `...; no node is on PATH.` instead of `this hook
   runs Node <v>.`.
3. **Closing the app-server.** TypeScript ends stdin, sends SIGTERM, then SIGKILL after 1 s. The
   native one ends stdin, waits up to 1 s, then SIGKILL (no `unsafe` signal call). Codex exits on
   end of input, so no trust is lost either way.
4. **Prose of system errors.** Node's `ENOENT: no such file or directory, open '<path>'` and its
   `JSON.parse` messages read as Rust's I/O and `squeal_json` errors in `cannot build the
   launcher config: <reason>` and `Squeal cannot write its runtime store under <data>: <reason>`.
   The path, the step and the remedy are unchanged.
5. **Exit description.** `codex app-server exited (<signal>)` names SIGHUP, SIGINT, SIGQUIT,
   SIGABRT, SIGKILL, SIGSEGV, SIGPIPE and SIGTERM by name and any other signal as `signal <n>`;
   Node names every signal.

## Tests

- Unit: `hash.rs` (Codex's recorded hashes), `launcher.rs`, `paths.rs`, `manifest.rs`,
  `app_server.rs`, `store_tests.rs` (real trees in a temporary data directory: seed retention,
  monotonic selection, the Node floor, a changed byte, a non-canonical `runtime.json`, a held
  selection lock).
- Integration: `tests/setup/codex.rs`. The launcher runs from a copy of the binary in a
  fixed-plugin layout or with a fake plugin cache. Trust talks to a fake `codex app-server`
  (Python) first on `PATH`. Real Codex is never started. If `TMPDIR` sits inside a checkout that
  has `plugins/codex/seed`, the launcher's fallback test finds that plugin first.
