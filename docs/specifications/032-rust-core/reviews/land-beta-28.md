PASS 3f5d1d751b8ac7fd742a2ec4c8d7df5f01e1048d

Zero blockers. Merge-only review against its exact parents: main
`f5b3012ebf1b028fd4afc7a189ea2f7ab812c4c5` and beta.28
`af556b9485ee93ae496e3ee12ff1721b6189671e`. The shared base is beta.24
`9d303d6df54b0899d75b1fbf82169469d71f0d81`. The four underlying changes are
covered by their existing reviews; this report judges their integration only.

## Verification

Git inspection used `GIT_NO_REPLACE_OBJECTS=1`. The fetched candidate had the
supplied two parents, and review HEAD matched its exact SHA. Heavy checks ran
in the review's owned boat.dev sandbox. Before checks, a manifest compared all
**38,058 blobs and their executable/symlink modes** with the candidate's Git
objects. A synthetic Git repository supplied the sandbox's build-drift check.

| Command on the verified candidate | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | PASS; lockfile unchanged |
| `pnpm run lint` | PASS; 5,573 files, 3 warnings, 2 informational diagnostics, no fixes |
| `pnpm run typecheck` | PASS |
| `pnpm run check:board` | PASS; 162 files, 517 open and Triage rows |
| `pnpm run build` then `git diff --exit-code` | PASS; no tracked drift |
| Node 22.19.0: `pnpm exec vitest run test/version-sensitive.test.ts test/harness/antigravity/plugin-version.test.ts test/harness/codex/packaging/runtime-version.test.ts --maxWorkers=4` | PASS; 34 tests in 3 files |
| Final `git diff --exit-code` | PASS |

Install/build/lint/typecheck used Node 26.13.0 and pnpm 12.15.0. No full local
suite, benchmark, artificial load, live installation or private store was used.
No current Squeal affected-test proof was available for this review worktree;
the explicit focused version checks supply the relevant test evidence. Cargo
was not run: Rust contents equal the independently reviewed beta.28 exactly.
The sandbox is stopped. Commands and decoded output are retained with task
`0ee4f82a-2d86-4e62-99f1-edf992919f2f` as `landbeta28-verify.sh` and
`landbeta28-verify-decoded.txt`.

## Merge findings

- All **143 paths changed only on main** since the common base retain their
  main objects and modes. All **88 paths changed only on beta.28** retain
  their beta.28 objects and modes. No one-sided change was discarded.
- `rust/` and `src/` equal beta.28 exactly. `install.sh` equals beta.28 except
  its root `SQUEAL_VERSION`, correctly retained as main's `0.1.812`.
  `.github/workflows/` is identical to both parents. No beta implementation
  was lost and no unrelated main behavior was reverted.
- All committed `plugins/` contents, root `package.json` and `pnpm-lock.yaml`
  equal main. The plugin build reproduces those committed bytes. In particular,
  all three generated `cli/ps.mjs` files retain main's contents. Their difference
  from beta.28 is the existing `0.1.812` build guard in
  `src/core/runner-host/remote/providers/bootstrap/node.ts:65`, which omits
  `enableOnlyYarn` from frozen stable bundles. The other beta-to-merge bundle
  differences are the root version literal. They are expected build output,
  not dropped beta source changes.
- Root and ordinary plugin versions remain **0.1.812**. The fixed Codex
  adapter remains **1.0.4**; its stable runtime and the Antigravity stable pin
  remain **0.1.812**. Since the committed plugin trees equal main, this merge
  introduces no new stable bundle under an existing version.
- Main's executable beta pins advance from beta.24 to **beta.28**: native
  installer default, Codex/Antigravity native-beta exceptions, Rust update
  default and corresponding tests. The only `src/` delta from main is that
  Antigravity beta exception and its comments. Main's stable build behavior
  is preserved. `git grep -F '0.2.0-beta.24'` found no remaining match outside
  historical docs, benchmark material and eval results. No old executable
  beta.24 pin remains.
- Hub, marketplace, stable release configuration and workflows are unchanged.
  The merge itself publishes nothing and does not move latest or `v0`.

The independently reviewed beta candidates are all ancestors of this merge:

| Change | Existing PASS review | Candidate |
| --- | --- | --- |
| 032-553, beta.25 | `reviews/beta-25.md` | `a2dd53086e289dcda3c669acbec3c33131a4d059` |
| 032-554, beta.26 | `reviews/beta-26.md`, round 2 | `1a7ce227b1c1c9a9bf85b58f04375c61aab64aa7` |
| 032-552, beta.27 | `reviews/beta-27.md` | `707d116b100cec664e168bd7815ef63e47aa9cdc` |
| 032-547, beta.28 | `reviews/row-547.md` read at review commit `2ac7231fb3` | `af556b9485ee93ae496e3ee12ff1721b6189671e` |

No new proven, plausible or unverified merge defect, should-fix or nit was
established. The earlier reviews' limits are not erased by this merge review.

## Exact-commit CI

Read available results for **`3f5d1d751b8ac7fd742a2ec4c8d7df5f01e1048d`**.
No local full suite substituted for CI. At the final read there was no reported
failure to attribute to beta.28 or main; unfinished results remain unverified.

| Workflow | Run | Observed result |
| --- | --- | --- |
| CI | [51467422672](https://github.com/hearsay-tools/squeal/actions/runs/51467422672) | Running: Node 24, Node 26 and six Node 22 shards |
| Rust | [51467422802](https://github.com/hearsay-tools/squeal/actions/runs/51467422802) | Running: Linux x64, Linux arm64 and macOS |
| Rust parity | [51467422688](https://github.com/hearsay-tools/squeal/actions/runs/51467422688) | All six Linux jobs running |
| Rust release bundles | [51467422814](https://github.com/hearsay-tools/squeal/actions/runs/51467422814) | Linux x64/arm64 and macOS x64/arm64 running |
| Private material | [51467422598](https://github.com/hearsay-tools/squeal/actions/runs/51467422598) | PASS |

This PASS judges the merge; it does not certify passing Linux CI. Before
landing, the coordinator must publish beta.28 and obtain the required Linux
results for this exact merge, naming any failure and its comparison with the
parents. As directed, macOS failures do not block this landing and remain with
the nightly run. Publication, landing and any stable release remain outside
this review's actions.
