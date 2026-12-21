# Beta.7 candidate 2: independent review (032-432)

**FAIL `112085c2a870a22ad3c0cdd3cd7d6e85aae6c92b`: 1 proven blocker,
0 additional should-fix findings, 0 nits.** The supported macOS strict
Clippy target fails. Candidate 1's loaded stable writer reproduction now
refuses safely on both switch routes. The launch delivery tests pass;
the separately armed waiter still ends silently across daemon replacement,
but its work and once-only next-boundary delivery satisfy decision 40230's
narrow opt-in beta.7 exception. No beta.6 waiver is used.

## Verification and identity

All inspection and verification shells exported `GIT_NO_REPLACE_OBJECTS=1`.
The review checkout was switched from its documentation parent to the
dispatched release before verification:

```text
$ git rev-parse HEAD
112085c2a870a22ad3c0cdd3cd7d6e85aae6c92b
$ git status --short
[no output]
```

Read the candidate 1 [FAIL review](beta-7.md), early challenge and
dispositions, 032 spec/status including D15/D16, ADR 0006, beta.6 results,
beta.5 validation, and the parent's working rules, 432, repairs 442–453,
Candidate 2 checks and First fix after publication. The parent checklist
was read from its newer documentation history, not assumed present in the
release tree. Compared candidate 1
`f5d84456cfeb3b038b645abd26eb15f416251268`, original reviewed R4
`6f326fb8652b40d28c030305910078032ebabfff`, beta.6
`6378196b5242b0ba42ef7d002fd2c4943b010198`, starting checkpoint
`662076ccf4359a1f669cfbc4c3c92521572618f3` and unstamped integration
`063c0606925401b17f854680c523741f5717967f`. This verdict covers the whole
repaired release, including 453, rather than only the stamp or parent HEAD.
Later 454–456 repairs are outside it.

### Independent disposable checks

Used one task-owned Boat with the exact clean tracked tree and real Git
identity, isolated HOME/XDG/temp fixtures and Node 26.13.0/22.19.0. No live
installation, settings, project, provider or real guest was accessed. No
full suite was run or requested. Product and test sources were unchanged.
The following are command/result summaries, not raw logs.

| Command | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Exit 0; lockfile unchanged. |
| `pnpm run lint` | Exit 0, no fixes. |
| `pnpm run typecheck` | Exit 0. |
| `pnpm run build`, then `git diff --exit-code` | Both exit 0; no generated drift. |
| `cargo fmt --all -- --check` | Exit 0, Rust 1.100.1. |
| `cargo build --locked -p squeal-cli --bin squeal` | Exit 0. |
| Strict Linux Clippy for CLI, daemon, engine and remote, all targets with daemon `dev-harness`, `-- -D warnings` | Exit 0. macOS remains B1 below. |
| `pnpm exec vitest run` with the ten explicit paths below and built native `SQUEAL_BIN`, once per Node | Each: 10 files passed, 95 tests passed, zero skips. |
| `pnpm exec tsx scripts/package-rust-bundle.ts --verify` with the staged archive/descriptor | Exit 0. |
| `git status --short` after isolated build and verification | Empty. |

The explicit TypeScript files were:

```text
test/cli/install-sh-loaded-writers.test.ts
test/cli/install-sh-native-stop.test.ts
test/cli/install-sh-unpruned-worktree.test.ts
test/cli/install-sh-removed-worktree.test.ts
test/cli/install-antigravity.test.ts
test/harness/antigravity/plugin-version.test.ts
test/e2e/fixture-cli.test.ts
test/keys/key-format.test.ts
test/version-sensitive.test.ts
test/ci-action/setup.test.ts
```

Focused Rust checks used `cargo test --locked`, explicit primary/peer Node
executables in both orders, and `--test-threads=1`. Ignored paired-process
cases were explicitly enabled with `--ignored`; these are selected checks,
not a full-suite result.

