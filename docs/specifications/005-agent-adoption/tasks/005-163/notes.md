# 005-163: runtime skill repair, notes

Worker notes, 2026-12-13, on parent HEAD ef65bf5a82 (Wave 47).

## What changed

- Runtime squeal skill (Claude Code, Codex runtime, Pi, Antigravity; the fixed Codex plugin untouched): the intro no longer says Squeal runs tests after every edit; each check runs at the moment `squeal checks` shows. Step 1 checks the installed Squeal (`squeal --version`, `references/policy.md`, `squeal <command> --help`, `squeal checks`) before a capability is ruled out, reads `config.problems` from `squeal setup --check --json` for a missing group, says a rejected entry, a key turned off or a `"manual"` group is configuration and not a missing feature, and points at the cookbook as optional examples. Step 1's moment list moved to the intro.
- Setup skill (Claude Code, Codex runtime, Antigravity): installed help before a suite is called unsupported, the cookbook optional, and what a `config.problems` entry names.
- Policy reference, Host config (coordinator request mid-row): rows for `capacity.hostSlots`, `capacity.projects`, `capacity.backgroundShare` beside the existing two, what a slot is, when an edit applies, and `$XDG_CONFIG_HOME` only when absolute. Checked against `src/core/daemon/user-config.ts` and `src/core/capacity/background.ts`; `test/harness/skill-host-config.test.ts` reads the loader's keys and defaults.

## Decisions the brief left open

- Budgets raised by the measured excess: squeal skill 7,950 to 8,500 (body 8,478), setup skill 5,000 to 5,250 (body 5,220). Trimming 530 characters of pinned text was riskier than the raise.
- The pointer test in `skill.test.ts` now compares the set of referenced files, since step 1 names `references/policy.md` a second time.

## For the integrator

- `plugins/codex-runtime/runtime.json` holds a sha256 per runtime file and is written by the release build, which this row did not run. Until then `test/harness/codex/packaging/runtime.test.ts` and `test/harness/codex/runtime-release/limits.test.ts` fail with `runtime file skills/setup/SKILL.md does not match its sha256`. Earlier skill-text rows (c9b7ef5260, 0983e70a58) left it the same way.
