# Beta.6: independent stamp delta review (032-422)

## Verdict

**PASS `6378196b5242b0ba42ef7d002fd2c4943b010198`**, against R4 parent
`6f326fb8652b40d28c030305910078032ebabfff`: **0 product blockers,
1 should-fix, 0 nits**. This is a source verdict on the opt-in testing
stamp only. It does not certify installed delivery, passing CI or release
readiness. No stress exception, failed-check waiver, main landing, hub
update, stable release, tag or publication is authorized by this verdict.

## Verification

All commit inspection used `GIT_NO_REPLACE_OBJECTS=1`. Read the repository
process, vision, styleguide, board, 032 spec/status, `tasks/beta-6.md`,
R4's review and its recorded stress limitations. Product files below were
read with `git show 6378196:<path>`, not from the documentation checkout.

| Command or evidence | Actual result |
| --- | --- |
| `git rev-parse HEAD` at entry | `2400ca2552ffc311077243913ebdf88ab2734b25`. The brief explicitly excludes worker HEAD and supplies the product SHA. |
| `git status --short` at entry | Empty. |
| `git show -s --format='%H %P %s' 6378196b5242b0ba42ef7d002fd2c4943b010198` | Exact requested SHA, one parent `6f326fb8652b40d28c030305910078032ebabfff`; subject: `chore(release): stamp opt-in native beta.6 and pin its installer and updater`. |
| `git diff --stat <R4> <beta.6>` and complete `git diff` | Seven files, 12 insertions and 12 deletions. Only version literals and matching test literals change. |
| `git diff --check <R4> <beta.6>` | Exit 0, no output. |
| `git diff --name-only <R4> <beta.6> -- src plugins .github/workflows pnpm-lock.yaml rust/shims test/contracts rust/crates/squeal-daemon rust/crates/squeal-engine rust/crates/squeal-scheduler` | Empty. |
| Coordinator-supplied Boat evidence at the exact stamp | Reports 107 Vitest cases passing on each of Node 22.19 and 26.13, covering installer, key format and version-sensitive checks. Reports three live Rust updater failures with tsx installed, development profile with debug disabled. Not independently rerun; command transcripts were not supplied in this review turn. Classification below. |
| Session Squeal registration | No dependencies installed; no tests run or inherited. No exact-product verdict obtained from this documentation worktree. |

The coordinator owns installation, lint/typecheck/build, native tests, CI,
archive digests and installed-package smoke. The source-only brief excludes
local runs, heavy work, product/test edits, pushes and live changes; none
were performed. Unavailable runtime verification is **unverified**, not a
finding against the stamp.

The following exact-stamp workflows are supplied by the coordinator. Their
outcomes remain **pending/unverified in this review**; no green run is
claimed and this reviewer did not wait for them:

