# Landing review: beta.9 to beta.18

**PASS `bcc1459b048eeb383cd06d82720bf1ed65539120`. Zero new proven blockers.** Bounded coverage and merge review under process steps 6 and 6d. All 25 commits after beta.8 are accounted for. Four version stamps lacked an explicit prior review and are reviewed below. This verdict does not claim that row 032-510 is fixed or that exact-candidate CI has finished.

## Verification

23 December 2026. All Git inspection used `export GIT_NO_REPLACE_OBJECTS=1`. The review branch is `cez/ca57c294-l18`. The tree was clean before this report.

```text
$ git rev-list --parents -n 1 HEAD
bcc1459b048eeb383cd06d82720bf1ed65539120 a72071dce6d8d367aba41e0058b0ccaa39347913 a8a73318ccc417cc7ff82c0506b65e03ab5ec7b2
$ git rev-parse origin/main
a72071dce6d8d367aba41e0058b0ccaa39347913
$ git merge-base a72071dce6 a8a73318cc
9ef5d169c70ce739158d7f0c029dcad18fa7e02e
$ git merge-base --is-ancestor a72071dce6 bcc1459b04
[exit 0]
$ git diff --check a72071dce6 bcc1459b04
[empty; exit 0]
$ git diff --quiet a72071dce6 bcc1459b04 -- plugins
[exit 0]
$ git diff --name-only a8a73318cc bcc1459b04 -- src rust
[empty]
```

Read the publication entries in `tasks/beta-7.md`, the prior landing review, `003-node-test-runner/reviews/wave-6.md`, `011-core/reviews/wave-161*.md`, `beta-13.md` through `beta-18.md`, and the relevant board dispositions. Compared complete patches with `git show --format= <commit> | git patch-id --stable`, not just subjects or row labels. Read the merge deltas, the four previously uncovered stamps, and current beta pins. No fresh full code review was attempted.

`gh api repos/hearsay-tools/squeal/actions/runs/<id>` returned the exact full candidate SHA for all five runs. At the final CI observation:

| Run | Observed result |
| --- | --- |
| CI `51280400127` | In progress |
| Rust parity `51280400104` | In progress |
| Rust `51280400148` | In progress |
| Rust release bundles `51280400162` | In progress |
| Private material `51280400135` | Success |

No builds, tests, installs, full suite, benchmark or Boat sandbox were needed or run. The user's bounded, no-test scope replaces the generic reviewer build commands. No live checkout, installed Squeal, main or product file was changed. The coordinator must read and disposition exact-commit CI before pushing. The known three macOS `status_wait` timing failures remain disclosed; macOS is deferred, not passed by this review.

The session launcher `squeal checks` listed zero test files. `/home/agent/.codex/plugins/data/squeal-hearsay/bin/squeal status --wait 60000 docs/specifications/032-rust-core/reviews/land-beta-18.md` returned exit 3 after 60.0 s: revision 8, `Selection: unknown`, `remote dormant`, `Named test files have no verdict`. Affected results are unavailable, not passing. This documentation-only review supplies no new test execution evidence.

## Merge and version behavior

The parents are exactly main and the published beta.18 named above. That main can take this candidate by fast-forward. There is no unexpected merge resolution. `git show --remerge-diff --format= bcc1459b04` reconstructs version-field and generated bundle version conflicts; it is not empty. Those resolutions retain main's 0.1.812 stamp and frozen bundles. The brief's description of a conflict-free merge is not a claim this remerge output supports, but no additional content change was found.

Excluding `docs/**`, beta.18 to candidate is exactly 29 paths: six version fields and the rebuilt Claude Code, OpenCode and Pi bundles. The fields are `install.sh`, root `package.json`, Claude Code's plugin and package manifests, and OpenCode/Pi package manifests. They change beta.18 to 0.1.812. The whole `plugins/` tree is byte-identical to main, including every manifest and bundle.

