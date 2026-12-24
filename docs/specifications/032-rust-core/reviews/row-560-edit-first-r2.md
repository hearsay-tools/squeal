# Row 032-560 change 3 — edit first, round two

PASS `69b936421f57d6a88d6f72989f9aa3243bfb9547` — **0 blockers**. Final candidate: `cand/0.2.0-beta.34-edit-first`. Reviewed `8f827182782cc010fbd7693504e97eae4b9625e1..cfe7003125e19cb803b42ae3dd0a3bda539252e2`: the three change-3 commits moved onto beta.33, including beta.32's row 556 host pool. The parent supplied this composition during review; it replaces `fe773586b3` as the reviewed head. Local HEAD matched that composition with Git replacement objects disabled; the final review commit is based on the stamped candidate. The list-once base and other beta.33 changes are outside this review.

This re-review is bounded by the round-one report, committed as `d1b38fe5dd1fa220c10a8cb7a29c0c575db414a5`, its B1 starvation blocker, the new indirect-order requirement and the explicitly requested shared-host risk. The stamped candidate is pushed. Exact-commit CI is **still running**; no full-suite pass is claimed. The author's wider engine/daemon runs were reported as running by the parent; their completed output was not supplied to this review. A release still needs exact release-commit CI.

## Final stamp confirmation

`69b936421f57d6a88d6f72989f9aa3243bfb9547` has `cfe7003125` as its sole parent. Its 43 changed paths are stamp data and generated bundles: 42 are byte-for-byte beta.33→beta.34 replacements; the remaining Antigravity test also moves neighboring negative-case versions. Engine and scheduler trees are identical. Codex and Antigravity stable pins remain 0.1.812. No scheduling or admission logic changes in the stamp.

On the exact stamped tree, frozen install, lint (the same 3 warnings/2 infos), typecheck, build and clean-diff/37,984-blob manifest checks all passed. Three explicit Vitest files (`antigravity/plugin-version.test.ts`, `antigravity/plugin-schema.test.ts`, `codex/packaging/runtime-version.test.ts`) passed **38 tests on Node 26 and 38 on Node 22**, at most four workers. No runtime was installed. This confirms the build matches the committed beta.34 bundles while the fixed runtimes stay stable.

