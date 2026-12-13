# Wave 7: delivery reliability

PASS `6e535a510a9711640e8932d9636de8118bae31ee`.

Independent final review, 2026-12-13. Exact range:
`0b1cf286b105e23a4dd9e2f439d97d083a80b2c6..6e535a510a9711640e8932d9636de8118bae31ee`,
candidate `cand/010-delivery`. Zero blockers, zero should-fix findings, zero nits.
Scope: 010 D14, Wave 7's tools and fixtures, process 5 to 6c, and 032 D15.
The 011-304 product repair is outside this candidate and this verdict.

## Verification

Commands ran with Git replacements disabled. Node 26.13.0, pnpm 12.15.0.
`squeal` below means the session's supplied absolute launcher.

| Command | Actual result |
| --- | --- |
| `git rev-parse HEAD` | `6e535a510a9711640e8932d9636de8118bae31ee` |
| `git status --short` before and after generation/probes | Empty |
| `pnpm install --frozen-lockfile` | Exit 0; 325 packages reused, none downloaded |
| `pnpm run lint` | Exit 0; 5,387 files; 3 warnings and 2 infos in unchanged files |
| `pnpm run typecheck` | Exit 0 |
| `squeal hold -- pnpm run build` | Exit 0; no tracked drift |
| `pnpm run check:version 0b1cf286b105e23a4dd9e2f439d97d083a80b2c6 HEAD` | Exit 0; root `0.1.809 -> 0.1.809, ok`; adapter `1.0.4 -> 1.0.4, ok` |
| `pnpm run check:board` | Exit 0; `board: 161 files, 337 open and Triage rows, ok` |
| `pnpm run check:private` | Exit 0 on the candidate range; private denylist skipped because its environment setting is empty |
| `git diff --check 0b1cf286b105e23a4dd9e2f439d97d083a80b2c6..6e535a510a9711640e8932d9636de8118bae31ee` | Exit 0 |

The first affected wait expired while Squeal was starting and had not listed
tests. It was not a pass. A subsequent command, after dependency installation
and discovery, returned exit 0:

```sh
squeal status --wait 60000 scripts/landing-queue.ts scripts/prepare-release.ts scripts/prepare-version.ts scripts/package-codex-runtime.ts scripts/check-version-bump.ts test/ci-shard.test.ts test/daemon/commit-cap.test.ts test/runner-host/remote/providers/agent37-git-sync.test.ts
```

```text
Named test files at revision 10: no known failures; 11 test files, each with a current result, after 2.7 s.
Worktree: known failures 0; not current: 2 of 2871 test files (2 unknown).
```

Those 11 include `test/harness/codex/packaging/release.test.ts`, both harness
version guards, and the changed Git-sync and commit-cap tests. Full JSON status
showed the results were inherited by matching inputs. The two unknown baseline
files were `test/checkout/left-under.test.ts` and `test/version-sensitive.test.ts`;
neither was queued under the lookup-only baseline. This is affected evidence,
not an independently executed full suite.

While listing remained unavailable, I ran the concrete tool and isolation
checks through `squeal exec`, on its configured remote, with two workers:

```sh
squeal exec -- pnpm exec vitest run test/landing-queue.test.ts test/harness/prepare-release.test.ts test/harness/prepare-version.test.ts test/harness/version-bump.test.ts test/harness/codex/package-runtime.test.ts test/ci-shard.test.ts test/unit-isolation.test.ts --maxWorkers=2
```

```text
Test Files  6 passed (6)
     Tests  85 passed (85)
  Duration  15.34s
```

The `package-runtime.test.ts` filter names no file; no coverage is claimed for
it. The six other files ran. Packaging coverage also has the current affected
result above. No local full suite or full-suite checkpoint was requested.

### Independent probes

Throwaway scripts and repositories were outside the project. They were removed
after verification. No real landing queue, tag, remote ref or publication changed.

- **Verified by experiment:** six sessions concurrently joined one scratch
  queue from two linked worktrees. All six survived with unique tickets.
  Every tail `check` failed. Withdrawing a middle ticket and rejoining put its
  fresh ticket sixth. Explicit recovery using the old ticket failed. Draining
  the recorded order required each head's owner/ticket/SHA and left an empty
  queue. The identical probe passed under Node 26.13.0 and Node 22.19.0.
- **Verified by experiment:** prepared the actual candidate's three assets in
  fresh scratch, verified them again against the full candidate SHA, then
  independently decoded the complete runtime artifact with expected version
  `0.1.809`. Replacing the descriptor's commit claim with zeros made verification
  fail and left the tampered bytes unchanged. The clean preparation printed:

```text
Verified local assets for squeal--v0.1.809 from 6e535a510a9711640e8932d9636de8118bae31ee (SHA-256):
54340f748fbae499a48f909862f532a2c9242979a6dcbf03fe27ae35ba1cfb77  install.sh
99534cad597e679688ef05988f950a351ef6452de8fa58e5b56b22c98712cfe0  squeal-codex-runtime.json.gz
3de6f34eb60039e2da2ebb72cc41db04de112139dcead7950ca34cf82fd0e7e5  squeal-codex-runtime.json
```

