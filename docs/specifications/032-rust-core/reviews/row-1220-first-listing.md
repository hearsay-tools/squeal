# 032-1220: first recursive listing

FAIL ed06f948eb0bd3753c2e09efd1a87d4e8af7b1d6. One proven blocker. No should-fix or nit. Stopped at the first new wrong save, as requested.

## Verification

- `GIT_NO_REPLACE_OBJECTS=1` throughout. The prepared checkout was at `d9324486e7`. After pinning, `git rev-parse HEAD` gave `ed06f948eb0bd3753c2e09efd1a87d4e8af7b1d6`, matching the candidate. `git status --short` was empty. Base `e33e32e0183bfba429ee4fe4d2be26fa885dd7e8` (beta.260). Candidate CI: private material 52867654642 passed, no suite result listed.
- Run **52868164073**, probe commit `11c9ca714980bdded87c46f67e0a201d00987e72`, `review.rs` and the probe branch's `random-hunt.yml`. Two Linux jobs, separate targets, Node 26.13.0. Each checked out and printed its exact SHA above. `pnpm install --frozen-lockfile && pnpm run build && git status --short` exited 0 with no tracked drift on either. The probe then used the same head hunt fixtures on both, adding only test code and decision logging, no product edits.
- `cargo test --locked -p squeal-daemon --features dev-harness --lib --no-run --message-format=json-render-diagnostics`, then the built program with `hunt::review_first_walk --exact --ignored --nocapture`. Both printed `1 passed; 0 failed; 0 ignored; 0 measured; 1255 filtered out`. That means all six cases printed, not that any comparison passed.
- `squeal checks` listed zero test files. `squeal status --wait 60000` on the changed product and Vitest paths: `Named test files have no verdict`. The remote refused different installed dependencies. No local builds or tests requested.

## Invariant recorded before reading the tests

A first result belongs to the tree the producer actually saw. Every reachable listing must be held or independently proved, even for empty and ignored-only folders. Equal endpoints cannot exclude a transient name. Do not borrow completeness from a different root, link target, checkout, run or machine. New recursive scope must survive restart and reuse in another worktree. Compare the producer's names with disk, plain execution and stored results.

## B1 (proven): a temporary file on the test machine turns a failure into a current pass

`rust/crates/squeal-engine/src/outcomes/selection.rs:70-74`, called by `outcomes/report.rs:595-599`. D15 requires correctness and provenance. Line 73 now accepts a previously flat selection when the final tree is whole and link-free. Both sets of directory names are **local**. The machine proof in `assembly/remote/proof.rs` checks files and machine identity, not the names a recursive read returned. No local directory moved in this case.

Reproduce with the hunt's real Vitest runner, journal and separate machine directory behind its SSH stand-in (`guest-change`):

1. Track `walk/a/file`, ignore `*.out`. Settle a test that calls `readdirSync` separately on `walk` and `walk/a`. Both builds accepted the flat run at sequence 2.
2. Edit the same test to call `fs.readdirSync('walk', {recursive:true})` and fail unless it includes `a/extra.out`. After launch, a separate writer creates `walk/a/extra.out` **only on the test machine**. Let the test list, then remove the file before allowing the test to finish. Neither the file nor a link exists in the local tree.
3. Read the result decisions, join `known_states` to `checks`, `test_file_keys` and `results` at the current key, then run plain Vitest locally. The gates are open for retries and the plain run.

| Build | Recursive reads in order | Decisions | Current outcomes / cached outcomes | Plain |
| --- | --- | --- | --- | --- |
| Base | `[a,a/extra.out,a/file]`, `[a,a/file]` | 3 `Unstable []`, 4 `Accepted [Fail, Pass]` | fail, pass / fail, pass | fail |
| Head | `[a,a/extra.out,a/file]` | 3 `Accepted [Pass, Pass]`, no retry | pass, pass / pass, pass | fail |

Head stored both passes at `6efcf01d21c183729e37ffbefc737874779be51af4276dab0b900800b1075097`. Plain saw `[a,a/file]` on both. This is a new wrong save, not just an earlier one. The probe embeds scratch paths in the test, so keys are compared within each job, not across jobs.

**Repair:** withdraw the first-walk relaxation. Keep the launch tree requirement through key growth too. Add the gated machine case above. The existing remote assembly case changes the local tree, which is not the tree that moved here. A future relaxation needs evidence of the executing machine's listing through the read, not another comparison of local names.

## Controls and limits

- Identical trees: base refused once then passed, head passed on the first recursive run. Same transient edit locally: both returned `Stale` then `[Fail, Pass]`, matching plain Vitest.
- The probe's `mismatch` flag is **not reliable**. It checks for any pass, but a second passing row accompanies the failing check. The planted `control-fault` forced that comparison to say pass against a plain failure. It flagged it, but also flagged the correct local retry and base machine retry. The evidence above uses both raw rows and the decisions, not this flag.
- Pre-existing, not a second blocker: a persistent local ignored file absent on the machine yielded two passes despite plain failure on both builds (base after retry). A local empty child absent there gave `Stale` then two passes on both despite plain failure. These are not the transient B1 case.

## Not tested / next review

Stopped in step 1. No stable execution, full matrix of unheld, ignored-only or unreadable directories, creation during engine enumeration, durable adds before and after the read, directory churn, same-name replacement, renames or case changes. No partial parent/child coverage matrix, `withFileTypes`, recursive `opendir`, glob, imported helper, overlapping roots, nested repository, submodule, `node_modules`, `.git`, mount or link probes.

No post-save edits, restart or second-worktree reuse. No four-seed random run or planted **product** fault. The `only` argument went to the probe workflow, not the random test. No keying, listing, outcomes or assembly targets, Node 22.19, lint, standalone typecheck, full suite or benchmark. Recheck the retained changes on their own SHA.
