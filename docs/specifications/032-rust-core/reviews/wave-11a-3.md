# Wave 11a-3: FAIL 09c8ba7cfddb3ce7af74fbebb1cf33dd1d571e54

8 proven blockers, 2 plausible should-fix notes, 0 nits. Rows 032-338, 032-339 and 032-340 need fixes. No blocker found in 032-57. Reviewed `cand/032w11a-3` from `48ad46188be27af5cf5d82edec1c757d286506d9` under 032 D15, including the three approved scope decisions.

## Verification

```text
export GIT_NO_REPLACE_OBJECTS=1
git rev-parse HEAD                  09c8ba7cfddb3ce7af74fbebb1cf33dd1d571e54
git diff --stat 48ad46188b..HEAD   76 files changed, 10286 insertions(+), 104 deletions(-)
git diff --check 48ad46188b..HEAD  no output
pnpm install --frozen-lockfile      Done in 1.9s using pnpm v12.15.0
pnpm run lint                       Checked 5526 files in 10s. No fixes applied. Found 3 warnings. Found 2 infos.
pnpm run typecheck                  tsrs --fast --noEmit, exit 0
pnpm run build                      tsrs --fast -p tsconfig.build.json and build:plugin (5 adapters), exit 0
git status --short                  empty before and after
```

`gh run list -R hearsay-tools/squeal -c $(git rev-parse HEAD) --json databaseId,headSha,name,status,conclusion,attempt`, `gh run view <id> --log` and `gh api repos/hearsay-tools/squeal/actions/jobs/<job>/logs`: all three runs completed on this SHA, attempt 1.

- **Private material 50495544183: success.**
- **Rust 50495544241: failure.** Format and clippy passed. CLI tests: Ubuntu x64 177 passed, 1 failed (S1); Ubuntu ARM 177/1 (S2); macOS 26 175/2 (B1). All three passed the handoff contract, remote SSH cleanup, non-replay and all 27 `setup::` tests.
- **Rust parity 50495544313: failure.** CLI parity itself: `Test Files 5 passed (5)`, `Tests 315 passed (315)`. Engine assembly passed 148/148 once, then 147/148: `cancel::terminal::split_local_pass_teardown_without_stop`, `squeal-engine/tests/assembly/cancel/terminal.rs:278`, missing `closing`. Native hook processes floor-first 94/95: `endings::slow::rejected_group_takes_turn_but_leaves_news`, `squeal-daemon/tests/hook_process/fixture.rs:176`, fault at 2.000 s, Ready at 2.524 s. Attribution of these two failures to this diff is **unverified**. Both clone daemon jobs, dev-first hooks and Rust kit passed.

**Unverified:** no affected verdict beyond the initial revision-0 dormant remote indication. I did not wake the project remote or access live harness stores. No local full suite, Cargo rebuild or boat run. Process 6c inputs for the coordinator: `squeal--v0.1.812` (`ace84ed8f3eb094a23aca0bf28fb20aa36366dfe`) vs the SHA above, `@hooks` (ref, wt-3, stress), `@contention` (wt-3, wt-6, stress, store-7g-wt3), `@scheduler` (ref, wt-3, load-50, size-l). No benchmark job or result verified. None of these gaps counts against the wave.

Independent probes used the supplied exact-SHA debug binary, the committed 0.1.812 TS bundle for comparisons, disposable Git repositories and isolated `HOME`, `TMPDIR` and `XDG_RUNTIME_DIR`. Unless noted, fixtures used a nodeTest project `app`, `**/*.test.mjs`, coverage off. Rust paths below are relative to `rust/crates/`.

## Blockers

### B1. Proven, 032-340: a symlink in the runtime prefix prevents child launch

`squeal-cli/src/hold/permit/mod.rs:35-41,103-121,136` checks the pool directory but passes its original path to SQLite with `SQLITE_OPEN_NOFOLLOW`. macOS `hold_exec::no_store_runs_the_child_and_keeps_its_status` and `usage_before_delimiter_and_argv_after_it` failed at `tests/hold_exec/mod.rs:22,53`. The first reports `unable to open database file: /var/folders/…/squeal/pool.exec-gate.lock` rather than running the child. The same temp root appears under `/private/var` in the worktree diagnostic.