At close, Private material passed; CI, Rust, Rust parity and Rust release bundles were in progress on the exact final SHA. Runs: [CI 51491525713](https://github.com/hearsay-tools/squeal/actions/runs/51491525713), Rust 51491525688, parity 51491525707, bundles 51491525665. These pending results do not become passes in this report.

## Verification

Owned boat.dev sandbox `bx_cqm5khku`; at most four Cargo jobs, one Rust test thread and two real Vitest workers. The composition upload and final stamped upload each matched **37,984 Git blobs and modes**. No full suite, artificial process load, live installation or live store was used. No validating project daemon was attached to the sandbox, so the relevant focused tests ran directly. No Squeal affected-test result is claimed. All review jobs finished and temporary test additions were removed; the final manifest and clean-diff checks passed.

| Check | Actual result |
| --- | --- |
| `pnpm install --frozen-lockfile` | PASS |
| `pnpm run lint` | PASS; 3 warnings, 2 infos; no fixes |
| `pnpm run typecheck` | PASS |
| `pnpm run build`; `git diff --exit-code` | PASS; committed plugin builds match |
| `cargo test --locked -j 4 -p squeal-scheduler --test plan --test older -- --test-threads=1` | 12 plan + 8 older tests passed |
| `cargo test --locked -j 4 -p squeal-engine --test assembly edit_first:: -- --include-ignored --test-threads=1` | 6 passed with Node 26.13.0; 6 with Node 22.19.0 |
| Independent steady-edit / indirect-order scheduler probes | 2 passed |
| Independent real-Vitest restart probe, nine and ten older source changes | PASS on exact candidate with Node 26 and 22; PASS on exact beta.33 base with Node 26 |
| Independent two-clone host accounting and large-startup admission probes | 2 passed |
| `cargo test --locked -j 4 -p squeal-scheduler --test capacity_bridge unheld:: -- --test-threads=1` | 5 passed |

[Fixtures, scripts, manifests and decoded outputs](/p/squeal/tasks/0ee4f82a-2d86-4e62-99f1-edf992919f2f/files?artifact=ddd8b682-6cef-4f52-ace1-850f100a974c).

The first host diagnostic failed because the fixture supplied no `TreeCpu` and expected unleased work in a mark's `grant`. The existing no-tree policy intentionally emits no edit CPU mark, and `grant` counts permits. The corrected fixture supplies an unread tree source, uses the existing worker-count fallback, asserts `cores`, and still requires `grant=0`. Its first cleanup trap also used a wrong relative path after changing directories; the next job restored the saved file before verifying the candidate. Corrected host checks and clean restoration passed. These were review-fixture errors, not candidate findings.

No paired benchmark or large-repository CPU/RSS measurement was run. Benchmark inputs would be the full base and candidate SHAs above. The timings below are single diagnostic samples, not a general latency or performance score. The nightly 426-second observation was not reproduced.

## B1 resolved — older edits get a fair turn

`squeal-scheduler/src/plan.rs:17` now includes an older Edit behind a fresh lead in the fair-turn population. At `plan.rs:338`, the fifth tier can select that older edit as `Kind::Edit`; the other four keep the fresh lead. The same turn machinery handles older catch-up after its existing eligibility gates. `begin` records whether the turn consumed older work and retains the existing cancellation/NotStarted counter bookkeeping.

The independent trace enqueues two older files, a one-file tier and a new edited file before every dispatch. For both older Edit and eligible older CatchUp, the order is:

```text
101 102 103 104 0 105 106 107 108 1 109 110 111 112 113
```

Older files 0 and 1 therefore run in tiers **5 and 10** while edits keep arriving. Round one's probe left file 0 queued through all twelve fresh edits. The committed real node:test engine case also reaches the older file in tier five and passed on both Node versions. Named-batch and refused-host cases in `tests/older.rs` passed too. The previous starvation blocker is cleared.

This is a fairness opportunity for eligible work, not a wall-clock promise: a busy lane, quiet timer, unavailable remote host, named priority work or a refused lease still applies. The repair neither drops the waiting entry nor turns an unstarted result current. The source paths for session attribution, required waits, Stop counts, result acceptance and rollback remain as settled in round one; the repair changes no delivery, store or wire format.

## New indirect work precedes startup catch-up

`engine/src/assembly/earlier.rs:48` now marks the older work even when its origin is CatchUp. New EditCatchUp consequently sorts before older failing CatchUp once eligible. The independent ten-startup-file trace starts with `[100, 0]`: new indirect file 100 leads the first two-file tier despite the startup files' failure priority. Round one put it behind all ten.

With a fresh direct edit and new indirect work added on every dispatch, the one-file fair turns are:

```text
200 0 201 1 202 2
```

New indirect work and older catch-up alternate instead of excluding either population. The committed tests also check alternating spare places; all passed. The new engine case for a file reached indirectly after a twelve-path start passed on Node 26 and 22. The existing 120-second quiet rule is unchanged: a stream that keeps resetting that rule can still defer catch-up; this review does not promise a result within 426 seconds under that condition.

## Real Vitest before and after the final composition

The independent fixture runs fourteen real Vitest files and captures actual outcomes and ledger as a used-store restart seed. Thirteen initially fail, while `t13.test.mjs` passes. It changes nine or ten distinct sources while stopped, fixing their older tests, then edits `t13` after the restart's first worktree pass and before initial publication. Tier size and Vitest worker count are two. Every required old/new result must be Accepted and final-current.

The base control applies the complete reverse of the reviewed range to the verified composition, then restores and verifies the candidate again. Times are milliseconds after submitting the new edit.

| Tree / Node | Older paths | Edited file's round | Round start | Accepted result |
| --- | ---: | ---: | ---: | ---: |
| beta.33 base / Node 26 | 9 | 5 | 2,055 | 2,334 |
| Candidate / Node 26 | 9 | **1** | 584 | 822 |
| beta.33 base / Node 26 | 10 | 6 | 2,203 | 2,461 |
| Candidate / Node 26 | 10 | **1** | 515 | 743 |
| Candidate / Node 22 | 9 | **1** | 558 | 791 |
| Candidate / Node 22 | 10 | **1** | 558 | 764 |

With nine older changes the candidate uses five two-file Edit rounds. With ten it runs the new file and one older filler in the first Edit round, then the remaining nine older files in a Backlog round. A spare place still admits older work, as requested. All expected results were Accepted and current; the ordering improvement survived the move onto beta.33. This engine fixture uses direct engine admission, not a live daemon pool; the next probe covers the host bridge separately.

## Shared host risk — no new broad bypass or lost charge

**The small-startup Edit exception can exceed the permit limit, as before; the repair does not turn the large-startup catch-up group into unleased Edit work.** The relevant threshold counts distinct changed input paths, not tests: fewer than ten paths can still reach hundreds of test files.

- For the small-startup group, `first()` is true and the fair turn uses `Kind::Edit`, `Allocation::Unleased`. Its size is the configured edit tier size, subject to the existing lane/runner selection, not the entire queued population (`plan.rs:324`). `width.rs:130` already makes every Edit unleased. Beta.33's base enqueued startup edited inputs as Edit at every path count (`engine/assembly/plan.rs:293` on the base); this exception therefore already covered those readers, without the new delay behind fresh edits.
- From ten changed keyed paths on, older entries remain `Origin::CatchUp`. A fair turn with such a head uses **`Kind::Turn`** and calls admission. The independent hundred-entry probe refuses that ask and confirms the hundred older entries remain queued while a fresh Edit proceeds. Ordinary spare places beside a genuine Edit can still carry catch-up; those remain bounded by the edit tier's size, as in the existing filler policy.
- The independent host probe uses **two separate `Capacity::with_host` / Agent pairs**, representing two clones, and real mark files in one private runtime. Each has one hundred queued older readers in the small-startup Edit group, a two-file tier, and two fresh readers per turn. Both fifth tiers contain older readers. Each clone's usage is exactly `local=0, reserved=0, unleased=2`, including repeated observations before ack. The two old tiers coexist at aggregate width four with hostSlots two, which is the established Edit exception, not an unaccounted permit grant.
- A tree source is present but returns unread, exercising the normal count fallback. Each mark states `cores=2`, `grant=0`. After clone B's old tier is acknowledged, a replacement driver for B reads clone A's real foreign mark and reports **`busy_cores=Some(2.0)`, `grants=0`**. A's charge is visible once, neither zero nor twice. A's mark disappears after its exact ack. The five existing `unheld` bridge tests also passed, covering remote away/back, lease versus unleased accounting and agent replacement.

This is a bounded two-clone state-machine/real-file test in one process, not a simultaneous live-daemon or CPU-load experiment. With an actual readable Linux tree the pool uses measured CPU when available; the fixture proves the fallback count and publication path. Without a tree, as on macOS, the inherited policy deliberately has no edit CPU mark or CPU gate. The change neither strengthens nor breaks that policy. No larger host-limit bypass or missing/double charge was found.

## Remaining limits and next step

No blocker remains under the four agreed conditions. The repair introduces no product-file writes outside existing paths, persistence changes or rollback requirements. The single extra turn flag and existing per-entry older flag hold no unbounded history. Round one's approved lookup-only restart difference, live-pull threshold difference, pre-first-pass attribution limit and unchanged 30-second running-round rule are not reopened by this diff.

Live remote outage/two-daemon execution and end-to-end hook delivery were not newly run. Their inherited contracts were traced in round one; this round directly checks the changed scheduling and admission seams. The final move/stamp is confirmed above; exact release-commit CI is still required. This PASS applies to the exact beta.34 SHA above, not a future repair or unreviewed content change.