There is **no `src/` or Rust source difference from beta.18**. In particular, `enableOnlyYarn` is present unchanged in source. Its existing gate at `src/core/runner-host/remote/providers/bootstrap/node.ts:65` omits the call and helper from the frozen 0.1.812 builds. The bundle difference is expected build output, not a missing source fix.

Main changed 119 paths since the common beta.8 base. Of those, 117 have exactly main's blob and mode in the merge. The only two exceptions are:

- `install.sh`: current-beta comments, two exact-beta exceptions and the opt-in native fallback advance from beta.8 to beta.18. `SQUEAL_VERSION` remains 0.1.812. Both exceptions are false at that stable stamp. Default installation remains stable; `--prerelease` selects beta.18, as does the existing explicit `--native` fallback. An explicit requested version still wins.
- `test/cli/install-sh-rust.test.ts`: the native fixture's current-beta constant advances to beta.18. The reviewed checkout-version writer repair is retained.

All main documentation is preserved. The sole docs addition relative to main is `003-node-test-runner/tasks/003-52-notes.md`, whose blob and mode equal beta.18. It is also the only docs change on the beta side since the common base. No content from either side is lost beyond the stated version and bundle overrides.

Current-beta pins agree on beta.18: installer's native fallback and Codex/Antigravity exceptions; `rust/crates/squeal-cli/src/update/release.rs`'s `BETA`; and `src/harness/antigravity/build.ts`'s `NATIVE_BETA`. The latter's exact-beta exception is the only `src/` change relative to main and leaves plain stable builds unchanged. No beta.19 or beta.20 repair is included.

## Coverage of all 25 commits

Chronological order from `git log --reverse --oneline 9ef5d169c7..a8a73318cc`. Each commit appears once below. Ranges exclude their left endpoint and include their right endpoint.

| Shipped commit(s) | Passed coverage |
| --- | --- |
| `f0e4870203` (003-51) | `003-node-test-runner/reviews/wave-6.md`: PASS at `e9b7605250`; identical complete patch. |
| `0408d7fb63` (beta.9 stamp) | No explicit prior review found. Reviewed here, PASS; see below. |
| `87eefd7607` (032-526) | `011-core/reviews/wave-161-r3.md`: PASS at `6a508f89d5`; identical complete patch. |
| `11dde8cd10` (test-only installer writers and last answered proof) | `land-beta-8.md`, Round 2: PASS at `8b4f4b921b`; identical complete patch. |
| `d9324486e7` (beta.10 stamp) | No explicit prior review found. Reviewed here, PASS. |
| `46418d50a3` (011-500) | `011-core/reviews/wave-161-r3.md`: PASS at `85854b0fda`; identical complete patch. |
| `f35caefb43` (beta.11 stamp) | No explicit prior review found. Reviewed here, PASS. |
| `ccbf16c51c` (003-52) | `003-node-test-runner/reviews/wave-6.md`: final rebase PASS at `0ca7da9b54`, following Round 2 and reviewed repairs; identical complete patch. |
| `18f0577d45` (beta.12 stamp) | No explicit prior review found. Reviewed here, PASS. |
| `9568d6bf33`, `4728e19bae` | `beta-13.md`: exact shipped tag PASS, range `18f0577d45..4728e19bae`, including stamp. |
| `9b8291b7e9`, `75aaddd480`, `d19fdd1244`, `f47aa38f3e`, `8008a0139d` | `beta-14.md`: exact shipped tag PASS, range `4728e19bae..8008a0139d`, including stamp. |
| `d706918dbf`, `96b9fce9f4` | `beta-15.md`: exact shipped tag PASS, range `8008a0139d..96b9fce9f4`, including stamp. |
| `fbad206c2d`, `23d0f1ea84`, `80100ae1ab` | `beta-16.md`: exact shipped tag PASS, range `96b9fce9f4..80100ae1ab`. Explicitly includes 032-529's small relay test repair and stamp. |
| `a09bda75c4`, `149d40527d` | `beta-17.md`: exact shipped tag PASS, range `80100ae1ab..149d40527d`, including stamp. |
| `b58bab5d8a`, `a8a73318cc` | `beta-18.md`: exact shipped tag PASS, range `149d40527d..a8a73318cc`, including stamp. |

