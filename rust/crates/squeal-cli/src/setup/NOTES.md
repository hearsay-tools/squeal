# Native init and setup (032-336)

`init::run` and `setup::run` are the two entry points. `args::choices` handles
shared flags, `plan::read` produces schema 1 in `squeal-json` insertion order,
`format::text` renders it, and `questions::answer` takes only the answers not
already supplied. No terminal and no `--yes` means no apply. `--yes` never
rewords a gate or consents to containers. `--allow-container` is a separate
operation. `flow::apply` preflights choices, initializes each selected harness,
and applies gates before blocks so line numbers still refer to the old file.

## Wave 11a-3

Wire `flow::warmup(root, io)` to the live warm-up implementation. It runs only
when selected, after Codex trust and runtime preparation and before the diff.
Print the slow candidates and ignored reads here and return the actual warm-up
exit code (0/1/3). `flow::run` already preserves a previous failure. For now
this step explicitly reports a skip and returns 0. No validation result is
invented, and `--no-warmup` never reaches this step.

## Discovery and checks

- `listing` prefers a read-only store, then Vitest's list, then static globs.
  `projects` handles node:test and pytest. `jest` projects a bounded Node
  child's answer into the plan: `jest.cjs` uses the project's own `jest-config`
  and `jest-util`, not a copy of Jest or the TypeScript CLI. No tests are run
  to make the plan. As in TypeScript, listing may evaluate project configs.
- `candidates` and `outputs` recognize slow tests and bound exclusion proposals
  by build-output evidence. `config` normalizes choice globs against the test
  universe (not included as a separate field in the JSON). `gates` recognizes
  allowed instructions, preserving other mentions, and `block` groups aliases.
- `tests/setup/choices.rs` compares plan and check bytes against `plan.json.txt`,
  produced by the TypeScript CLI on the test's `vitest()` fixture with only
  the root replaced. This covers the setup commands directly, separately
  from the general `test/contracts/cli/` suite. All CLI fixtures redirect HOME,
  harness homes and XDG directories under a temporary directory. The Codex
  server fixture is a local stub, not a connection to a user session.

## D15 differences and bounds

- See `../init/codex/NOTES.md` for local runtime selection, missing network
  update, Node floor, server shutdown and system diagnostics. No live daemon
  work here yet (see above).
- Writes use adjacent temporary files and rename, preserving permissions but
  not inode identity. Refuse escaping block symlinks and symlinked Claude
  settings or config writes. A later invalid block fails the entire preflight
  rather than writing earlier blocks. I/O and malformed JSON diagnostics use
  Rust's error descriptions, not Node's.
- Static config, gate prose and build-script detection are recognizers, not
  parsers for arbitrary JavaScript or shell. The Rust regex and glob engines
  differ from ECMAScript on edge cases. Probe failure can change plan facts:
  the Jest reader needs `node` on PATH and resolvable package manifests, runs
  serially and reports a missing child response separately from an empty
  listing. Keep the tests with fixtures when extending these recognizers.
