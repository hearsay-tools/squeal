# Wave 47 narrow re-review

## Verification

Reviewed `cand/005-47-discovery` at `45b5cb0836c8aee0a5b1957a1a4fab6369cb88e7` on 2026-12-13 (Europe/Warsaw). Exact repair range: `1a805ae7c8bcd084f1a9402ac9a818d3466ddcfb..45b5cb0836c8aee0a5b1957a1a4fab6369cb88e7`.

First read the prior review with `git show f48acc29798f6f568de1e27b91ad10690de0d054:docs/specifications/005-agent-adoption/reviews/wave-47.md`. That review-only commit is held until landing. This re-review covers its single blocker B1, the installer pin and matching manifests, the unchanged installer regression test, and standard verification. It does not reopen the settled Wave 47 implementation review. Inputs also include 005 D3 and its status amendments, process, vision, styleguide, board, reviewer skill and installed Squeal skill.

The verification table, affected reads, version comparison and targeted run below preceded this draft, with HEAD at the candidate and empty `git status --short`. `$SQ` denotes `~/.codex/plugins/data/squeal-hearsay/bin/squeal`, the installed 0.1.807 launcher; the candidate's source and bundles remain 0.1.808.

| Command | Actual result |
| --- | --- |
| `git rev-parse HEAD` | `45b5cb0836c8aee0a5b1957a1a4fab6369cb88e7`, matches the brief. |
| `git status --short` | Empty at start, after build, and after the targeted test run. |
| `pnpm install --frozen-lockfile` | Exit 0; lockfile up to date; 325 packages reused, none downloaded. pnpm 12.15.0. |
| `$SQ hold -- pnpm run lint` | Exit 0; `Checked 5377 files in 1944ms. No fixes applied. Found 3 warnings. Found 2 infos.` Diagnostics are in unchanged tests. |
| `$SQ hold -- pnpm run typecheck` | Exit 0; `tsrs --fast --noEmit`, no diagnostics. |
| `$SQ hold -- pnpm run build` | Exit 0; TypeScript build and all five plugin builds completed. No tracked drift. Hold cleanup reported a busy shared store after 10 seconds and deferred removal to the daemon; the command succeeded. Subsequent status reads worked. |
| `git diff --stat 1a805ae7c8bcd084f1a9402ac9a818d3466ddcfb 45b5cb0836c8aee0a5b1957a1a4fab6369cb88e7` | Only `install.sh`: one insertion, one deletion. |
| `git diff --check 1a805ae7c8bcd084f1a9402ac9a818d3466ddcfb 45b5cb0836c8aee0a5b1957a1a4fab6369cb88e7` | Exit 0; no output. |
| `$SQ checks` | Default tests run at edit. Typecheck, build and excluded `test/e2e/**` remain outside coverage. No excluded test is relevant to this constant-only repair. |

Local verification tools ran on Node 26.13.0 except the explicit floor run below.

### Affected checks and independent installer run

`$SQ status --wait 60000 install.sh test/cli/install-sh.test.ts` returned exit 3 at revision 2: 13 selected files, five current passes and eight unknown, waiting on the parent's run of their keys. Worktree counts: zero known failures, 234 of 2,866 files not current, all unknown. This broader selection is **unverified**, not a suite pass.

`$SQ status --wait 60000 test/cli/install-sh.test.ts` returned exit 0:

```text
Named test files at revision 2: no known failures; 1 test file, each with a current result, after 1.0 s.
```

The status header described revision 2 as dirty despite empty `git status --short`. Read the regression assertion's provenance with:

```sh
$SQ why "[isolated] test/cli/install-sh.test.ts > install.sh > names the release it belongs to, the root package's version"
```

It reported current PASS inherited from the parent, run `fac60826-19dc-4687-bbae-0f9ea76972c2`, revision 23, commit `1a805ae`, dirty. That is not independent clean-candidate evidence and is **unverified** under the reviewer rule. The original clean-candidate failure remains in its history.