Linux control outside Git: point `XDG_RUNTIME_DIR` at a private directory. Both `hold -- sh -c 'echo test; exit 7'` and `exec -- sh -c 'echo test; exit 7'` return 7. Point it at a symlink to that directory: both return 125 before launch. Resolve the trusted runtime prefix, verify the same private owned pool directory and use it consistently for marks, gate and slots. Retain refusal of symlink pool/lock leaves. Test both spellings, not just canonicalized fixtures.

### B2. Proven, 032-338: a named wait runs a cancelled request again

`squeal-cli/src/status_wait/mod.rs:187-213` and `status_wait/live.rs:113-125` send `Run` for named non-current keyed files and derive `asked` from socket acceptance. They never consult `retries-asked` or store a one-shot request. This is the ordinary file wait, **not** the approved `--check` behavior. 011 C15 (`spec.md:502`) excludes a request ever stored at that key, including a cancellation, and requires the check and write in one transaction.

Set `baseline.onStart=lookup-only` with one passing `x.test.mjs`. `start`, let it list the unknown file, `stop`, `retry x.test.mjs`, `retry --cancel x.test.mjs`, `start`, `status --wait 3000 --json x.test.mjs`. It actually ran, returned 0 and included `selection.asked` with `pending:false,outcome:"passed"`. Without a new ask this unknown file has no verdict (3).

Share the v1 retry transaction (`retry/mod.rs:205`, `retry/records.rs:40-92`). Recheck key, validity, queue, claims and request history under IMMEDIATE, store eligible asks and facts, then nudge. Only report committed asks. Keep promotion of queued work separate. Test cancelled, already claimed and two concurrent waits against the same key.

### B3. Proven, 032-338: a dormant remote cannot be woken by the wait that needs it

`squeal-cli/src/status_wait/mod.rs:86-98,133-152,173-201` waits for a synchronized listing before any run request. `status_wait/live.rs:94-125` only observes/refreshes until then. But on-demand listing needs a wake first (026 D14.5, `spec.md:336`).

Use the fake SSH driver from `squeal-cli/tests/hold_exec/fixture.rs:139-153`, on-demand `node-test`, planning local, lanes all, `whenLost:not-run`. `start` left the root dormant. `status --wait 3200 --json x.test.mjs` returned 3, timeout, unsynced, `remoteState:"dormant"`, `testFilesListed:false`, no SSH call. Control `run tests --wait 6000` contacted SSH and returned 0. The next named wait passed.

Once pinned to the existing registration, wake a test-relevant named wait via tag 15 `Explicit::Wake` before requiring discovery. Use the same deadline for the catch-up and reread. Assert no wake for snapshots, unrelated paths or a pathless read.

### B4. Proven, 032-339: a live worktree strands a retry after leaving its key

`squeal-daemon/src/registration/drive/retries.rs:81-105,154-181` retains active requests by pending key alone, but only visits claims matching the worktree's **current** file/key pairs. A second owner defers if the claimant is in `pool.roots`, even when it no longer has the key. 011 C5 (`spec.md:194`, `src/core/scheduler/retries.ts:53-66`) requires return of such claims, including those from an earlier daemon of the same worktree.

Create linked worktrees A and B at identical failing `x.test.mjs` key K. In A, `run tests --wait 5000`, enable a 3 s delay via an external flag, `retry x.test.mjs --reason environment`. Once claimed, replace A's test with a passing one during the run. `status --wait 5000 x.test.mjs` passed at revision 1. Remove the flag and start B at K. After 4 s, `test_file_keys` showed A at K2 and B at K, but `meta.retries` still held A's claim with `end:null`. Neither owner can make progress while those roots stay put.

Before dispatch, reconcile this owner's claims against its complete current keyed inventory, including removal. Release departed keys via the same old-value CAS, prune local active entries, reread after commit or conflict and let B claim K. Add this two-root regression and assert one terminal run at K, not credit for K2.

