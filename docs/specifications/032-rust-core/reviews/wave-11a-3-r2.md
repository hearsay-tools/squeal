# Wave 11a-3 R2: FAIL 3c6760b949b4efed6a50418c200de419bf298086

**2 proven blockers, 1 should-fix note, 0 nits.** B2 (032-338) still asks for a key running in another native worktree. B6 (032-339) persists standalone checkpoints but cannot join a covered fast lane. Both change real work, not wording (032 D15). B1, B3, B4, B5, B7, B8, S1 and S2 close at the cuts below. This is a bounded re-review of [R1](wave-11a-3.md), not a new review of 032-57.

## Verification

```text
export GIT_NO_REPLACE_OBJECTS=1
git rev-parse HEAD                  3c6760b949b4efed6a50418c200de419bf298086
git diff --stat 09c8ba7cfd..HEAD   38 files changed, 2210 insertions(+), 151 deletions(-)
git diff --stat 48ad46188b..HEAD   91 files changed, 12375 insertions(+), 134 deletions(-)
git diff --check <base>..HEAD      no output for either base
pnpm install --frozen-lockfile      Done in 2s using pnpm v12.15.0
pnpm run lint                       Checked 5520 files in 1873ms. No fixes applied. Found 3 warnings. Found 2 infos.
pnpm run typecheck                  tsrs --fast --noEmit, exit 0
pnpm run build                      tsrs --fast -p tsconfig.build.json and build:plugin (5 adapters), exit 0
git status --short                  empty before and after the checks and probes
```

`gh run list -R hearsay-tools/squeal -c $(git rev-parse HEAD) --json databaseId,headSha,name,status,conclusion,attempt`, `gh run view <id> --json headSha,status,conclusion,jobs,attempt` and `gh api repos/hearsay-tools/squeal/actions/jobs/<job>/logs` on `cand/032w11a-3-r2`, exact SHA above:

- **Private material 50500139295:** success, attempt 1.
- **Rust 50500139210:** failure, attempt 1. Format and clippy passed. `ubuntu-24.04` and `ubuntu-24.04-arm` passed (CLI 197/197 each). `macos-26` job 155821446814: CLI 194 passed, 2 failed. Both prior permit failures now pass. `tests/lifecycle/handoff.rs:219` got exit 1, `Invalid argument (os error 22)`, instead of 0 on `join a starting successor before registration`. `tests/status_wait/remote.rs:46` got 3 instead of 0 on the cold named wait. The remote was **awake**, listing complete and ask pending at 6100 ms. Both tests passed on Linux. Failure attribution **unverified**: no lifecycle delta, and no evidence the wake was omitted. Recheck both on macOS, with socket operation context for the first and wake/list/dispatch times for the second.
- **Rust parity 50500139208:** success, attempt 1, all six jobs. CLI `315 passed (315)`. Engine assembly `148 passed; 0 failed` twice, including `split_local_pass_teardown_without_stop`. Floor-first native hooks `95 passed; 0 failed`, including `rejected_group_takes_turn_but_leaves_news`.

**Unverified:** no affected verdict beyond Squeal's revision-0 dormant remote / no dependencies report at startup. No live-store read, project remote wake, local full suite, Cargo rebuild or boat run. Process 6c inputs: `squeal--v0.1.812` (`ace84ed8f3eb094a23aca0bf28fb20aa36366dfe`) vs the candidate above, `@hooks` (ref, wt-3, stress), `@contention` (wt-3, wt-6, stress, store-7g-wt3), `@scheduler` (ref, wt-3, load-50, size-l). No benchmark job or result verified. These gaps do not count as findings.

I used the supplied exact-SHA debug binary (`--version` 0.1.812), the committed TS bundle and disposable Git repositories with private `HOME`, `TMPDIR` and `XDG_RUNTIME_DIR`. Both live-claim and in-flight join comparisons reproduced on Node 22.19.0 and 26.13.0. Fixtures: `nodeTest` app, `**/*.test.mjs`, coverage off, `baseline.onStart=lookup-only` unless noted, `slow.include=["**/z.test.mjs"]` for lane tests. Rust paths below are relative to `rust/crates/`.

