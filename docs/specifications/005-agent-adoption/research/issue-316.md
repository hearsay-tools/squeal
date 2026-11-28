# Issue #316: installer version synchronization

Recommend the proposed bounded fix under **005 D3**: synchronize the installer's version from the root package during the plugin build, include `install.sh` in both CI drift commands, and make the version guard reject a head-commit mismatch. Related contracts: 002 D5/D7–D8 and 010 D5/D10. This report supplies evidence, not approval to implement.

## Scope and environment

Examined 2026-11-28 at commit `3a0af24505ecdd2e6c1f68cf5dbe7c5672561eee`, package Squeal **0.1.668**, Node **v26.13.0**. The installed CLI is **0.1.668**. Current `install.sh` already says `SQUEAL_VERSION=0.1.668`; this checkout has no version mismatch until a fixture raises the root version.

Read-only intake commands and actual output:

```text
$ git rev-parse HEAD
3a0af24505ecdd2e6c1f68cf5dbe7c5672561eee
$ cat /proc/loadavg
4.10 2.06 1.97 8/1448 895153
$ getconf _NPROCESSORS_ONLN
16
$ node --version
v26.13.0
$ ~/.codex/plugins/data/squeal-hearsay/bin/squeal --version
squeal: this command runs squeal 0.1.668; plugins: Claude Code 0.1.668, Codex 0.1.668 and Antigravity 0.1.665. Run squeal update to bring the plugins to one version.
0.1.668
$ cat /proc/loadavg
3.63 2.16 2.01 3/1612 899417
```

Both one-minute readings were below 16 CPUs. Only source reads and a tiny fixture ran here; no full build, suite, package install, live installer, or boat.dev sandbox was needed. The Antigravity version notice is incidental; no installation changed.

## Answers

Every finding below examines 0.1.668 at the commit above.

| Question | Finding and tag |
| --- | --- |
| Does the plugin build synchronize the installer after a root version change? | **Read in source code; verified by experiment for the shared helper only.** `buildPlugin` calls `writePluginVersions`, `copyPluginTrees`, then `buildDist`. The JSON-manifest writer never reads `install.sh`. The five build entry points in `package.json` contain no installer synchronization. With esbuild stubbed, the real helper writes a fixture manifest to 0.1.669 and leaves the installer at 0.1.668. |
| Does the version guard reject the mismatch? | **Verified by experiment.** The unchanged script accepts fixture commits that raise the root to 0.1.669 and change a Claude Code bundle while leaving the installer at 0.1.668. It exits 0. **Read in source code:** it checks bundle/root and fixed-Codex-adapter raises, never installer equality. |
| Does CI's build drift check include the installer? | **Verified by experiment.** Both workflow commands exit 0 for a fixture whose only dirty tracked path is `install.sh`; a direct installer diff exits 1. **Read in source code:** neither path list includes it. |
| Is there already any automated mismatch detection? | **Read in source code.** `test/cli/install-sh.test.ts:215` already asserts that the installer version equals root `package.json`. **Inferred:** full-suite CI should fail on a checked-in mismatch through that assertion. This is not evidence that all CI accepts stale installers. The test was not executed in this research task. |
| Why does a stale version matter? | **Read in source code.** `install.sh:279` uses it for the Codex runtime tag; `:288` downloads its versioned archive; `:306` and `:351` choose Pi/OpenCode installation directories. **Inferred:** a stale release installer can select older runtime/package artifacts. No network installation was attempted. |

## Minimal reproduction

Exact command (repository root), exit **0**, tool-reported wall time **0.126 seconds**:

```sh
node --disable-warning=ExperimentalWarning --input-type=module < docs/specifications/005-agent-adoption/research/probes/issue-316/probe.txt
```

Actual output:

```jsonl
{"probe":"buildPlugin with esbuild stub","root":"0.1.669","manifest":"0.1.669","installer":"0.1.668","mismatch":true}
{"probe":"actual version checker","status":0,"stdout":"version bump: 0.1.668 -> 0.1.669, ok\nadapter version: none -> none, ok","stderr":"","root":"0.1.669","installer":"0.1.668"}
{"probe":"CI drift command 1","command":"git diff --exit-code -- plugins/claude-code/dist plugins/pi/dist plugins/opencode/dist plugins/antigravity/dist plugins/codex-runtime plugins/codex plugins/*/bin","status":0,"stdout":"","stderr":""}
{"probe":"CI drift command 2","command":"git diff --exit-code -- plugins/claude-code/dist plugins/pi/dist plugins/opencode/dist plugins/antigravity/dist plugins/codex-runtime plugins/codex plugins/*/bin","status":0,"stdout":"","stderr":""}
{"probe":"installer drift control","status":1,"dirtyPaths":"install.sh"}
```

**Partial reproduction:** the probe executes a source-derived shared build helper with esbuild replaced by a no-op and empty grammar placeholders; it does not invoke `pnpm run build:plugin`, build all five harnesses, or establish end-to-end installation behavior. The version-check script and CI diff commands run unchanged against a tiny local Git fixture. Its temporary Git commits do not touch this checkout. The source inspection plus helper result establishes the missing synchronization mechanism without a heavy host build.

## Recommendation and limits

The existing equality test detects a forgotten manual bump; the build should perform that synchronization itself. Preserve that test and add focused coverage in `test/harness/version-bump.test.ts` for a stale installer at the head commit. A later implementation should verify build synchronization behavior and both workflow drift paths. No product change or test-suite pass is claimed here. Whether a particular published release actually shipped a stale installer was not determined; this task examined the mechanism, not historical release assets.

Sources: [issue #316](https://github.com/hearsay-tools/squeal/issues/316) (scope supplied in the brief), `package.json`, `src/harness/build.ts` (`rootVersion`, `writePluginVersions`, `buildPlugin`), `src/harness/{claude-code,codex,pi,opencode,antigravity}/build.ts`, `scripts/check-version-bump.ts`, `.github/workflows/ci.yml:121` and `:166`, `install.sh`, `test/cli/install-sh.test.ts:215`, `test/harness/version-bump.test.ts`, and [probe README](probes/issue-316/README.md).

## Coordinator intake: fit and duplicates

Passes the vision decision filter as release provenance and trustworthy validation maintenance across harnesses. Owner: 005 D3; related 002 D5/D7–D8 and 010 D5/D10. This issue has `agent-readiness`, not `friction`; no agent-session origin is inferred from the latter label.

On fetched `origin/main`, board searches for `#316`, `gh-316`, `SQUEAL_VERSION`, installer synchronization symptoms and named files found no same-symptom row. Row 005-76 shares `src/harness/build.ts` but unifies launcher sources; completed 024-04 shares version/CI wiring for Antigravity. Neither covers automatic installer version synchronization. Open issue searches for `install.sh`, `build:plugin`, version and installer, including the `triaged` label, found no duplicate. #297 concerns private marketplace access; #325 overlaps release-time mismatch validation and release automation, not build-time synchronization. Record that overlap when scoping either change. All existing holds stand; this triage authorizes no implementation.
