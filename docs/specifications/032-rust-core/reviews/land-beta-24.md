PASS 1a36516da7082760d981f9d3ff013b5325c67a44

Zero blockers. This is a merge-only review against main
`43fd35ee3faf16d35ea33446733e4402e2da377e` and published beta.24
`9d303d6df54b0899d75b1fbf82169469d71f0d81`, under process steps 5, 6 and 6d.
It does not repeat the beta.21–24 reviews.

## Verification

Git inspection used `GIT_NO_REPLACE_OBJECTS=1`. HEAD matched the requested SHA.
On that clean candidate, `pnpm install --frozen-lockfile`, `pnpm run lint`,
`pnpm run typecheck` and `pnpm run build` all exited 0.
Lint checked 5,577 files: three warnings, two informational diagnostics, no
errors or fixes. `git diff --exit-code` then passed: fresh bundles caused no
tracked drift. No full suite or benchmark ran locally.

Squeal had no daemon for this worktree; its stored results preceded this HEAD
and are not current verification. The following GitHub runs were read at the
exact candidate SHA; pending checks are unverified, not failures:

| Workflow | Run | Observed result |
| --- | --- | --- |
| CI | [51428787415](https://github.com/hearsay-tools/squeal/actions/runs/51428787415) | Running: Node 24, Node 26 and six Node 22 shards |
| Rust | [51428787516](https://github.com/hearsay-tools/squeal/actions/runs/51428787516) | Running: Linux x64, Linux arm64 and macOS |
| Rust parity | [51428787573](https://github.com/hearsay-tools/squeal/actions/runs/51428787573) | All six jobs running |
| Rust release bundles | [51428787317](https://github.com/hearsay-tools/squeal/actions/runs/51428787317) | Linux x64/arm64 and macOS arm64 passed; macOS x64 running |
| Private material | [51428787291](https://github.com/hearsay-tools/squeal/actions/runs/51428787291) | Passed |

## Merge findings

- `rust/` and `src/` equal beta.24 exactly. `install.sh` equals beta.24 except
  its root `SQUEAL_VERSION`, kept at main's `0.1.812`.
- Main's 53 commits since the shared beta.20 base are preserved. All 131 paths
  changed only on main retain their main contents, including its benchmark,
  documentation and benchmark-test work. Shared package and plugin paths also
  retain main's contents; the shared installer changes are the intended beta
  integration.
- Main keeps its package and plugin versions: `0.1.812`, with the fixed Codex
  adapter still `1.0.4`. All committed plugin trees are byte-identical to main
  and equal the fresh build. The existing guard at
  `src/core/runner-host/remote/providers/bootstrap/node.ts:65` deliberately lets
  esbuild omit `enableOnlyYarn` for `0.1.812`; its absence is correct.
- The only TypeScript source delta from main is
  `src/harness/antigravity/build.ts`: its explicit native-beta exception moves
  from beta.20 to beta.24. A stable `0.1.812` build behaves as before. There is
  no changed TypeScript runtime behaviour for stable users.
- Executable opt-in beta pins now name beta.24. No beta.20–23 pin remains
  outside docs and benchmark results. Remaining matches are historical prose
  or comments, plus beta.23 as an intentionally non-pinned test input in
  `test/harness/antigravity/plugin-version.test.ts`.
- The installer also retains beta.24's five-second SQLite checkpoint busy
  timeout inside `native()`. This affects explicit native upgrade/rollback,
  not the ordinary stable installation or runtime path. An ordinary stable
  user sees no changed behaviour from this merge.
- Hub, marketplace and release configuration are unchanged. This review made
  no external release changes; the commit does not publish or move latest.

The records branch contains PASS reviews for beta.21
`efe0ef9e9f931aea773595fa135e78a316e46a0b`, beta.22
`46d8bfd36108f9741d4b03d1c78d72132b6fc447`, beta.23
`1b19fdf0e9412ee2bce322924d6e61df0472dbba` and beta.24
`9d303d6df54b0899d75b1fbf82169469d71f0d81`; all are ancestors of this merge.
No additional should-fix or nit was established within the merge scope.

The merge passes review. Passing exact-commit CI remains required before
landing under step 6; this PASS does not substitute for those pending results
or authorize a stable release.