### B5. Proven by control flow, 032-339: a one-file run fails above 2,048 listed files

`squeal-cli/src/run/mod.rs:135-161` requires `snapshot(true, true)` for **every** non-lint request before narrowing. `run/selection.rs:144` requires full detail again while waiting. `squeal-daemon/src/registration/drive.rs:323-339` calls `registration/projection.rs:11-15,80-94`, which refuses 2,049 files or more than 1 MiB of projected strings. `service/output.rs:40-45` propagates `TooLarge`. `squeal-cli/src/run/live.rs:21-26,74-84` has no fallback. Thus `run tests x.test.mjs --wait 5000` in a 2,049-file inventory returns 3 before queuing that path, regardless of its size. This is not a request for a larger frame. For scale, `git ls-files 'test/*.test.ts' | grep -v '^test/e2e/' | sort -u | wc -l` gave 2995 tracked files, not a measured live inventory.

Use compact refresh and revision-fenced bounded selection reads or pages for both initial selection and confirmation. Keep projection limits. Test 2,049 listed files with one selected path and a second case crossing the byte limit. Reject a mixed revision rather than truncating.

### B6. Proven, 032-339: the reported checkpoint ID has no checkpoint

`squeal-cli/src/run/mod.rs:141-167` queues or samples and waits, then `run/report.rs:157-171` generates a fresh UUID during formatting. This affects both `--fast` and `--all`. A request label cannot identify completed evidence. `squeal-states/src/reads.rs:260-303` reads actual checkpoint rows and distinguishes one lane from a full suite.

Same single passing fixture, `run --fast --force --wait 6000`, both CLIs exited 0. TS printed an ID present in `checkpoints` (`run-all`, completed), `runs.checkpoint_id` and the checkpoint lane record. Rust announced completion for an ID absent from `checkpoints`; the new run's `checkpoint_id` was NULL. This breaks the checkpoint promised by `reference/commands.json:371-380` and D15 stored provenance, not punctuation.

Have the daemon create or join the durable v1 checkpoint before dispatch, associate its runs and lane, and publish its actual terminal state. Render the returned ID. Test lookup by the printed ID and last-completed vs last-completed-full, including forced runs. Never infer full-suite proof from counts.

### B7. Proven, 032-339: waited runs tell the user to start the daemon that just answered

`squeal-cli/src/run/report.rs:225-228` appends an unpinned pathless SQL status after a live verdict. On both Node versions, a completed native run could print `no daemon has validated; results are as of revision 0;` followed by `squeal start` as the remedy. Also seen on `run tests --wait 5000` with one current failure. The clone has no legacy TS heartbeat. This is incorrect operational advice, not a formatting difference.

Pass the current registration's confirmed sample through the report and use the native-aware snapshot path (`status_wait/snapshot.rs:28-43`). Only report liveness with that proof. Cover loss of registration between result and report. Leave plain pathless parity alone.

### B8. Proven, 032-339: `--slow --wait` changes the process contract

`squeal-cli/src/run/selection.rs:199-241` returns `u8::from(failures > 0)` for every mode. On Node 22.19.0, `baseline.onStart=lookup-only`, `slow.include=["**/z.test.mjs"]`, one slow test throwing `Error('ouch')`, `run --slow --wait 5000` finished with one known failure. TS returned 0 on news; Rust returned 1. The generic run description is broader than the specific TS contract. 005 D1 (`spec.md:57`) preserves slow wait codes; `src/cli/run-slow.ts` uses `src/cli/status-wait.ts:136-138`.

Handle slow-only completion separately: retain the failure evidence, return 0 for this completed wait and 3 for missing verdict under the slow wait rules. Test the same failing file in slow-only and ordinary verdict modes. Do not change the latter.

## Should-fix notes (nonblocking)