The five identical-patch comparisons above returned these stable patch IDs for both shipped and reviewed commits:

```text
f0e4870203 = e9b7605250  b0ba05e8f00f74a6248307a6dabc89c01400bd32
87eefd7607 = 6a508f89d5  b0e5c696eec9a55c7612d8392fce0af34b570ae0
46418d50a3 = 85854b0fda  0322e08d47b65c644f274dab670053504e019742
ccbf16c51c = 0ca7da9b54  431efe5425482df02b483e40aedb6ce1999a265d
11dde8cd10 = 8b4f4b921b  f93e6694e85500db8d52f8009563014ec6c5f290
```

The exact-tag beta.13–18 reviews also assess their changed base and relevant interactions, rather than relying solely on older patch identity. Their combined ranges cover all 16 commits after beta.12. This preserves the limits of each review's runtime evidence; a PASS does not certify its unrun checks.

### Four stamps reviewed here

The complete deltas of `0408d7fb63`, `d9324486e7`, `f35caefb43` and `18f0577d45` contain only version/pin advances and their corresponding generated output and fixtures. Normalizing full beta version literals leaves identical content except Antigravity test comments and neighboring-beta controls. Those exceptions deliberately advance the current positive case and the nonmatching neighboring versions. No assertion is removed or weakened. Stable Codex and Antigravity pins remain 0.1.812; default stable installation is not redirected.

**PASS on these four stamp deltas by source inspection.** No new execution evidence is claimed. There is no remaining uncovered commit, including either small test-only commit. Merge overrides are separately reviewed above.

## Open findings and main conditions

No open finding in the named reviews or relevant board dispositions is a new condition holding beta.9–18 off main. Historical 003-52 B1/S1 and later CI/rebase gaps have explicit closing reviews. Wave 161's historical B1/B2 have closing PASS reviews, including the beta.8 rebase. Beta.14 supplies the reviewed strict-deadline repair that was absent from the first beta.8 landing.

Remaining notes stay notes: 003-52's bounded warmup on partial-tree unknown; beta.15's plausible late handover margin, bounded offline waiter residue, missing orphan diagnostic and policy-pin behavior; beta.16's bounded InvalidQuery retry classification and policy-change prose; and beta.17/18's stated observation and mixed-version coverage limits. None is presented as a proven new missed alert or wrong current verdict. No pending runtime check is converted to a pass here. Follow-up rows, including 537–540, remain for their owners.

**032-510 remains open.** R9 saw one uninterrupted installed Stop miss its idle notification; the failure was delivered at the next tool batch. The current task record identifies the lost Fast End/Pending path and says stable shares the gap by source inspection. That is additional causal evidence, not a claim of a stable runtime reproduction or a new candidate failure. Beta.9–18's reviews establish no new or worse instance of that failure. The beta.19 attempted repair and its failed waiter-ordering review are outside this candidate; their no-landing-before-PASS condition remains in force.

The human's 23 December decision accepted the open alert defect for the beta.5–8 landing, and that accepted defect is already on current main. **I do not think another decision is needed merely to retain this same unchanged main limitation while landing the independently passed beta.9–18 changes.** This is not a new waiver, a broader acceptance of future repairs, or a claim that the first decision named beta.9–18. If a changed path demonstrates another missed alert or worsens this one, it must return to the human. The task record explicitly separates the next beta.9–18 landing from beta.19 and later, which await 510's PASS.

The whole candidate still needs the coordinator's exact-SHA CI disposition and process 6 landing turn. If main moves, renew the merge review on the resulting SHA. Landing publishes no stable release.
