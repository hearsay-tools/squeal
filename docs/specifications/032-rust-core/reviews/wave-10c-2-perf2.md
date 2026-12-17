# 032-321: Wave 10c-2 Perf Repair v2

Verdict: FAIL

Candidate: `527e28cb8271a2fc6a74ff91bdcc11b1914403d4`
Base: `3177fe364615a5b1f2a49aa2f0199866bd289836`
Four proven blockers, one should-fix, no nits.

## Independent verification

- `GIT_NO_REPLACE_OBJECTS=1 git rev-parse HEAD` matched the candidate here and on boat.dev. `git diff --check 3177fe3646..527e28cb82` was silent. No schema, manifest or lockfile changes.
- Clean 4-vCPU boat.dev checkout, Node 26.13.0, pnpm 12.15.0: `pnpm install --frozen-lockfile`, `pnpm run lint` (5,523 files, 3 warnings, 2 infos), `pnpm run typecheck`, `pnpm run build`: exit 0. `git status --short` empty. Initial rustup self-update failed after toolchain installation. Continued with active Cargo 1.100.1.
- In `rust/`: `cargo fmt --check`, `cargo tree --locked -p squeal-cli` (zero forbidden dependencies), `cargo clippy --locked --features squeal-daemon/daemon-allocator --all-targets -- -D warnings`, `cargo build --locked -j 2 -p squeal-cli --bin squeal`: exit 0.
- `squeal status --wait 60000 <changed Rust paths>`: remote dormant, revision 0 not listed, selection unknown. The review path also timed out at 60 s (revision 1). Used direct Cargo targets. No full Vitest suite or local benchmark.

Ran `cargo test --locked -j 2` with the following arguments in **both** Node 26.13.0 / 22.19.0 orders (`PATH`, `SQUEAL_NODE`, `SQUEAL_PEER_NODE`, `SQUEAL_REAL_HOSTS=1`, built `SQUEAL_BIN`). Counts per order. `D` below means `-p squeal-daemon --features daemon-allocator`.

| Arguments | Result |
| --- | --- |
| `-p squeal-code-pass -- --test-threads=1` | 43 passed, 1 ignored |
| `--release -p squeal-code-pass size_l -- --ignored --nocapture` | 1 passed |
| `-p squeal-engine --test assembly -- --include-ignored --test-threads=1` | 177 passed, including all 5 discovery tests |
| `D --test <target> -- --include-ignored --test-threads=1 --skip launch::process::real_scope_ --skip dev_hook::pair::respond` | `daemon_service` 164 passed, 1 filtered; `hook_protocol` 63 passed, 1 filtered; `hook_process` 91 passed |
| `D --test store_and_engine -- kit:: --ignored --test-threads=1` | K1-K10: 66 PASS, 3 KNOWN (Vitest K4/K5/K10, 011 C12), 0 FAIL, 0 unexpected passes |
| `D --test store_and_engine -- published::idle_failure --ignored --test-threads=1` | 1 passed |
| `D --lib -- same_revision_republication_does_not_confirm_a_pi_seed clean_registered_head_skips_open_checks_without_claiming_a_run unchanged_refresh_fresh_and_checkpoint_skip_closures --ignored --test-threads=1` | 2 passed, Pi failed (S1) |

Release `size_l`, 4,000 files, maximum observed holds in ms:

| Node | Pass publish | CRAP publish | Publish rollback | Stage | Cleanup |
| --- | ---: | ---: | ---: | ---: | ---: |
| 26.13.0 | 113.804 | 85.655 | 80.411 | 12.166 | 13.462 |
| 22.19.0 | 109.933 | 85.389 | 81.084 | 9.711 | 10.082 |

All below 250 ms. Pass publication exceeded the 100 ms target. Sandbox deleted after the probes.

`gh run list --commit 527e28cb8271a2fc6a74ff91bdcc11b1914403d4`: Rust 49985644164 and Private material 49985644123 green. Rust parity 49985644109 red (Clone daemon `--lib`, 127/129). No full-suite result listed. Paired 032-321 benchmark **unverified** for this SHA. Run 2 at `a9be47bb40` is not evidence for it.

## Blockers

Rust paths below are relative to `rust/crates/`.

### B1. Proven: a coverage-off run becomes current under a coverage-on key

`squeal-engine/src/assembly/complete.rs:105-142` excludes lost and never-started flights, not a received `Crashed` report. The JS fence checks settings and installation fingerprints (`assembly/quiet.rs:147-166`), not the live adapter's coverage state. Vitest drops its instance after provider load failure and reports the affected projects through `recheck` until re-keyed (`src/runners/vitest/adapter.ts:530-542,740-760`). The fast path skips that discovery.

Real Vitest probe on both Nodes: one passing test, coverage enabled, `observe.runtimeInputs: false`. Point `Registration.coverage_provider` at a copy of the bundled provider outside the worktree. At Ready rename that copy. Use ordinary `request`, stepping and acknowledging writes through Ready each time. First result: `Crashed Unknown`. `confirm_inputs` returned true. Second result: `Completed Accepted`, **current=true** at the original key. With no further edits, `reconcile()` changed the key and made it **current=false** (`2d34da75` to `50c75e23` on 26, `ba93b351` to `b980fcad` on 22).

**Fix:** require a clean terminal report before direct completion. Force rediscovery on adapter failure or recreation, and honor adapter-side drift before reusing the inventory. Test that the second request cannot publish under the old key. Keep clean completions free of closure calls.