Ran the installer test independently on the Node floor, outside the ordinary affected run's environment and with this checkout clean at the exact candidate:

```sh
$SQ hold -- env PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH \
  pnpm exec vitest run test/cli/install-sh.test.ts --maxWorkers=2
```

Exit 0, Node 22.19.0: `Test Files 1 passed (1); Tests 16 passed (16)`, duration 6.19 seconds. SQLite experimental warning only. Includes the existing version-equality assertion at `test/cli/install-sh.test.ts:220`. No test changes were needed.

### Version comparison

A read-only `node --input-type=module` probe extracted `^SQUEAL_VERSION=(.*)$` from `install.sh`, parsed each manifest with `JSON.parse(readFileSync(...))`, printed its version, and set exit code 1 on any mismatch. Exit 0:

| File | Version |
| --- | --- |
| `install.sh:45` | 0.1.808 |
| `package.json:3` | 0.1.808 |
| `plugins/claude-code/package.json:3` | 0.1.808 |
| `plugins/claude-code/.claude-plugin/plugin.json:3` | 0.1.808 |
| `plugins/codex-runtime/runtime.json:3` | 0.1.808 |
| `plugins/codex-runtime/.codex-plugin/plugin.json:3` | 0.1.808 |
| `plugins/pi/package.json:3` | 0.1.808 |
| `plugins/opencode/package.json:3` | 0.1.808 |
| `plugins/antigravity/plugin.json:3` | 0.1.808 |

The fixed Codex adapter remains 1.0.4, correctly separate from the runtime under 005 D3's amendment. No manifest changes occur in the repair range.

### CI and limits

`gh run view 49042016214 --json headSha,status,conclusion,url` returned the exact candidate SHA, `status: in_progress`, empty conclusion. [CI 49042016214](https://github.com/hearsay-tools/squeal/actions/runs/49042016214) is **pending/unverified**; the coordinator monitors it separately. The available job details showed successful Node 24 install, lint and typecheck steps, with test/build work still pending or running. This review does not claim a full-suite result.

No full suite, full-suite checkpoint, benchmark, workflow dispatch or push was run. The repair changes only a release constant, so it requires no benchmark comparison.

After drafting, `pnpm run check:private` exited 0: `2399 added lines in 84 files over 1bab4322a010210a2110a2d6d93369bbca98a92a, ok`; it warned that the empty `SQUEAL_PRIVATE_DENYLIST` skips that rule. The staged review alone also passed `git diff --cached --check`.

## Verdict

**PASS. Zero blockers, zero should-fix findings, zero nits. B1 resolved.**

## B1 disposition

**Resolved, proven.** `install.sh:45` now sets `SQUEAL_VERSION=0.1.808`, matching the package and runtime manifests. The one-line delta replaces only `0.1.807` with `0.1.808`. Thus the unchanged consumers at `install.sh:279` and `install.sh:288` now request `squeal--v0.1.808` for the Codex runtime and source archives. This restores 005 D3's installer "pinned to a release" contract for this candidate. The existing installer test passes independently on the clean repaired commit.

## What fits

- The repair exactly matches B1's requested fix and adds no installer logic or test change.
- Runtime manifest versions agree, and rebuilding reproduces committed plugin files without drift.
- The prior review's settled findings and next-wave contracts remain unchanged; this delta does not reopen them.

## Inputs for landing and the next wave

- Obtain the completed candidate CI result before landing under the landing-turn process. Before release, require passing full-suite CI for the exact release commit or the permitted tree-equivalent proof.
- If landing changes the runtime version, raise the installer pin with the manifests and recheck version equality. This PASS applies to `45b5cb0836c8aee0a5b1957a1a4fab6369cb88e7`.
- No B1 repair work remains. Carry forward the original review's 032-56 and documentation-contract inputs without expanding this re-review.
