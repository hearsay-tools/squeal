# Beta.5 fixes: independent review R1

## Verdict

**FAIL `121af592d029dabac7c5f3d6a4ee8d27fc94c99c`** against
`5ccbbc7cc1693f03f2c2b8980ee80a8a6ae0c5ef`: **1 proven blocker**, with two
manifestations in version-sensitive tests. No additional proven product break,
should-fix finding or nit. The complete candidate diff was reviewed, including
callers and consumers of the changed boundaries.

Also inspected `e56310278255db0c70ac2e597cc34fe605e400de`
(`release/0.2.0-beta.5`). Its entire tree delta from the candidate is the
`package.json` version and `install.sh` release stamp, both from `0.1.812` to
`0.2.0-beta.5`. That delta introduces no additional finding and retains B1.
The human's exception permits publishing the opt-in prerelease before full
checks; it does not permit landing this FAIL candidate on main.

## Verification

Before inspection, set `GIT_NO_REPLACE_OBJECTS=1`. `git rev-parse HEAD`
returned the exact candidate above, and `git status --short` was empty.
`git diff --check <base> <candidate>` exited 0. No product file, live
installation or daemon configuration was changed during review.

Commands and observed results:

| Check | Result |
| --- | --- |
| `pnpm install --frozen-lockfile --offline` in the review worktree | Exit 0; pnpm 12.15.0, 325 packages reused, none downloaded. |
| Session launcher `squeal checks` before dependencies became visible | Reported zero discovered tests and no coverage for typecheck, build or other suites. Rust checks are outside this runner's Vitest coverage. |
| `squeal status --wait 60000 rust/crates/squeal-daemon/src/service/inputs.rs rust/crates/squeal-engine/src/assembly/remote/discover.rs test/cli/install-sh-rust.test.ts` | Exit 3 while inventory was starting; no verdict. This was not a pass. |
| Final `squeal status --wait 60000 test/cli/install-sh-rust.test.ts` | Exit 1: one current failure, at revision 0; selected file current. Worktree had 1 known failure and 2 of 2,905 test files unknown. Nothing else was running automatically. |
| `squeal why '[isolated] test/cli/install-sh-rust.test.ts > keeps trusted Codex commands through fresh install, upgrade and rollback'` | Current FAIL, clean commit `121af59`, run `39dfff37-8659-4dcf-b4b4-36b577d5bdd5`; `package-rust-bundle: output already exists: <tmp>/assets/squeal-linux-x64`, from test line 289 through `packBinary` line 93. |
| Boat `bx_f9y27v5v`, source copied from the clean candidate; `corepack pnpm install --frozen-lockfile --ignore-scripts` | Exit 0; selected repository-pinned pnpm 12.15.0. |
| Same Boat source, Node 24.22.1: `corepack pnpm run lint`, `corepack pnpm run typecheck`, `corepack pnpm run build` | All exited 0. Lint checked 5,534 files and reported 3 warnings and 2 infos in unchanged tests. |
| SHA-256 manifests of all plugin files before and after that build, compared with `cmp` | Exit 0, byte-identical; no plugin build drift. Sandbox deletion requested and accepted after use. |

The Boat run exercised the copied candidate sources, not a git checkout with
independent commit metadata. HEAD and cleanliness were verified in the source
worktree before copying. No local full suite, extra full-suite checkpoint or
live hook probe was run. No reviewer-run Rust test result is claimed.

Existing exact-commit CI, observed on 2026-12-20 at approximately 22:24
Europe/Warsaw:

