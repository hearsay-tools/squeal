# Beta.5 fixes: independent narrow re-review R2

## Verdict

**FAIL `1e069df9e27d89e9545c7ad4051d8741bc57a8dc`** against R1
`121af592d029dabac7c5f3d6a4ee8d27fc94c99c`: **1 proven blocker (B2)**,
**B1 closed**, no should-fix findings or nits.

The requested test-only repair closes both R1 fixture collisions. Exact-candidate
CI then exposes a separate checked-HookOpen refusal regression retained from
R1. It was reported immediately; the coordinator confirmed the mechanism and
requested its inclusion as a blocker. No repair is included in this pinned
review. The candidate must not land with the failed CI below.

## Verification

Before inspecting commits, set `GIT_NO_REPLACE_OBJECTS=1`.
`git rev-parse HEAD` returned the exact candidate above; `git status --short`
was empty. `git diff --check <R1> HEAD` exited 0. The complete delta is the
R1 report plus three replacements in the Rust mirror test and six added/five
removed lines in the installer test. Product sources, plugin bundles, package
metadata, lockfile, installer and build scripts are unchanged from R1.

| Command or evidence | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile --offline` | Exit 0; pnpm 12.15.0, 325 packages reused, none downloaded. |
| Session launcher `squeal checks` | Initially zero discovered files before dependencies; afterwards 2,905 test files, 2,903 pass and 2 not current. Rust is outside this Vitest coverage. |
| `squeal status --wait 60000 test/cli/install-sh-rust.test.ts rust/crates/squeal-cli/tests/update/mod.rs` | Exit 3 because no selected test closure contains the Rust path. The installer file was current with no known failures. This is not a Rust verdict. |
| `squeal status --wait 60000 test/cli/install-sh-rust.test.ts` | Exit 0: selected file current, no known failures; worktree 2 of 2,905 files unknown, nothing left running automatically. |
| Same targeted status after writing this report | Exit 0 at revision 1, same current selected file and 2 unknown globally. |
| `squeal why '[isolated] test/cli/install-sh-rust.test.ts > keeps trusted Codex commands through fresh install, upgrade and rollback'` | PASS, current, inherited from the parent's revision 23, run `dbabf13d-68eb-46e8-98f1-c4ed191e7b4f`. Recorded at dirty `121af59`, so contextual matching-input evidence, not an independent clean R2 execution. History retains the clean R1 output-directory collision. |
| Exact R2 CI Node 24 job `156390564355`: lint, typecheck, build, bundle drift and no added plugin file | Every named step passed. Lint checked 5,528 files, 3 warnings and 2 infos. No separate heavy reviewer run was duplicated. R1's isolated build evidence is preserved as earlier evidence. |
| Exact R2 Rust jobs `156390564273` (Ubuntu x64), `156390564201` (Ubuntu arm64), `cargo test --locked --features squeal-daemon/dev-harness` | Both logs contain `test update::prerelease_is_pinned_even_on_a_mirror ... ok`. Both subsequently fail `daemon_service` on B2: 153 passed, 1 failed, 12 ignored. |

CI was read with `gh run list --commit <candidate>`, `gh run view <run>
--json headSha,status,conclusion,jobs`, and `gh api --allow-escape-sequences
repos/hearsay-tools/squeal/actions/jobs/<job>/logs` for completed jobs.
The latter exposes completed-job logs while the overall run is still active;
`gh run view --log` refuses them until the run completes.

| Exact-candidate workflow | Observed state on 2026-12-20 |
| --- | --- |
| [CI 50682339807](https://github.com/hearsay-tools/squeal/actions/runs/50682339807) | In progress. Node 24 lint/typecheck/version-sensitive/build/no-drift job and Node 26 version-sensitive job passed. Node 22 full-suite shards pending. |
| [Rust 50682340007](https://github.com/hearsay-tools/squeal/actions/runs/50682340007) | Ubuntu x64 and arm64 failed B2; macOS still running. Fmt, shipping dependency checks and clippy passed on both completed Linux jobs. |
| [Rust parity 50682339933](https://github.com/hearsay-tools/squeal/actions/runs/50682339933) | Failure: dev-first clone daemon, N1 below. Floor-first clone daemon, CLI parity/engine, Rust kit and both native-hook process jobs passed. |
| [Rust release bundles 50682339857](https://github.com/hearsay-tools/squeal/actions/runs/50682339857) | Success. |
| [Private material 50682339867](https://github.com/hearsay-tools/squeal/actions/runs/50682339867) | Success. |

The parent supplied isolated Boat Node 22.19.0 installer evidence: 53 passed,
35 skipped on repaired inputs, plus 12 key-format and 7 version-sensitive
passes. The packaged beta.5 Linux x64 canary indexed 2,906 Vitest files and
notified an intentional failure. These were not rerun by this reviewer and
are not full-suite R2 passes. No local full suite, live installation or daemon
configuration change was made.

## B1: closed

**Proven by source and the evidence qualified above.**

- `test/cli/install-sh-rust.test.ts:29` introduces `futureVersion` beta.999,
  distinct from the pinned beta.5. The fresh Codex case now packages beta.5
  then beta.999, removes the assets before the second package, checks the
  selected version and all adapter contents, and retains rollback assertions.
  The launcher's simulated later Rust pointer also advances to beta.999.
- The installer-stamp parameterization uses beta.999 for the override, so
  default selection and an actual override remain different cases. Its title
  no longer incorrectly calls the default beta.4.
- `rust/crates/squeal-cli/tests/update/mod.rs:195` serves beta.999. Both
  unversioned prerelease paths must reject it without creating native state;
  an explicit beta.999 request must install it. Both negative assertions,
  descriptor-error matching and positive pointer assertion remain intact.
  The exact R2 Linux x64 and arm64 CI passes execute this repaired test.

No assertion was weakened, no product selector changed, and no new dependency
or public configuration surface was introduced by the repair.

## B2: checked HookOpen changes the vanished-owner refusal

**Proven, blocking machine-contract and verification regression, retained
from R1 product code.** Spec 032 D15 requires preserving machine output,
lifecycle and observable distinctions; existing checked-open coverage requires
a stale selected engine to yield `Conflict`.

`rust/crates/squeal-daemon/src/service/mod.rs:174` now calls `hook_inputs`
before `lifecycle_with` can compare the checked target. At
`service/inputs.rs:29`, that helper propagates `Registry::active` directly.
`service/registry.rs:146` returns `NotRegistered` when the selected engine has
vanished. Previously the checked lifecycle path reported `Conflict` for that
stale target. This changes a typed refusal, even though both outcomes refuse
the operation.

The existing regression captures a consumer and engine, unregisters that
engine, then replays the original checked resume. In both exact R2 Linux CI
jobs it fails at `tests/service/checked_open.rs:169`:

```text
assertion failed: matches!(run(&first, "resume"), Err(Refusal::Conflict))
test result: FAILED. 153 passed; 1 failed; 12 ignored
error: test failed, to rerun pass `-p squeal-daemon --test daemon_service`
```

The source establishes the early `NotRegistered` path; the coordinator
independently confirmed it after the immediate CI-failure report. This does
not prove an unauthorized open or stale result was accepted.

**One-worker fix:** preserve the checked HookOpen target's original
`Conflict` semantics when input normalization finds that its selected engine
has disappeared. Keep the normalization and active-owner checks, preserve
other operations' refusal semantics, and do not weaken the regression.
Verify the named checked-open test, adjacent checked-open cases, and the
pinned-environment normalization regressions on the repaired candidate.

## What fits and inputs for re-review

Preserve R1's conclusions for owner identity, hook limits, discovery, named
waits, presence, pump and release selection. Their product sources did not
change in R2. Active-engine input normalization still preserves its literal
fences and policy checks; its checked-open vanished-owner refusal now needs
B2's repair. No frozen store, key-format or runner-host protocol changed.

**N1, proven CI failure; product cause unverified:** the completed exact R2
Rust parity dev-first job `156390564185` fails
`hook_read::large_walks_keep_news_and_guard_but_not_optional_coverage` at
`tests/hook_read/mod.rs:174`: `Result::unwrap()` received `Kind(WouldBlock)`
from `cut.project(&pin, 200, ...)`. `store_and_engine` reports 143 passed,
1 failed, 79 filtered, 162.90 s. The floor-first job passed. This leaves
the large-walk runtime proof incomplete in that pairing, despite R1's
source conclusion. The cause is not established by this bounded review;
do not label it flaky or loosen the coverage/guard assertions without
diagnosis. This exact-candidate CI failure was also reported immediately.

R1 Rust CI `50681238312` also failed the one-second macOS code-gate case
(`code_gate::measures_uncached_node_test_and_reports_missing_loader`): exit 2
and `squeal code: budget`, expected exit 3. This is outside the R2 repair;
the current macOS result remains pending. Do not silently classify it as a
pass or discard it as timing without evidence.

Paired performance evidence remains pending with owner `@1825.2`: `@hooks`,
TypeScript `5ccbbc7cc1693f03f2c2b8980ee80a8a6ae0c5ef` versus Rust
`121af592d029dabac7c5f3d6a4ee8d27fc94c99c`. R2 changes tests only; record the
benchmark under its actual input SHAs. No result or completion is claimed.

Re-review the exact repaired SHA against B2 and its delta. B1 requires no
further fixture repair. Require successful exact-candidate CI before main;
bundle production, earlier Boat passes and this bounded source review do
not replace it.

`pnpm run check:private` exited 0; its private denylist rule was skipped
because `SQUEAL_PRIVATE_DENYLIST` is empty. The review commits this report
alone; no product file is changed or pushed.
