PASS 8008a0139dcdeb822e633a39d253af4e7ccb440e

## Findings

No blockers or other product findings in `4728e19bae..8008a0139d`.
Reviewed against row 512, decision 68546, the staged result, both challenge
reports, 032 D15, and process steps 5, 6a and the current 6d. The row and
research came from `cez/60735288-records`; current 6d came from `origin/main`.

`git range-diff 4d75c044be^..2d4edabff7 4728e19bae..f47aa38f3e`
shows three unchanged patches. Only the classification extraction differs:
it preserves 003-52's `runner-failed` outcome and unmatched-path reason
(`decision.rs:63,69,79`), plus `&& !sel.failed` (`named.rs:33`).

The temporary conflict matrix checked deadline minus 1 ns, equality and
plus 1 ns. A directly named pass beside a failed runner remains complete;
a directory selection remains partial. A pass with an unmatched companion
keeps `runner-failed/none/3`. A timely known failure wins over an unmatched
companion and exits 1. Its late counterpart is `timeout/none/3/deadline`,
with the failure and unmatched path still visible. An explicit
`runner-failed` outcome keeps that reason at every time.

`decision.rs:24` classifies before one clock sample. Eligibility compares
the unrounded duration with `>=`; reporting uses that same sample. Text,
JSON aliases and process code agree. Pending, unsynced and focused reasons
survive expiry. Slow formatting cannot invalidate a timely verdict.

`pace.rs:132` counts paced passes from the first and enforces the ceiling
after movement. The saved later target is consumed once; the extra read
cannot rearm itself. Nonzero gaps remain at least 30 ms, with one immediate
recheck and the actual 10 ms wake guard. The ceiling is
`max(8, 2 * floor(wait seconds) + 4)`; discovery, wake, ask and promotion
are explicitly outside this count. Steady, pathless and long waits retain
their ordinary cadence. Arbitrary work or wake delays can still exhaust
the time budget.

Stable TypeScript permits a decisive final read at or after expiry
(`src/cli/wait/wait.ts:277`, `status-table.ts:209`). Decision 68546 expressly
authorizes Rust's stricter deadline and extra reason. Native notes describe
it at `status_wait/NOTES.md:120`; closed-list consumers must allow that
reason before switching. The command reference needs no flag/default edit.
The version stamp preserves the existing stable adapter pins.

## Verification

HEAD matched the requested SHA, with `GIT_NO_REPLACE_OBJECTS=1` and a clean
tree before verification. Only focused checks ran; Cargo used two jobs and
the default target directory.

- From `rust/`: `cargo test --locked -j 2 -p squeal-cli --bin squeal status_wait:: -- --test-threads=1`:
  **53 passed**, 0 failed.
- `cargo +1.100.1 test --locked --manifest-path rust/Cargo.toml -j 2 -p squeal-cli --test cli status_wait:: -- --test-threads=1`:
  **33 passed**, 0 failed, 3 ignored, 96.07 s. Includes moving-cut success,
  permanent movement, rekey, short/long waits and cadence.
- Temporary source copies, compiled with `rustc +1.100.1 --edition=2024 --test`
  and the already-built dependencies: all 9 new pacing tests passed;
  all 12 decision tests plus the conflict matrix passed. No product edits.
- Read-only `squeal checks` and `squeal status --json`: 0 selected tests,
  remote dormant, `testFilesListed: false`, 0 known failures. This supplies
  no affected-test proof for Rust; the focused Rust runs supply it.

Each new test's counterfactual result follows. Numbers identify the
function's line in the named file. All pass on the candidate. A passing
counterfactual is a compatibility control, not a bug-catching assertion.

| New test | Without its fix |
| --- | --- |
| `pace_moving_tests.rs:17`, marker and decision room | FAIL on the range base |
| `:29`, keep later publication | FAIL on base |
| `:48`, variable-cost read cap | FAIL on base, which makes nine starts |
| `:62`, last-period restriction | FAIL on base |
| `:85`, pinned late read | FAIL on base |
| `:100`, steady cadence | PASS on base |
| `:123`, late first move | PASS on base |
| `:141`, variable long wait | FAIL on base |
| `:157`, short overestimate | FAIL on `9b8291b7e9`, before its second fix; PASS on base |
| `decision_tests.rs:99`, equality pass | FAIL with the deadline guard removed |
| `:118`, late failure | FAIL without guard |
| `:134`, timely failure and unmatched path | PASS without guard |
| `:146`, timely pass and slow printing | PASS without guard |
| `:153`, timeout with current rows | FAIL without guard |
| `:163`, focused failure | FAIL without guard |
| `:188`, snapshot | PASS without guard |
| `:197`, pending companion | PASS without guard |
| `:217`, real reasons | PASS without guard |
| `:244`, marker crossing | PASS without guard |
| `:266`, late failure text | FAIL without guard |
| `:289`, pathless wait | PASS without guard |
| `tests/status_wait/pace.rs:275`, reverse rekey | PASS with old pacing |

The main timing test was checked independently: old pacing starts at
2389 ms with a 5 ms wake slip, leaving no room for its asserted 111 ms
work. The source-only base probe adds only a constructor forwarding to
the old `Pace::new(true)`. The decision counterfactual removes only the
deadline guard. Reverse rekey uses old pacing with the candidate's other
code, so it proves a control, not a full-base run.

Initial setup attempts ran no useful checks: Cargo from the repository
root selected unsupported Rust 1.99.1; another command misplaced the
toolchain argument. Scratch probes needed dependency paths and an adjacent
runner bundle. Corrected commands produced the results above. The first
reverse-rekey probe failed fixture startup before exercising rekey; it
passed after providing that bundle.

Read, without rerunning, the four existing runs, all on the exact SHA:

| Run | Result at review cutoff |
| --- | --- |
| CI 51225124039 | SUCCESS, including lint, typecheck, build and bundle drift |
| Rust 51225123920 | Both Linux jobs SUCCESS; macOS still running |
| Parity 51225123810 | SUCCESS, all six jobs |
| Packages 51225123862 | SUCCESS, all four targets |

## Not checked

No full suite was started, locally or in CI. No local pnpm install, lint,
typecheck or build; exact-SHA CI supplies those results. The three ignored
9/62-reader and manual-group tests require pnpm dependencies and were not
run. Local runtime tests used Node 26.13.0; floor/order coverage was read
from CI. No installed-package, rollback, benchmark or live-checkout probe.
No macOS timing assessment. No changes below the requested range reviewed.
No push, installed Squeal change, live daemon change, guest, tag or release
operation. No fix wave required by this review.
