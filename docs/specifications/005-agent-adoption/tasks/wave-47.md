# Wave 47: configuration discovery

The human, 2026-12-13, task 6168deb7. Use /worker for your row. Test first. Leave board, spec, versions, bundles, Rust and the fixed Codex plugin alone. Record row notes and run affected checks, lint and typecheck. No build, push or full suite.

## 005-163: runtime skill repair

005 D6. Start at step 1 of `plugins/claude-code/skills/squeal/SKILL.md`. Own runtime skill text (Claude Code, Codex runtime, Pi, Antigravity), relevant setup skill bodies and skill tests only. Keep descriptions stable. Correct the blanket after-every-edit promise. Before a capability claim consult installed version, local policy reference, command help and effective checks. For a missing group inspect `config.problems` from `squeal setup --check --json`; distinguish disabled/manual/rejected from unsupported. Point to https://squeal.hearsay.tools/cookbook.md for examples only, never require network. Preserve harness-specific paths. Verify all copies.

## 005-164: checks correctness repair

019 D6, 032 D7/D13. Own `src/cli/checks*.ts`, focused CLI tests and additive `test/contracts/cli/` cases with `test/contracts/binary-gaps.ts` entries for 032-56. Start at checksCommand: use the existing policy diagnostics from one read. Keep read-only, exits, defaults and valid listings. Avoid claiming absence from empty accepted groups. Name rejected entries and why, with recovery, even amid valid siblings. Avoid printing raw config. Cover absent, empty, malformed and mixed, including invalid `at: "on-demand"`. Add rejected-only and mixed CLI parity cases; no Rust port here. Run touched tests on Node 22.19 too.

## 005-165: release drift test

005 D6. Own `.github/workflows/docs-drift.yml` and focused tests/helpers under `test/docs/`. Independent read-only `release: published` (Squeal tags) and `workflow_dispatch` workflow. Fetch `https://squeal.hearsay.tools/docs-contract.json` once (curl fail, bounded, identified), use local file via `SQUEAL_DOCS_CONTRACT` in targeted Vitest. No network in tests, no release gate, no src edits. Site supplies JSON `{schema:1,version:"0.1.807",repository:string[],host:string[],commands:string[],examples:[{source:string,kind:"repository"|"host"|"pools",config:object}]}`. Version informational, not patch equality. Compare exact leaf sets from actual loader shapes (e.g. Vitest spy on loadConfigFile, not just defaults), public help command families (exclude daemon, runner-host, codex-runtime; include `ci` and `pools` as families). Check examples via real policy, user and remote loaders in isolated fixtures; no command execution from data. Fail closed on bad contract. Pin negative cases offline, allow targeted local manifest run, record invocation. Coordinator owns site and will check live. Run focused tests on Node floor too.