## Blockers

### B2, proven, 032-338: the live-claim guard checks a value the native runner does not publish

011 C15 (`spec.md:502`) permits a one-shot ask only with “no claim of its key by another worktree”. `squeal-cli/src/status_wait/ask.rs:142-152,217-239` obtains active registrations but looks for the other root only via `pending='running'`. `squeal-daemon/src/inventory/mod.rs:149-153` publishes NULL. A real native flight can leave it NULL throughout execution. `squeal-cli/tests/status_wait/guard.rs:53-63` seeds a running row and legacy heartbeat by hand, missing this boundary.

1. Commit one passing `x.test.mjs` in A. Make it write `../started-<root basename>` and await `../done` (10 s safety bound). Add detached linked B at the same commit, with `node_modules` present in both. `start` B then A. Confirm the same non-null `test_file_keys.key` in both.
2. In A, `run tests`. Wait for A's marker, then another 350 ms. Read `SELECT worktree_id,key,pending FROM test_file_keys`. In B, `status --wait 1200 --json x.test.mjs` **before** releasing A.
3. Rust: both pending values NULL. B returned 3 with `selection.asked[0].pending=true`. It wrote `retries` and `retries-asked`. Both markers existed before release. After release `runs` had two completed runs, one per worktree. TS: A's row was `running`; B returned 3 without `asked`, no retry rows, only A's marker and one run.

**Fix:** serialize native key ownership with the guarded ask. Publish the exact owned project/path/key before dispatch and clear it on completion, withdrawal and loss, or gate the ask in the clone owner against authoritative claims through commit. Do not rely on root liveness alone or hold SQL across IPC. Add the two-real-root regression above. Assert no second start and no fact consumed, not just exit 3.

### B6, proven, 032-339: a covered fast request neither joins nor completes independently

R1 required creating or joining the durable checkpoint. 004 D2 (`spec.md:49`) says a joined fast request “ends with its own files and is not held by the slow lane”. `squeal-daemon/src/registration/drive/checkpoint.rs:170-182` only joins the same lane and force mode. Otherwise `busy()` refuses admission. `squeal-cli/src/run/live.rs:78-88` retries until the full owner finishes or the caller expires. This loses the fast checkpoint during the full run and can dispatch work twice.

- Gate `x.test.mjs` (fast) and `z.test.mjs` (slow) independently on files outside the repo. `start`, `run --all --force`, then while x is executing launch `run --fast --force --wait 6000`. Release x after 650 ms. Keep z blocked until inspecting the rows and caller. TS recorded a separate fast ID while x ran, completed it and returned 0 before z ended. The full ID still owned the tiers. Rust had only the open full row and no fast lane entry. The fast caller was still waiting. Releasing z made Rust create another checkpoint and execute x again: **three completed runs for two files**.
- Control: let x pass immediately and block z. Once z starts, `run --fast --wait 1700` needs no work. Rust returned 3 after 1.70 s without a fast row. TS returned 0 in 0.28 s with a completed zero-work fast checkpoint, full still open.

**Fix:** admit a covered fast child at the same fenced inventory, commit its ID and lane, track only its remaining files and finish it independently. Complete empty requests immediately. Keep run attribution with the owning checkpoint and require genuine forced coverage for forced joins. Exercise both interleavings. Verify the printed child ID, `last_completed` vs `last_completed_full`, and one execution of x before and after releasing z.

## Should-fix (nonblocking)

**R2-S1, proven, 032-339: stop loses owed checkpoint work.** This is a separate lifecycle case beyond R1's ID lookup. `squeal-daemon/src/registration/drive/checkpoint.rs:273-281` abandons an open request on orderly stop. In a one-file gated `run --all --force`, `stop` after the start marker, release the test and `start` again. Rust stored `abandoned`, no owed progress and no run after 1.6 s. TS stored `checkpoint.<worktree>.owed` with the ID, remaining and strict file, then completed the original ID after restart. See `src/core/scheduler/checkpoints.ts:270` and `checkpoint-requests.ts` `resumeOwed`. Preserve that v1 debt on clean shutdown, resume still-listed work once, and test that a lookup cannot discharge a strict request.