| Package / target / selector | Result per Node order |
| --- | --- |
| daemon, `store_and_engine`, `journal::`, `dev-harness` | 45 passed. |
| daemon lib, `registration::faults::retirement_drops_certain_rollback_before_retry`, `dev-harness` | 1 passed. |
| daemon `hook_process`, `history::arrival`, `history::idle`, `endings::codex_quiet_and_interrupt` | 2 + 9 + 1 passed. |
| CLI `cli`, `daemon::restart::handover` | 8 passed. |
| CLI `cli`, `update::loaded`, `update::removed`, `update::channel`, `daemon::remote_walk` | 3 + 3 + 3 + 7 passed. |
| wire lib, `client::bundle` exact-version controls | 3 passed. |

Each order totals 85 passed, no failures or skips. Once-only additional
checks: CLI updater binary units 24 passed; daemon `host_settings` 14
passed, three paired TypeScript comparisons ignored. These ignored cases
are not counted as passed.

The session Squeal launcher listed zero check files. Its 60-second path
wait for the changed journal/installer returned 3 without affected results
while starting. The final review-path wait also returned 3: its revision
was not listed yet and Squeal was still starting. The review worktree has
no installed dependencies; builds
and explicit focused tests ran on Boat. Rust is outside Squeal's coverage.
The unavailable affected result is **unverified**, not a pass or a finding.

### Stable trees, versions and installed package

Compared every path, mode, object type and blob byte with the actual
`squeal--v0.1.812` tag, not with a beta-stamped TypeScript proxy:

| Retained tree | Files / bytes | Matching tree object |
| --- | --- | --- |
| `plugins/codex` | 53 / 11516908 | `eca88ae7bea6fbb1db6697c360e638c1b7d2de13` |
| `plugins/codex-runtime` | 66 / 17533254 | `5d3ba88f874dc0b80363dec8cc8c36b01f605d37` |
| `plugins/antigravity` | 64 / 13373193 | `6e3ef29e6582653832f042bb017b68e70c1f7168` |

All 183 files match. Routine native-beta build preserves those trees.
Native remains `0.2.0-beta.7`; Codex and Antigravity provisioning explicitly
select `0.1.812` for this beta only. Pi/OpenCode keep the release version.
The fixture now uses the selected runtime's version; the action accepts the
actual release stamp. The plain-version guard for retained runtimes and
exact runner-host/version/channel checks remain, including wrong-channel
and different-prerelease rejection before draining writers. No schema,
key format or runner protocol change was found.

Independently verified workflow `50888608426` Linux x64 package:

```text
archive sha256:    f7fa2721234c9412a54ac98c8bc1456d4e72b44c11e9306df5a2243cf2e0e463
descriptor sha256: e370eb0efec56a1242a3ec5c0d30c1c56d3fbae91ada3e24269f956abf2edcf7
installer sha256:  634db65e3cf934e4519d6046d8ed0237603683975855341dcee6a36c7d7dfcb3
binary sha256:     b6ab91b64d601887601184206a2c629faa568f33984f6dfce59b224bf42b990d
descriptor commit: 112085c2a870a22ad3c0cdd3cd7d6e85aae6c92b
version / target:  0.2.0-beta.7 / x86_64-unknown-linux-musl
```

Installer digest equals the target's `install.sh`. Archive verification and
installed `--version` pass. All installed proofs below used these assets.

### Exact-SHA supplied CI and outstanding evidence

Read supplied local CI evidence and parent updates, with no project API
access. These observations refer to this SHA; worker or later repair
results do not replace them.

| Workflow | State at cutoff |
| --- | --- |
| Private `50888608583` | Parent reports passed. |
| Bundles `50888608426` | Parent reports all four archives/descriptors verified. Independently verified and executed Linux x64 only. |
| Rust `50888607828` | Both Ubuntu jobs passed. macOS `157078698398` fails strict Clippy at B1. |
| Parity `50888607721` | Only floor-first native-hook job `157078697944` failed; every other job passed. Startup classification below. |
| CI `50888608467` | Failed Node 22 shard 1/6 and consequent aggregate. Other five Node 22 shards and Node 24/26 passed. Shard failure is teardown, classified below. |

The coordinator's benchmark owner `@1825.126` owns both legs at this SHA:

```text
bench/boat-run.sh --ref 112085c2a870a22ad3c0cdd3cd7d6e85aae6c92b \
  --rust 112085c2a870a22ad3c0cdd3cd7d6e85aae6c92b \
  --cells ref,wt-3,stress,load-50,size-l --steps 24 --repeat 3
```

Default profile, union of `@hooks` and `@scheduler`, each common cell once.
**Results pending and unverified here.** Earlier candidate partial results
are not an R2 score or correctness proof. Installed OpenSSH 433 and managed
434 evidence are separate owners' work, not certified by these local
fixtures. Per parent instruction this verdict does not wait for them or
the measurements. No passing exact-SHA full-suite gate is claimed.

## B1. macOS strict Clippy still rejects Linux-only test imports/helpers

**Proven, blocking for the opt-in release too.** Candidate 1's portable FIFO
compilation repair is present, but the complete target still fails the
supported-platform gate. In exact-SHA macOS job `157078698398`:

```text
cargo clippy --locked --features squeal-daemon/dev-harness --all-targets -- -D warnings
exit 101: could not compile squeal-daemon (test "host_runtime") due to 5 errors
```

The diagnostics identify:

| Location | Rejected item |
| --- | --- |
| `rust/crates/squeal-daemon/tests/host_runtime/source.rs:5` | unused `Duration` import |
| `rust/crates/squeal-daemon/tests/host_runtime/source.rs:8` | unused `Submitted` import |
| `rust/crates/squeal-daemon/tests/host_runtime/source.rs:12` | unused `offer` import |
| `rust/crates/squeal-daemon/tests/host_runtime/started.rs:34` | unused `Started::current` |
| `rust/crates/squeal-daemon/tests/host_runtime/started.rs:108` | unused `ProcRoot::proc` |

Their consumers are Linux-gated; these declarations are not. The files are
introduced since reviewed R4. This breaks 032 D2's supported-platform
matrix and 429's exact-release Rust gate. Binary packaging success and
Linux Clippy do not validate the macOS test target. It is an actual source
gate failure, not unavailable verification or a production-runtime claim.

**One-worker fix:** apply the same Linux cfg to these imports/helpers,
keeping portable test coverage and strict warnings. Require fresh macOS
and Linux gates for the repaired SHA. Sent to the parent immediately;
454's later repair is outside this verdict.

## Previously blocking findings and installed discrimination

### Candidate 1 B2: loaded stable writers now refuse safely

**Closed for the reproduced forward-switch case.** Used an isolated copy
of 446's artifact driver. Replaced its f5 pin only after independently
verifying the R2 archive digest above. Used the unmodified stable plugin
from the real tag. Product bytes were unchanged. Waiters ended through
normal SessionEnd during cleanup.

Each of Node 22.19.0 and 26.13.0 passed both installer and updater routes:

1. Hold the original stable SessionStart after code load and before its
   first worktree SELECT. The switch exits 1 after roughly five seconds,
   names the loaded writer and leaves installation state unchanged.
2. Release the hook. Its one consumer row commits while stable is still
   installed, rather than after successful native cutover.
3. Keep a real stable idle waiter in an unserved sibling. The switch again
   refuses, names that waiter and preserves the installation.
4. End the attended session and retry. Switch exits 0, no stable daemons
   remain, native starts at beta.7, and the old cached `hooks/run` command
   routes to native with the expected consumer row.

The shell route also passed the real late-arriving loaded-hook case:
its second gate refuses and restores prior files before native becomes
usable. The updater's equivalent commit-order/refusal case has targeted
source tests and the unit gate test, not an independent late-arrival
process reproduction here. Both implementations gate after sealing hook
entries and before publishing the usable current target. Early census
excludes only the caller/ancestors and owned daemon descendants, then the
late census includes remaining stable daemons. `--check` stays read-only.
An attended idle waiter can therefore prevent any successful upgrade until
the session ends; this is the intended safe refusal, not a five-second
forced termination.

Arbitrary path aliases, embedded in-process Pi/OpenCode writers,
unselected harnesses, pre-0.1.230 direct scripts and reverse already-loaded
native writers remain limits of the demonstrated forward mechanism.
They are separate hardening, not additional reproduced opt-in blockers.
No permission to weaken unknown-writer refusal or coexist on one store is
inferred from those limits.