- **S1, plausible cause.** Ubuntu x64 `status_wait::a_deadline_does_not_turn_the_previous_pass_into_a_verdict` (`squeal-cli/tests/status_wait/mod.rs:248`) got `settled` instead of `timeout` after changing a passing file to a delayed failure and waiting 100 ms. Exit was still 3, not a false pass. `status_wait/mod.rs:161,188-219` can skip the ask on expiry and settle a non-current, non-pending file. Capture the cut at deadline and add a controlled delayed-refresh test to distinguish expiry from a genuinely settled unknown.
- **S2, plausible cause.** Ubuntu ARM `run::lanes_and_force_really_dispatch` (`squeal-cli/tests/run/repo.rs:62`) got exit 3 instead of 0 on `run --fast --wait 10000`: `unsafe clone layout: …/.git/squeal/lint.sqlite-journal`. Check sidecar creation/removal during `run/live.rs:29-35` startup with a controlled interleaving. If disappearance is confirmed, retry a fresh bounded layout check only for that case. Do not relax symlink refusal.

## Nits

None.

## What fits

- `git diff 48ad46188b..HEAD -- src 'plugins/*/dist' rust/Cargo.lock rust/crates/squeal-wire rust/crates/squeal-keys` was empty. Workspace `unsafe_code = "deny"` retained, no added unsafe block. Rustls, no lock entries for openssl-sys, native-tls, aws-lc-rs, tokio, reqwest or hyper. No v1 schema, user_version or key format change. The permit holder table is in a separate lock database. Socket tags 1–14 stay put; 15 adds Explicit force, lint, wake and retries.
- **032-57:** independent Python SQLite/Unix-listener replay of `test/contracts/start-handoff/cases.json` with Node 26.13.0 and 22.19.0 on PATH: 12/12 each. Used frozen SQL, held the legacy exclusive lock, rejected any new claim by trigger and replaced sockets at the scheduled pings. All exited 0 with handover text. Only schedules 5 and 6 sent stop, only to the predecessor. Successor version, timestamp, token and serving socket checked; no launch lock or residual claim. Native registration proof via Stats, stopped-mark handling and last-root Unregister under the registry lock fit the approved scope.
- **Live smoke:** Node 26 `start`, `warmup`, `status --wait 3000 x.test.mjs`, `stop --until-start`, `start`, `run --fast --force --wait 4000`, `stop`, `remove`, `remove --config` returned 0. Node 22 warmup, forced fast run and stop returned 0. With an inner symlink `remove --config` refused (1), preserving config and external target. Stored `status --wait 2000 x.test.mjs --check pass` returned 3, not a fabricated focused pass. Approved whole-file focus projection and missing-result warmup with unobserved ignored reads are not findings.
- **Live retry and exec:** an environment retry turned a failure into a pass in about 1.6 s, named wait 0, `meta.retries` ended passed with runId. The writer compares the previous serialized value and rereads after CAS. Tag 15 woke the remote for explicit run. `hold -- sh -c 'exit 17'` returned 17; local exec forwarded stderr and returned 19. Fake SSH exec returned 255 then 7, no generated file, outstanding hold or sweep error. Tag 13 polls status rather than replaying placement. Unlocked main streams and integer Swept encoding fit. TS flag rejection and `--max` limiting only the hold are correct here.

## Inputs for the fix wave

1. Split permit B1 and slow exit B8 independently. Preserve the 120 s permit bound, unlocked streams and non-replay. Run the alias regression on macOS and Linux.
2. Coordinate B4 with B2: reconcile claims, commit the guarded ask, then nudge and reread. Cap the retry writer's 10 s budget by the wait's remaining time. For B3 wake before listing, then refresh, read and confirm one registration and revision. Preserve the 750 ms snapshot settle bound. Test a cold remote and a cancelled unknown separately.
3. B5 must supply bounded initial and confirm reads to B6 and B7. Keep the 1,024-file dispatch chunks and 30 s socket ceiling within the caller deadline. Get the durable checkpoint ID before dispatch, then confirm and render a pinned sample. Recheck all three failed Rust jobs and both failed parity shards on the replacement SHA, not just the 315 CLI cases.