## What fits

- **B1:** `hold/permit/mod.rs:102-130` resolves only the runtime parent. Through a Linux runtime alias, both `hold` and `exec` printed the child marker and returned 7. A symlink at `squeal`, `pool.exec-gate.lock` or `pool.0.lock` gave 125 without the marker in all six cases. Directory `O_NOFOLLOW` and SQLite `SQLITE_OPEN_NOFOLLOW` remain. The alias and refusal tests passed on macOS too.
- **B2 partial, S1 closed:** IMMEDIATE protects history, eligibility and both writes before the nudge. After `stop`, `retry x.test.mjs`, `retry --cancel x.test.mjs`, `start`, the 3000 ms wait returned 3, settled/not-current, no ask and zero runs. Two simultaneous waits for a new key gave one ask, one fact and one run. A held writer gave 3/timeout at 301 ms on a 300 ms budget, no ask. Warm pass changed to a gated failure: 100 ms wait gave 3/timeout/none, then 1/fail after release (`status_wait/mod.rs:225-233`).
- **B3:** `status_wait/mod.rs:92-100` checks dormancy and relevance before refresh and uses pinned tag 15 Wake. On-demand fake SSH with local planning and default baseline: pathless snapshot, named snapshot, pathless wait and `README.md` wait left the invocation log absent. The first `--wait 6000 x.test.mjs` contacted the stub, listed and passed (0). The macOS timeout above is not a green end-to-end result.
- **B4:** `registration/drive/retries.rs:161-191` drops departed active entries and releases only this owner's claims via old-value CAS before rereading. In separate rekey and removal probes during A's delayed environment retry, B took K, ran once and closed the original request as failed with B's actual run ID. A's new pass was not credited to K.
- **B5:** `run/live.rs:153` and `registration/projection.rs:80` page initial selection and confirmation at 1024 rows / 192 KiB, checking revision, count and withdrawals. Legacy 2048 / 1 MiB and socket limits stand. `run tests x.test.mjs --wait 20000` returned 0 in 5.93 s. SQL counted 2049 keys, 1082292 path bytes and one run. `a_page_cannot_continue_across_revisions` passed on all three platforms.
- **B6 partial:** forced fast, forced full, then cached fast with identical inventory each printed a real completed `run-all` ID. Linked run counts were 1, 1, 0. Only fast IDs had lane records. The header first denied a full completion, then retained the full completion. `checkpoint_id_links_forced_runs_and_distinguishes_full_from_fast` checked both last-completed readers on all platforms. A gated edit left the observed open ID abandoned, exit 3. Five forced files linked all five tiers to one ID. `PRAGMA user_version` returned 1. No change to the frozen schema, contracts, key or wire crates, Cargo.lock, TypeScript `src/` or plugin bundles.
- **B7, B8:** `run/report.rs:246` checks the pinned heartbeat and cut after rendering. Live success and failure probes gave no spurious start advice. `run/selection.rs:259` returned 0 for `run --slow --wait 6000` with `1 known failure`, 1 for `run slow --wait 6000` and forced full on the same failure, as did TS. A gated slow test still pending at 1300 ms returned 3 and named the file.
- **S2:** `scratch/live.rs:154-166` rechecks only a detached, owned, mode-safe regular sidecar once. Absence or a safe new single-link file is allowed. Both Linux jobs passed the controlled disappearance, replacement, unsafe mode, hard-link and symlink tests.

## Inputs for the next review

Keep R1's registration and revision fences. Bound asks by the lesser of 10 s and the remaining wait, and socket calls by the remaining deadline and 30 s. Re-run the two linked-root and overlapping-lane controls above and check the failing CI jobs on the replacement SHA. Do not weaken the no-duplicate or full-suite proof to get a fast answer.
