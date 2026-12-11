# Golden policy cases (spec 032, row 032-11)

`cases.jsonl` holds what TypeScript's policy loader gives for fixed `squeal.config.json` files. `rust/crates/squeal-policy` must reproduce every `output` (`tests/contract.rs`). `policy.test.ts` regenerates the cases and fails on any difference. After a deliberate change, rewrite the file and make `squeal-policy` follow:

```sh
pnpm exec tsx test/contracts/policy/generate.ts --write
```

Each line is `{"kind","name","input","output"}`. `input.file` is what stands at `<root>/squeal.config.json`: `text` (written as UTF-8), `bytes` (hex), `missing`, `directory`, `unreadable` (mode 000) or `loop` (a symlink to itself). `input.files` are other files at the root; `null` is a directory. Every path the outputs hold is written from the root as `<root>`. The cases are in `cases-keys.ts` (each scalar key: valid, wrong type, out of range), `cases-lists.ts` (project lists, check groups, containers, runtime files, commands, and the settlement across keys) and `cases-files.ts` (file states, `JSON.parse` failures, `ignoredConfig`, `vitestExcluded`).

## Kinds and the sections they pin

| Kind | Output | TypeScript |
|---|---|---|
| `defaults` | the whole policy of a root with no file | `loadPolicy` (`src/core/daemon/policy.ts`) over `DEFAULT_POLICY` (`src/core/types/policy.ts`) |
| `load` | `changed`: the settled policy's top-level keys whose JSON differs from the `defaults` line, in the policy's order; `problems`, `unparsed`, `unknownKeys`; and the status section `configProblems` | `loadPolicy` (`config-file.ts`, `policy-*.ts`, `policy-checks-settle.ts`, `policy-containers.ts`), `configProblemsOf` (`src/core/status/config-problems.ts`) |
| `ignoredConfig` | the status section `ignoredConfig`, with `input.daemon` the live daemon's version (`null`: none) and `input.own` this runtime's | `ignoredConfigOf` (`src/core/status/ignored-config.ts`) |
| `vitestExcluded` | the status sections `vitestExcluded` and `vitestExcludedFiles` | `vitestExcluded` (`src/core/status/snapshot.ts`, exported for this generator), `vitestDetected` (`src/core/daemon/runner.ts`) |

## What a reader needs to know

- The policy is JSON in `DEFAULT_POLICY`'s key order. A key the defaults lack (`watcher`, `daemon.maxCommitDaemons`, `daemon.set`) comes after the others, as JavaScript's spread and assignment order it.
- A `squeal.config.json` directory is a missing file, not an unreadable one: `isMissing` counts `EISDIR` (and `ENOTDIR`) with `ENOENT`.
- `could not be read: ...` is `String(error)` of Node's error: `Error: <CODE>: <libuv message>, open '<path>'`. The cases pin `EACCES` and `ELOOP`. The mode-000 case needs a user that is not root; the generator and the Rust test stop when the file stays readable.
- `not valid JSON (...)` holds V8's `JSON.parse` message: position, line and column count UTF-16 code units, and `\r\n`, `\r` and `\n` each end a line. Node 22.19.0 and 26.13.0 give the same messages: `policy.test.ts` passes on both, and two seeded fuzz runs of 20,008 and 30,008 mutated texts gave byte-identical messages on both Node versions and in Rust (`squeal-policy/src/v8_json.rs`, 2026-12-11).
- A message can hold a lone surrogate (an unexpected token cut out of a pair, an escaped key), written `\udXXX` in the JSON.
- Globs: a glob that compiles to a regular expression `new RegExp(source, "s")` refuses (a character class range out of order, compared by code unit) is a problem quoting that source.
- `"__proto__"`: a key `JSON.parse` makes is an own property, so an unknown top-level `__proto__` is one unknown key. Assigned into a fresh object (`containers.__proto__`, `requires.commands.__proto__`), it sets the prototype instead: no own property, so the target is not declared.

## Left out, or left to row 032-08

- Nesting deeper than 1,000 arrays and objects: `squeal_json::parse` refuses it and Rust reports its own message, where `JSON.parse` reads the file (spec 032, review wave 1-r2 R2-N2).
- `pytest[].slots` with a key `__proto__`, `__defineGetter__` or `__defineSetter__`: TypeScript's `slots` calls `SLOT_FIELDS[k]` and throws a `TypeError` out of `loadPolicy` (checked on Node 26.13.0); Rust reports the value as a wrong `slots`. Any other key matches.
- An errno outside the table in `squeal-policy/src/file.rs` reads `Unknown system error -<n>`, which may differ from Node's text for that errno.
- POSIX paths only, as `node:path` reads them on Linux and macOS.
- `own` and `daemon`: row 032-08 wires this binary's version and the live daemon's (`liveDaemonVersion`, from row 032-12's presence), and `withConfigProblems`'s unavailable-status path (`ignoredConfigOf(root, null)`).
- Not ported: the loader's per-process caches (row 025-18; no effect on one read), `daemonExits` (`squeal ps`, Wave 3), and the text renderings `configProblemsLine`, `ignoredConfigLines`, `describeProblems`.