### Candidate 1 B3: launch repair and the separately armed waiter

The original arrival and nine idle launch cases now pass in both Node
orders. The accepted development result clears inherited debt at its own
key. That repairs the earlier three launch failures without lowering the
exit-2, matching-key, currentness or original-deadline requirements.

Separately adapted the supplied local 451 driver using the verified R2
assets, only on the owned Boat. Before replacement, the fixture proves
the baseline is listed, the actual changed test is running, silent Stop
saved the idle turn and the waiter is already armed. A start while the
writer is live must leave the attempt count unchanged. For SIGKILL, the
driver requires exactly one non-zombie daemon whose executable, serve-live
arguments and common Git root identify this fixture. It never signals a
pid selected by a broad process-name match.

| Node | Case | Armed waiter | Test-body attempts | Failure delivery |
| --- | --- | --- | --- | --- |
| 26.13.0 | uninterrupted | Exit 2, once | 1 | Waiter once; later batches quiet. |
| 26.13.0 | stop / explicit start | Exit 0, no wake | 2 | First next batch once; later batches quiet. |
| 26.13.0 | kill / explicit start | Exit 0, no wake | 2 | First next batch once; later batches quiet. |
| 22.19.0 | uninterrupted | Exit 2, once | 1 | Waiter once; later batches quiet. |
| 22.19.0 | stop / explicit start | Exit 0, no wake | 2 | First next batch once; later batches quiet. |
| 22.19.0 | kill / explicit start | Exit 0, no wake | 2 | First next batch once; later batches quiet. |

All six installed cases completed successfully. The first floor attempt
failed in disposable dependency setup before any product launch; fixture
setup was corrected and all three floor cases then completed with the
runtime pinned to Node 22.19.0.

The restart cases leave one interrupted body plus one replacement body,
at the same key; the pending mark clears and a second restart adds no run.
The notice names the expected failed test in the original session. Four
PostToolBatch boundaries and a further stop/start show no duplicate. The
uninterrupted control wakes exit 2 once and subsequent boundaries are quiet.
The original stable Node 26 control and kill/restart both wake exit 2
once; stable's normal new-failure confirmation adds one test-body attempt,
so raw native/stable attempt totals are not equivalent counters.

The armed native waiter still exits 0 without waking on stop or kill. This
is **proven delayed delivery**, not a missing verdict. Decision 40230
permits only that delay for this opt-in beta.7 because work completes and
the correct verdict arrives once at the next boundary. It must appear in
release notes; 398 remains the first fix after publication. No deferral
applies to lost work, stolen live claims, wrong-session delivery, duplicate
notices, or a later release. This is separate from the passing launch cases.

## Journal transactions, rollback and failure handling