| Commit | Workflow | Observed state |
| --- | --- | --- |
| Candidate | [CI 50681234401](https://github.com/hearsay-tools/squeal/actions/runs/50681234401) | In progress. Node 24 lint and typecheck steps passed. Full tests and CI builds not yet complete. |
| Candidate | [Rust 50681238312](https://github.com/hearsay-tools/squeal/actions/runs/50681238312) | In progress. Fmt, shipping dependency checks and clippy passed on Ubuntu x64, Ubuntu arm64 and macOS; tests pending. |
| Candidate | [Rust parity 50681242553](https://github.com/hearsay-tools/squeal/actions/runs/50681242553) | In progress across all six jobs. No paired-Node completion claimed. |
| Candidate | [Rust release bundles 50681246512](https://github.com/hearsay-tools/squeal/actions/runs/50681246512) | Success. |
| Candidate | [Private material 50681159280](https://github.com/hearsay-tools/squeal/actions/runs/50681159280) | Success. |
| Release | [CI 50681158177](https://github.com/hearsay-tools/squeal/actions/runs/50681158177) | In progress. |
| Release | [Rust release bundles 50681153032](https://github.com/hearsay-tools/squeal/actions/runs/50681153032) | Success. |
| Release | [Private material 50681154663](https://github.com/hearsay-tools/squeal/actions/runs/50681154663) | Success. |

The parent reported earlier Boat passes at `2649742033`: 28 daemon/status CLI,
31 remote-routing, 18 paired-Node read and 251 service/registration tests;
133 ignored, clippy, optimized rebuild and fmt green. These are **unverified
for this exact candidate**, not substituted for its pending CI. The earlier
2,906-file optimized Vitest loopback observation (cold failure after 116.5 s,
first hook 460 ms, named wait 463 ms) is likewise contextual evidence, not an
exact-candidate benchmark result.

Required paired performance evidence is **pending**: `@hooks`, TypeScript
`5ccbbc7cc1693f03f2c2b8980ee80a8a6ae0c5ef` versus Rust
`121af592d029dabac7c5f3d6a4ee8d27fc94c99c`, owner `@1825.2`, on Boat.

## B1: the beta default collides with simulated future-version fixtures

**Proven, blocking verification regression.**

- `test/cli/install-sh-rust.test.ts:28` now defines `version` as beta.5.
  The fresh Codex case at line 286 still iterates `[version, "0.2.0-beta.5"]`.
  Its second iteration skips the asset removal because `release === version`,
  then calls `pack` again. `scripts/package-rust-bundle.ts:238` deliberately
  refuses existing output. Squeal reproduced this on the clean exact candidate
  with the error recorded above. The test stops before exercising its intended
  upgrade and rollback assertions.
- `rust/crates/squeal-cli/tests/update/mod.rs:192`,
  `prerelease_is_pinned_even_on_a_mirror`, has the same fixture collision.
  It builds beta.5 at line 195 and expects unversioned `--prerelease` to reject
  that mirror. `src/update/release.rs:4,39-42` now pins beta.5, so the supplied
  descriptor matches the requested version and the negative assertion no
  longer describes a mismatch. This second manifestation is proven by the
  fixture and selector source; it was not independently executed in review.

This violates the requirement to complete the changed behavior's existing
verification before landing. It is a test regression, not evidence that the
new beta.5 product selection is wrong. The first manifestation was sent to
the parent immediately upon confirmation. The parent independently identified
both and prepared local repair `17735089ceed030cb2d897adeaa3f5774a2800db`;
that repair is outside this pinned review.

**One-worker fix:** give each simulated successor/mismatched release a version
distinct from the pinned beta, clear assets between distinct releases, and
retain the upgrade, rollback and mirror-rejection assertions. Verify the
focused TypeScript Codex case and Rust mirror case on the repaired candidate.
Keep the installer-stamp test distinct from the default as well, so it still
tests an override rather than repeating the default.

## What fits

These are source-confirmed conclusions, with runtime evidence limited as
stated above:

- **Pinned hook inputs:** `service/inputs.rs::hook_inputs` substitutes only the
  existing registration's environment. CI mode, current policy allowlist
  values and literal root/home/git/node/bundle fences must still agree. It
  does not replace engine launch settings, expose their values or synthesize
  new result keys from an incoming hook. HookOpen and native operations use
  the normalized settings through lifecycle/preflight and later owner checks.
  Existing `compare` still reads policy, install identity, producers and disk
  before certifying current results; changed inputs still withdraw/reconcile.
- **Owner identity:** the new argv check matches the packaged Codex command,
  including its experimental-warning flag and event-specific script. It skips
  only the immediate matching forwarder, then retains the existing shell-hop,
  PID namespace and process-start-time checks. Ordinary Node hosts and inline
  scripts do not match. The regression crosses the three-second owner scan.
- **Hook limits:** 8,192-file admission is shared by internal inventory,
  test-news, history and context proof readers, while socket pages retain their
  own limits. Larger closure cells are hashed in full under a separate 64 MiB
  bound. Above the decode budget, all optional walks become absent; no prefix
  can authorize command denial, uncovered-edit warning or loader counts.
  SQL revalidation still hashes the entire captured walk. Overflow remains
  refusal rather than partial proof. The added large-walk regression verifies
  that changing a suppressed walk invalidates its guard.
- **Discovery:** a decoded planning reply earns the next call a fresh stall
  budget. Cold `testFiles` retains the transport startup window; closures
  retain finite call limits. Superseding a scan drops its progress authority,
  so the old worker stops before walking the rest of the inventory. Only the
  current scan publishes listing errors, and a numbered revision clears an
  older refusal. Tests cover slow progress, a true stall, supersession, cold
  install and refusal invalidation. The ignored Node-dependent cases are
  explicitly included by Rust parity CI.
- **Named waits and presence:** starting greetings extend discovery only
  inside the caller's deadline. Awake named waits give the initial refresh
  their remaining budget, capped by the socket limit. Compact routed-JS
  refresh waits for publication and uses the existing producer/config/disk
  comparison rather than relisting stable inputs. Loss, pending publication,
  changed input and timeout do not turn an old stored pass into a verdict.
  Plain status probes presence without refresh, wake or registration and feeds
  the heartbeat into snapshot assembly before standings are computed.
- **Pump and release:** the pump waits on submission only when no request or
  input is pending, retaining expiry checks and bounded unsolicited-event
  polling. Both native opt-in selectors pin beta.5; the stable release stamp
  remains unchanged on the candidate. No frozen store, key-format or
  runner-host protocol surface changed.

## Inputs for re-review

Re-review the exact repaired SHA against B1 and its test-only delta. Preserve
the pinned-environment and stale-result fences described above. Require the
exact candidate's completed CI before main, and record the pending paired
benchmark's actual result under its actual input SHAs. Neither the earlier
Boat evidence nor successful bundle production is a full-suite pass.
