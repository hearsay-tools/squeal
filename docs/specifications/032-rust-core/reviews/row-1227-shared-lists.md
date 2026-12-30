# 032-1227: sharing import lists between worktrees

**Rule.** Refuse a list if a fresh walk here could follow different imports. The project settings, install, configuration, links and public files must agree, as must the bytes or absence of each path, nearby names, manifests and package lookups. A bare package name that could stand for a missing alias target is not proof of absence. A new source file can also displace a file with several script endings. With incomplete evidence, walk locally (`shared_walks/mod.rs:204-225`, `print.rs:83-101`, 032 D15).

**PASS f1720ce84258c574a6d055f3e557a10629d2ac62** against `d317669293c3e0690809a51297fe9cada6caa08b`. No blockers, one proven pre-existing defect, no nits. Stopped at the first wrong candidate list and notified the coordinator. The brief classifies a fault on both sides as a note.

## Verification

- The prepared review checkout started at `d9324486e7`, not the candidate. `git rev-parse origin/cez/60735288-shared-lists-1227 f1720ce842^` identified the candidate and base above. Used `GIT_NO_REPLACE_OBJECTS=1` and pinned both on Linux. No local builds or live store access.
- Run 52809622956: `git rev-parse HEAD` printed each pinned SHA in turn. `cargo test --locked -p squeal-engine --lib --no-run` with an appended test-only comparison helper, then each test binary with filter `shared_walks`: base `12 passed; 0 failed; 1 ignored`, candidate `15 passed; 0 failed; 1 ignored`. The ignored test was the helper. The probe driver failed before comparing because Vitest set `MODE=test`. Run 52810188714 could not find the binaries after test setup redirected the temporary directory.
- Run 52810493960, probe `02e6f9b110`, `pnpm exec vitest run test/probe/share.test.ts`: reused both binaries with matching digests. The reported cases completed. The independent cases stopped with `Error: wrong list viaworkspace`. The failing run is evidence, not a green check.

The probe created a Git checkout and a detached worktree at the same commit, with separate installations. A new Vitest adapter in each read the test files, closures and environments. With static inputs, the helper fed the first tree's closures to `keepable` and an in-memory `WalkStore`, then called `take` against the second tree and checked each taken list with `same` against its fresh walk. This tests the decision before background confirmation, not the timing of a status call.

## What fits

| Import | First walk to fresh second walk | Base | Candidate |
| --- | --- | --- | --- |
| `@/later` | bare `@` to `src/later.ts` | wrong list taken | not stored |
| `./d.js` | `d.js.jsx` to `d.ts` | wrong list taken | refused |
| `./b.js.jsx` | `b.js.jsx.js` to `b.js.tsx` | wrong list taken | refused |
| `./constant` | `constant.ts` unchanged | taken, correct | taken, correct |

- Not stored: `paths` with `tsconfigPaths` directly and through `extends`, and `customResolver` (no walk settings); object, array and regexp aliases (all three wrong on base); `#gone` via `imports`, conditional `exports`, a direct linked workspace subpath and `import.meta.glob`.
- Stored but refused: a new `index.js` ahead of `index.ts`, a new `main.js` selected by `package.json`, an alias switched by an environment variable, a new Git-ignored `src/gone.ts` (confirmed by `git check-ignore`), and either `Gone.ts` or `gone.ts` alongside `Gone.js.jsx`. Only the exact case changed resolution on Linux.

## Proven note: an alias into a linked workspace still loses a path

`rust/crates/squeal-engine/src/assembly/shared_walks/aliases.rs:59-60` skips every replacement containing `/node_modules/`. `src/runners/vitest/shared-walk.ts:236-237` supplies text but no target path for it. A package there can be a link back into the worktree.

In both trees, link `node_modules/viaworkspace` to `../packages/viaworkspace` with a manifest naming `viaworkspace`. Set `resolve.alias` to `{opt: import.meta.dirname + '/node_modules/viaworkspace'}`. Use `import('opt/gone').catch(() => 0)` in `case.test.ts`. Add `packages/viaworkspace/gone.ts` only in the second tree. Run 52810493960, snapshot paths omitted:

```text
viaworkspace case.test.ts base=W head=W
{"paths":["case.test.ts"],"bare":["vitest","opt"]}
-> {"paths":["case.test.ts","packages/viaworkspace/gone.ts"],"bare":["vitest"]}
```

Both took the first list. The lookup checks `opt`, not the linked package it denotes. The first key can therefore omit the new input. For the next repair, include such aliases in the existing veto unless their targets are proven to stay inside the installation. Add this pair alongside the direct linked-package control and require the second tree's first keys to match an unshared run.

## Not tested

The stop rule left the three random seeds, planted fault and repository-wide sharing counts unrun. No CLI false-pass reproduction, separate assembly integration run, stable comparison, full CI, lint, typecheck, bundle build, benchmark or non-Linux run. Local affected results at the prepared checkout cannot verify this SHA.