| Boundary | Independent assessment and evidence |
| --- | --- |
| 442 development completion transaction | `journal/batch.rs` captures only accepted files with nonempty keys in a non-live scratch. It applies results, then clears `pending='queued'` for the same worktree/project/path/key in that transaction. Rejected, timed-out, different-key and rolled-back outcomes cannot settle that debt. Live still uses its claims/witness path. Journal, idle, arrival and retirement checks discriminate this from blanket pending clearance. |
| 448 inventory transaction | After `ledger::replace_exact` checks the durable cursor, `ledger::refined::applied` writes the marker in the same inventory transaction. A revision-only commit or failed inventory keeps the older marker; a later owner advances it only when its inventory lists that revision. Whole valid higher markers stay monotonic; malformed/non-finite/fractional values are replaced, with JavaScript number semantics preserved. Tests cover fresh/upgraded stores, rollback, restart and siblings. It does not mark a run current or advance refinement on admission. |
| 443 retirement after failed publication | The extra commit is owed-work handover, followed by the fence. Assertions now prove zero retired publications, no extra failure/ambiguity/busy retry, the same queued key, one new owner's run and cleared pending at settlement. This is evidence for effects, not merely a relaxed submission count. |
| 453 dead running claims | `journal/owed.rs` loads only this root's queued/dead running rows after registration fencing. A possible legacy writer with fresh/missing/future heartbeat or nonpositive/missing interval remains unproven dead, and its running claim is not taken. Sibling claims are excluded. Unit journal coverage and actual installed kill/start prove one replacement at the same key and no second replay; a live start produces no theft. This does not certify the wider deferred queue/cancellation work. |
| Healthy and removed-root rollback | Four exact-package Node 26 cases: shell/updater, each healthy and with an absent linked checkout whose Git entry is still present. Stable first served the fixture; native then served main and two linked roots. Rollback ran with native live, no pre-stop, prune or store edits. Each exited 0, restored original stable hook/runner bytes, reported stable 0.1.812 and ran the restored stable fixture; a breaking edit's named wait returned 1. |
| Removed-root identity | The shell accepts one validated surviving Git entry for the absent checkout as a label, not as daemon authority. Reused directories, broken/dangling links, foreign clones, invalid/ambiguous metadata and classification changes refuse before mutation. The dual-Node targeted tests preserve the PID/socket/Stats/version/token checks. |
| 450 shutdown after failure | Shell sends Shutdown to the verified native socket/incarnation, requires a timely successful `drained` reply with neither failure flag, and then requires exit within the same 15-second group budget. There is no native signal fallback. All 13 targeted cases pass per Node, including refusal/Invalid/cleanupFailed/failed/missing-drained/lost-reply despite exit, missing/changed endpoints and refusal to switch when a drained process remains alive. The explicit late-reply clock recheck has source evidence, no deterministic clock-boundary test here. Actual provider release remains separate evidence. |

Unchanged contracts settled by candidate 1 were checked against this delta:
native lease liveness still requires the exact root, with unknown-owner
TTL behavior; list/prune and startup pruning remain distinct. The live
per-root legacy lock is not replaced by an argv census. Acquisition keeps
bounded caller deadlines and responsiveness while a walk is pending; seven
selected remote-walk cases pass per Node, with no local fallback. Optional
lint-tool behavior and forced checkpoint key provenance are unchanged.
Production still constructs `Owners::new`; hosted service activation 355
was not folded into this release. Provider cancellation while its gate
remains closed is not proved by successful post-gate shutdown.

## Remaining red CI classification and next boundary

**Parity startup: unverified cause, not an additional proven product
blocker.** Floor-first job `157078697944` reports 94 passed, one failed,
three filtered. `endings::slow::first_poll_rotates_once_then_holds_on_the_new_nonce`
fails in `fixture.rs:176` during startup before the nonce test body.
Native entry faults at 2.000099 seconds; Ready is observed around 2.093
seconds with `roots=[]`. `Attempt::registered` requires the joined active
root and a matching native completion under the two-second entry budget.
The log proves that startup contract was not met; it does not prove a nonce
rotation defect, a shipping-runtime regression, or a harmless fixture
flake. The prior candidate's Codex failure had the same startup signature
under another selector. No rerun was used to erase this red. Parent 455
is investigating the development launch/D16 boundary; no later findings
or repaired source are certified here.

**CI teardown: unverified cause.** Parent reports Node 22 shard 1/6 job
`157078702468`: `test/daemon/handover.test.ts:66`, historical 0.1.32 daemon /
current hook / 0.1.31 case, afterEach exceeds 10 seconds at
`step-down-helpers.ts:43`; 4,133 passed, one failed, two expected failures,
nine skipped. This is a teardown timeout, not evidence that its semantic
handover assertion failed. Its cause and relation to this diff remain
unverified; parent 456 owns investigation. Other shards being green does
not turn the failed exact-release workflow into a pass.

Repair B1 narrowly, retain strict platform gates, and independently review
the new complete SHA. Reconcile startup and teardown failures without
changing budgets or discarding identity assertions merely to pass. Exact
CI, four package identities, separate installed/managed evidence and paired
measurements remain release prerequisites. They are not additional proven
source findings when pending or unavailable. The coordinator received B1
before this file was committed. The owned Boat was deleted, with deletion
completion verified. This verdict authorizes no release and
covers only `112085c2a870a22ad3c0cdd3cd7d6e85aae6c92b`.