### B2. Proven: a one-slot daemon never dispatches a wide backlog

`squeal-engine/src/assembly/plan.rs:186-189` correctly reads a floor of two for uncapped `isolate: false`. `squeal-daemon/src/registration/analysis/checkpoint.rs:258-260` now routes all/broad waits to backlog. On one or two CPUs the daemon has one slot (`service/mod.rs:34-39`). A multi-file backlog asks for at least two, cannot use the Batch fallback and is refused permanently (`squeal-scheduler/src/width.rs:117-143`, `capacity/mod.rs:175`).

Node 26: `taskset -c 0,1 cargo test -j 2 --locked -p squeal-daemon --features daemon-allocator --test daemon_service -- wide_all --ignored --nocapture` returned `timedOut:true`, `total:51`, `unknown:51`, `executed:0`, `waitedMs:19998`, CLI exit 3. The same fixture passes at four CPUs.

**Fix:** when the permanent limit cannot satisfy the multi-file floor, offer a single file with a one-slot lease. Do not treat temporary contention as permanent. Cover both wait routes at limits 1 and 3. Keep explicit caps and the wide first tier at 3.

### B3. Proven: queued closures time out while the host is making progress

`squeal-engine/src/assembly/scan/window.rs:24-35` starts up to 32 individual deadlines together. Vitest serializes closures (`src/runners/vitest/adapter.ts:556-557`, `gate.ts:38-41`). One overdue queued call loses the entire session (`squeal-wire/src/client/pump.rs:201-223`). Recovery discards discovery and starts another cold window (`assembly/drive.rs:39-58`).

Node 26 real Vitest probe: 32 trivial `.test.mjs` files, cache and coverage off, an async Vite `transform` taking 1,100 ms per test module. Each closure fits the 30 s budget by itself. After 30.344 s, 27 ordered replies and 28 transforms started: `runner host: closure #31 timed out`. The former serial submission did not charge a file for its predecessors.

**Fix:** preserve the hung-head timeout without charging a queued file for the whole window. One option is to reduce the window on closure timeout and retain that fallback across restart down to serial discovery. Test slow progress and a truly stalled head separately.

### B4. Proven: cleanup failure loses a committed pass's retry

`squeal-code-pass/src/pass/stage.rs:246-254` commits publication, then propagates cleanup errors before `Pass::run` can acknowledge the batch (`pass/mod.rs:193-200`). The durable cursor has advanced but the in-memory `Read::Moved` retry set has not. `pass/snapshot.rs:167-170` skips the same revision.

Scratch store probe: update `foo.ts` at revision 1 in worktree `w`. Install a TEMP `BEFORE DELETE ON files` trigger raising `ABORT` only for `OLD.worktree_id='w recount'`. Run the first pass with `Read::Moved`. Result: `cleanup interrupted`, one live file and one reserved file. Drop the trigger and retry revision 1 with matching bytes: `retried=false reads=0 states=0`. This is not a rolled-back publication. Later recount cleanup cannot restore that retry.

The daemon acknowledges earlier but sets `retry_at` **after** fallible cleanup (`squeal-daemon/src/registration/analysis/code.rs:149-159`). **Plausible related race:** a replacement generation interrupts cleanup before a `Read::Failed` deadline is saved. An immediate same-revision pass sees nothing due and can return without scheduling the five-second wake.

**Fix:** acknowledge successful publication and retain all retry obligations before any cleanup job. Distinguish a cleanup error from a failed publish. Add the interrupted-cleanup test with a same-revision retry, plus a daemon replacement between publish and cleanup. Keep rollback replay and bounded reserved-row recovery.

## Should-fix

**S1. Proven test regression:** `squeal-daemon/tests/service/boundary/presentation.rs:103-145` relies on unchanged `Request::Refresh` to republish. `src/registration/drive.rs:227-242` now deliberately confirms without republishing. Both Node runs and CI fail the recorded-only assertion at line 53 with `all 1 test file is current`. This alone does not prove a stale Pi seed. Force an actual equal-revision publication through `Handle::evidence`, verify the stamp changed, then retain the refusal assertion. The `published::idle_failure` control does this and passes. Test no-op refresh separately.

**Unverified:** CI's other failure (`Busy`, `tests/service/slow/live.rs:92`) did not reproduce in either focused run. No attribution or additional blocker.

## What fits and next-wave inputs

- Ordered prefix consumption is bounded. Waiting alone does not request another immediate poll. The live cache excludes incomplete and glob walks, checks affected paths and environments, and drops reuse on structural edits, relisting, recreation and retirement.
- The clean comparison excludes native hosts. No separate FIFO acknowledgement, native denial, mid-run disk edit or newly learned input regression found. The four-CPU broad and all-file fixtures both ran wider than four files.
- Statement reuse stays transaction-local. Live adoption preserves edit markers and transition order. Policy-switch rollback tests, publication replay and recovery from skipped cleanup passed. B4 concerns the interval **after** commit, not partial visibility of live rows.
- Repair B1-B4 and S1, then repeat both Node orders and the release hold checks. For the coordinator's paired proof use `bench/boat-run.sh` on boat.dev only: TS `ace84ed8f3` versus the repaired SHA, `--cells ref,wt-3,wt-6` and separately `--cells size-l`, both `--steps 24 --repeat 3 --profile oxlint`.
