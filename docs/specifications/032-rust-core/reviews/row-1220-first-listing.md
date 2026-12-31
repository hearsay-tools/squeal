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

## Re-review: keep the two refusals, drop the relaxation

PASS 23f23227236163ca8fe004315bfa093aa6927b2b. B1 closed. Zero new blockers, should-fix items or nits. This verdict covers only the four commits on `e33e32e0183bfba429ee4fe4d2be26fa885dd7e8`.

### Verification

- `git rev-parse HEAD` matched the candidate above. `git status --short` and `git diff --check` against base printed nothing. Private material 52870280467 was pending at inspection. No full CI result listed. `squeal status --wait 60000` at `23f23227 + 0` again reported no verdict, same dependency refusal.
- Linux run **52870445717**, probe commit `d1cdadbbf2e0ae0db0f382c8e722afbd411490a3`. Two jobs printed the pinned SHAs, Node 26.13.0. Same install, build and test commands as above. No build drift. The same test-only probe and decision logging ran against each product. Each printed `1 passed; 0 failed; 0 ignored; 0 measured; 1255 filtered out`. The comparison now requires nonempty current rows, matching cached outcomes at their key, and **all** checks passing for a file pass. Inverting the verdict on a copy of the rows was detected 12/12 times per build. No product mutation.
- Read all 24 cases. Head matched plain Vitest **12/12**. Base matched **8/12**. Each accepted `P` below had `[Pass, Pass]` in current and cached rows. `F` had `[Fail, Pass]` in both. `U` = `Unstable []`, `S` = `Stale []`. Each letter is one recursive run after the flat warm-up (one run locally, two on the machine).

| Case | Base | Head | Plain |
| --- | --- | --- | --- |
| `guest-change` (B1) | U F | U F | F |
| `same` | U P | U P | P |
| `local-change` | S F | S F | F |
| `guest-change-file` | **P** | S F | F |
| `same-file` | P | S P | P |
| `local-change-file` | S F | S F | F |
| `link-file` | **P** | S F | F |
| `link-constant` | U P | U P | P |
| `link-fresh` | P | S P | P |
| `guest-fresh` | P | S P | P |
| `guest-change-fresh` | **P** | S F | F |
| `link-file-fresh` | **P** | S F | F |

B1 again saw `[a,a/extra.out,a/file]`, then `[a,a/file]` on retry. With an additional read of tracked but previously unheld `other0.txt`, base saved the first pass. Head rejected sequence 3 and saved the correct failure at 4. For `link-file`, `walk/a/l` pointed to `../../far`. The writer removed ignored `far/witness` and `far` after the test saw `[a,a/file,a/l,a/l/witness]`, leaving the link alone. Base saved the pass at 2. Head refused at 2 and saved the failure at 3 after seeing `[a,a/file,a/l]`, matching plain execution.

### Why the retry can settle

- `outcomes/selection.rs:66-71,287-290,305-317` keeps the base two-root check. The machine guard now vetoes growth whenever the recursive roots differ, even with no new folder. Local growth can only lose roots relative to base: it drops newly claimed roots with a link, not roots already held. `listing/trees.rs:128-134` records a link to a file or a missing target. A directory link still prevents a whole tree. No wider acceptance, new stored key input or scheduler change.
- `keying/observed.rs:423-424` unions recursive roots separately from file paths. Once the same whole tree is learned, reading a different stable file does not reset that proof. A permanently dangling link listed on every attempt (`link-constant`) settled on the second recursive run in **both** builds, three runs total. The `fresh` variants read `other0.txt`, then `other1.txt` on retry. Head settled on the second recursive run in all four, one more than base, not an endless refusal. That extra run is the intended cost. The two wrong base passes with fresh reads became failures.
- This is not a guarantee for a different root each time or a link that still leads to a directory. The latter was already incomplete on base. The scheduler still rests after three counted refusals (`squeal-scheduler/src/rest.rs:17,74-86`). The persistent machine differences above are not repaired by withholding just the first run.

Not run in this bounded re-review: the random seeds, standalone engine targets, stable, Node 22.19, lint, separate typecheck, benchmark or full suite. No release claim.