| Workflow | Run |
| --- | --- |
| Rust release bundles, four targets | [50820239486](https://github.com/hearsay-tools/squeal/actions/runs/50820239486) |
| CI | [50820244195](https://github.com/hearsay-tools/squeal/actions/runs/50820244195) |
| Rust | [50820249507](https://github.com/hearsay-tools/squeal/actions/runs/50820249507) |
| Rust parity | [50820255631](https://github.com/hearsay-tools/squeal/actions/runs/50820255631) |
| Private material | [50820240380](https://github.com/hearsay-tools/squeal/actions/runs/50820240380) |

## Blockers

None proved in the stamp's product behavior.

## S1: native integration fixtures request the wrong channel

**Proven by source; runtime failures reported by the coordinator. Should-fix,
not a demonstrated product defect.** These three native scenarios stage the
real binary at `env!("SQUEAL_VERSION")`, now `0.2.0-beta.6`, but invoke
`update --yes` without a prerelease or explicit version selection:

- `rust/crates/squeal-cli/tests/update/harness.rs:104` and `:105`,
  `antigravity_session_uses_the_updated_data_launcher_until_rollback`.
- The same file at `:180` and `:181`,
  `installed_entries_deliver_live_pi_and_opencode_messages`.
- `rust/crates/squeal-cli/tests/update/live.rs:188` and `:233`,
  `one_execution_through_both_switches`. Its interactive helper at `:148`
  also requests plain `update`, including the later affirmative switch.

`update/release.rs:36` leaves the version unspecified for that invocation;
the mirror changes location, not channel. Its descriptor check at `:85`
rejects a prerelease when stable was requested. This is the intended channel
boundary, not evidence that beta.6 cannot install. The existing fixtures
assumed a stable build; the stamp exposes that assumption. The failures
occur before their installed hook, cross-runtime switch, WAL-preservation
and rollback assertions. Those assertions therefore remain **unverified**
at this stamp. Do not count these tests as passed or as delivery evidence.

These are **native integration tests**, not stable-only plugin packaging
gates. A bounded follow-up is to align their success-path selection with
the staged version, including affirmative interactive updates, while
retaining stable-channel rejection coverage. Do not weaken the product
descriptor check or relabel the real binary as stable. No repair is made
in this review. A red exact-SHA workflow remains red; treating a fixture
defect as non-blocking for this source verdict supplies no CI waiver.

## What fits

- **Installer and updater defaults, proven by source.** `package.json:3`
  and `install.sh:49` identify beta.6. The installer's native default at
  `:1855` takes that prerelease stamp or the beta.6 fallback; an explicit
  `--version` still wins. Native updater `update/release.rs:4` pins
  `--prerelease` to beta.6, producing its exact tag URL. Plain native
  `update` still selects latest stable, not beta.6. Historical explicitly
  selected beta.1/beta.2 fixture versions remain legitimate.
- **Mirrors, proven by source.** Installer `install.sh:809` checks the
  requested version, tag, platform, target and commit-shaped identity
  before using an archive. Updater `update/release.rs:74` applies its
  channel/version check to local sources too. Existing tests retain the
  wrong-beta mirror rejection. A supplied directory is not permission to
  choose its version. Digests bind downloaded bytes; actual staged asset
  digests and provenance remain coordinator checks.
- **Four archive identities, source only.** CLI, daemon and wire crates
  share the package-reading build script. `package-rust-bundle.ts:115`
  builds the Node host with the selected version. The unchanged release
  workflow checks dispatch inputs against its checkout, packages each
  of the four targets, verifies/extracts it and runs bundle smoke where
  supported. Installer `install.sh:840` and updater
  `update/bundle.rs:144` check the staged executable's reported version.
  This supports consistent beta.6 identities, not an assertion that the
  four artifacts have been built or checked successfully.
- **Upgrade and rollback, proven unchanged by source.** Native activation
  still stages and checks the bundle, preserves original launcher bytes,
  confirms the switch and stops discovered writers before publication.
  Rollback uses saved originals, not the new default beta literal.
  `update/install.rs:238` still refuses a native-only install as a
  TypeScript backup. Shell/Rust cross-upgrade rollback fixtures retain
  their assertions. Exact-package execution remains pending, particularly
  the three scenarios stopped by S1.
- **Delivery and D15, source only.** The stamp has observable meaning:
  socket greetings require the exact daemon version
  (`squeal-daemon/src/socket/client.rs:22`), consumer registration records
  it (`consumers/lifecycle.rs:186`), and stop-wait evidence checks it
  (`consumers/slots.rs:160`). The package must carry a matching binary,
  host and shims, and open harnesses must restart as the installer advises.
  A mixed installation can refuse service; a version bump is not proof
  of continuous delivery across that switch. No delivery, vote, hold,
  overflow, scheduler, schema, key-format or protocol implementation
  changes in this delta. The semantic environment encoding excludes the
  package version (`squeal-keys/src/environment.rs`); a release stamp
  alone is not a new global key format. No comparator or gap is relaxed.

## Stable packaging and retained limits

**Proven by source, outside the intended native asset path.** Committed
TypeScript plugin bundles/manifests remain at `0.1.812`, while the root is
now beta.6. The normal plugin build embeds the root version and writes
plugin manifests (`src/harness/build.ts:127`, `:155`, `:201`). Normal CI's
build-drift gate (`.github/workflows/ci.yml:431`, `:481`) therefore must
not be presumed green on this unrebuilt tree. The stable source-package
and hub release path is not a validated beta.6 distribution. Native bundle
packaging builds its own host and copies Rust shims; it does not consume
those old committed TypeScript CLI bundles. This distinction explains
scope; it does not waive any required failed check or authorize publishing.

R4's pre-existing six-worktree correctness failures remain recorded in
`research/beta-5-validation.md`, “Why R4 did not land”: incomplete broad
edits, missed recovery windows and delayed registration. No settled verdict
was reported wrong, but a timeout is not a pass. Beta.6 contains no R5/R6
hardening and cannot claim to repair these failures. This narrow review
does not reopen R4's settled source findings or grant a stress exception.

## Inputs for the coordinator

Keep the stamp source verdict separate from publication readiness. Follow
the exact-stamp workflows and inspect actual failed steps; do not classify
all failures as stable packaging. Preserve S1 as missing native evidence.
Row 032-423 still owns automatic failure/hook delivery, source waits after
failure and recovery at both reader sizes, and rollback from the staged
Linux x64 workflow package. Four-target assets, matching digests and exact
commit provenance remain unchecked here. Any publication exception must
come from the human explicitly; this review assumes none.