These are probe outputs, not release assets or authorization to reuse this
version for a different bundle. Gzip comparison used the same Node/zlib build.

### CI and performance evidence

Read independently with `gh run list --commit <candidate> --json ...` and
`gh run view <id> --json status,conclusion,jobs` on 2026-12-13:

- [CI 49095571546](https://github.com/hearsay-tools/squeal/actions/runs/49095571546):
  **pending/unverified** at report time. All six Node 22 shards and Node 24/26
  jobs were still in progress. No successful full-suite claim.
- [Rust parity 49095571561](https://github.com/hearsay-tools/squeal/actions/runs/49095571561):
  completed, success, at this exact SHA.
- [Private material 49095571539](https://github.com/hearsay-tools/squeal/actions/runs/49095571539):
  completed, success, at this exact SHA.

No product performance path changes here: no store, daemon, scheduler, hook or
runtime-delivery source/bundle diff. The parent confirmed no product benchmark
applies. Wave 160 owns 011-304's repair and its planned `@quick` comparison.
The boat stress measurements in the row research files are historical supporting
evidence at their named inputs, not repetitions at this exact candidate. I did
not rerun those stress campaigns or the hook timing survey.

The report-only `pnpm exec biome check docs/specifications/010-ci-cost/reviews/wave-7.md`
returned no-files-processed (exit 1): Markdown is excluded by this repository
configuration. It is not a Markdown validation pass.

## Blockers

None. No proven break of this wave's contract.

## Should-fix and nits

None.

## What fits

- **Proven by source and targeted tests, 010 D14:** queue state is one canonical
  blob behind a clone-local private ref. Compare-and-swap and a fresh generation
  prevent lost waiters and reuse of an earlier state. Malformed, symbolic and
  broken state fails closed. Owner, ticket and full SHA bind check/withdraw;
  recovery requires the exact entry and explicit confirmation. Replacement
  objects cannot reorder it. The CLI has no push operation.
- **Proven by source, scratch tests and probes, 010 D14:** version preparation
  requires the base's exact next patch, an ancestral base and a compatible HEAD.
  It rejects staged edits, unrelated dirty work, malformed/missing/mismatched
  manifests and installer pins. It compares generated bytes before applying
  changes, supports an exact repeat, and keeps the fixed Codex adapter's version
  gate. Check mode builds in scratch and does not repair drift. No staging or
  publishing is performed.
- **Proven by source, targeted tests and actual-candidate probe, 010 D14:**
  release verification regenerates expected assets from the explicit commit;
  supplied descriptors or digests cannot select expected bytes. Regular-file
  checks, occupied-output refusal and link rejection preserve partial output.
  The packager disables replacements and validates complete UTF-8 paths, retaining
  tabs in names so unsafe entries are rejected instead of truncated.
- **Proven by diff and current affected evidence, fixture scope:** Git-sync
  omits unused argv logging only for the case that checks actual Git state;
  default argument recording survives. Commit-cap publishes a complete positive
  PID by rename. Shard discovery has a bounded child/setup deadline and clear
  diagnostics, while the assertion still compares the exact discovered file set.
  No product timeout, assertion, test count or latency budget is relaxed.
  The release fixture remains in the isolated project, and the unit isolation
  guard passes with the new queue test.
- **Proven by policy diff, process 5 to 6c:** early challenge does not replace
  final review. A moved candidate gives back its ticket and requires renewed
  review and exact-commit CI. The queue retains explicit legacy/separate-clone
  clearance, uncertain-push reconciliation and operator-confirmed recovery.
  Release preparation grants no publication permission. Exact release-commit
  CI, pre-tag key checks, three-asset publication and partial-release
  reconciliation remain explicit. Concurrent performance work cannot excuse a
  known correctness failure.
- **Proven by policy diff, 032 D15:** machine output, D9 bytes, exit status,
  observable order, keys, data, protocol, lifecycle and side effects keep exact
  parity. Existing byte contracts, exceptions and deadlines stand. An incidental
  prose difference needs both observations, a consumer/meaning/remedy argument
  and invariant tests. Doubt retains exact parity; comparator masking and blanket
  gaps are forbidden. This candidate changes no Rust implementation or comparator.

## Inputs for landing and the next wave

1. This PASS applies only to the full SHA above. Finish its CI and all applicable
   checks before landing. A rebuilt/rebased SHA needs renewed review and its own
   CI evidence. The two unknown baseline files are not a full-suite pass.
2. Keep queue participation and peer clearance explicit. A ticket orders
   cooperating writers in one clone; it cannot fence an already sent push.
   Reconcile uncertain external writes before withdrawing or recovering.
3. Keep 011-304 in Wave 160, with its independent review and Rust regression
   contract. The pre-existing correctness defect documented by this wave is not
   repaired or waived here. The hook-budget proposal likewise remains a separate
   product decision; the original strict latency tests are unchanged.
4. Before a release, select the reviewed main commit, require its completed
   successful CI, prepare/verify fresh assets and follow process 6a. This tooling
   review is not a release gate waiver.
