# 015 The code squeals: complexity, coverage and CRAP per function

## Problem

Squeal tells an agent when a test changes state. It tells the agent nothing about the code itself. An agent can make a function much more complex, or add a branchy function that no test runs, and every test still passes. Squeal then says "no known failures", and the risk is invisible until a reviewer reads the diff.

The vision expects this: "Tests are the first check type, not the last." The same transition model fits other signals that flip between states and are tied to a revision. The human (2026-10-23) asked whether Squeal could calculate cyclomatic complexity (CC), coverage and the CRAP score, share them between worktrees, keep them opt-in, feed the agent on the fly and give details on demand: "the code can squeal as well, not just tests".

The research (`research/coverage-collection.md`, `complexity-and-crap.md`, `agent-feedback.md`) found it feasible:

- CC costs 2 to 4 ms per file, needs no test run, and depends only on the file's bytes.
- Coverage from Squeal's own runs costs about +8% CPU per run (wall time within noise).
- CRAP needs one more rule: it stays pending until every test that covers the function has a current result.

## Goals

Wave 1, complexity (the human, 2026-10-23: complexity first):

1. Off by default. With `complexity.enabled` unset or `false`, Squeal counts nothing, creates no code store and writes nothing new to the store, and every delivery, status and exit code is byte-identical to the release before (D1).
2. When it is on, every function in the included files has a known complexity state, `pass` or `fail`, with the revision and blob it was counted at. Squeal's count equals ESLint's `complexity` rule (classic variant) on every `src/` file of this repository, and radon's on the research's Python corpus (D3).
3. A function that goes over the threshold, or a new function that starts over it, is delivered the way a test failure is delivered. A function that goes back to the threshold or under it is delivered as a recovery. A change of the count while the function stays over is quiet (D5, D6).
4. A registration shows the number of functions over the threshold and the command that lists them, never the list (the human, 2026-10-23, "don't flood the agent") (D6).
5. The first edit in a session to a function that is already over, and that leaves it over, delivers one line about it, once per session (D6, its own row).
6. A move or a rename that keeps the function's body keeps its state and delivers nothing (D2).
7. Complexity never denies a tool call, never counts in `Known failures`, and never blocks Stop, unless `complexity.blocking` is `true` (D7).
8. Cost: the counter runs only on files a revision changed. A changed file costs at most 5 ms at the median and 20 ms at p95 on this repository's files. The first count of this repository's included files takes at most 5 s of CPU. A second worktree at the same files counts nothing again, because counts are shared by blob through the code store (D4).

Wave 2, coverage and CRAP (after wave 1's dogfood):

9. With `coverage.enabled`, Vitest runs that Squeal makes anyway collect coverage per test file through a provider of Squeal's own. There is no extra run, the project needs no package, and Squeal writes no report. On the research's 30-file sample the CPU is at most 10% above coverage off, and the wall time is within noise, both recorded with the load (D8).
10. A test file that can read V8 coverage itself gets no coverage, and status names it (the human, 2026-10-23, "skip and name") (D8).
11. Each function has a CRAP state and a "no test runs it" state. Each is `pending` until every test file that loads the function's source has a current result with a coverage record, and `unknown` when one of those files can have no record (D9).

Wave 3, edit reach (approved by the human 2026-11-07; D11):

12. `squeal reach` ranks the files whose edits re-run the largest share of the user's own suite. It names the path each reach takes and gives one suggestion per entry. It reads the stores only: no test, no daemon, no write (D11).
13. With coverage records, it splits each file's reach into test files that call the file, load it only, or do not load it. It also lists the test files that load the most code they never call. Without records, it says that part is unknown (D11).
14. With no run history, or with coverage off, it proposes the exact command and its cost and starts nothing (D11).

## Non-goals

- Line-level test selection. The research measured 71% fewer runs on a 30-file sample. It is measured on the full suite after 015's coverage records are in the store, and 011's non-goal "Per-test closures from runtime coverage" stands until then (the human, 2026-10-23).
- The istanbul provider: +28% wall time, and tests can see it (`coverage-collection.md` Q4, Q5).
- Coverage reports (HTML, lcov, clover), project totals in a push, and patch coverage percentages. A project that wants them keeps its own `vitest --coverage`.
- Cognitive complexity. CRAP is built on CC, and SonarSource's own paper says CC measures testability (`complexity-and-crap.md` 1).
- Coverage under pytest. The research found it feasible (`coverage-collection.md` Q3); it is a later row. Coverage under node:test is built (D8, row 015-86; amended 2026-10-26). Complexity counting covers Python from wave 1, since it needs no runner.
- Coverage of code that tests reach only through a child process. Such a function reads "no test runs it". Collecting it would be visible to tests (`coverage-collection.md` Q5, Q6).
- Languages other than TypeScript, JavaScript and Python.

## Design

### D1. Policy

New keys in `squeal.config.json` (011 C10):

| Key | Default | Meaning |
|---|---|---|
| `complexity.enabled` | `true` | Count CC per function and keep its state. Default `true` since 2026-10-26 (the human: on for everyone while the human tests it; revisited after 015-14 part B); was `false`. |
| `complexity.threshold` | `20` | A function fails when its CC is above this. 20 is ESLint's default `max`. At 20, crossings happened in 5% of this repository's last 300 commits, and at 10 in 16% (`complexity-and-crap.md` 8). |
| `complexity.include` | every file Squeal sees with a supported extension | Globs. Supported: `.ts .tsx .mts .cts .js .jsx .mjs .cjs .py`. |
| `complexity.exclude` | `["**/dist/**", "**/build/**", "**/vendor/**", "**/*.min.js"]` | Globs. A project's list replaces the default. |
| `complexity.maxFileBytes` | `524288` (512 KiB) | A larger file is not counted; D6 tells the session once when it edits one. |
| `complexity.blocking` | `false` | D7. |
| `coverage.enabled` | `true` | Wave 2, D8. Needs `complexity.enabled`. Default `true` again since 0.1.373 (commit `410393d85`, 2026-10-28, "fix: enable coverage by default"; recorded 2026-11-06 from research `issue-155.md`); `false` from 0.1.361 (the human, 2026-10-26, after 015-14 part B: "OK, off by default for now"; row 015-89) until then, and `true` from 0.1.341 before that. A project turns it off with `"coverage": { "enabled": false }`. |
| `coverage.untested` | `true` | D9's `untested` check (a function no test runs). Needs `coverage.enabled` (2026-10-26, the human). |
| `coverage.exclude` | `[]` | Globs. A matched file keeps its complexity, but gets no `crap` or `untested` state. This repository sets `test/**` (2026-10-26, the human, 015-58). |
| `crap.enabled` | `true` | D9's `crap` check. Needs `coverage.enabled` (2026-10-26, the human). |
| `crap.threshold` | `30` | Wave 2, D9. Savoia's threshold and php-code-coverage's default. |

A check switched off, or a file newly excluded, loses its states with one summary line, as a threshold change does (D6, **A summary**). `coverage.untested` or `crap.enabled` set while `coverage.enabled` is off does nothing, and status says so once. Both thresholds and the size limit are the project's to set; the defaults are the starting numbers (the human, 2026-10-23). These are never counted: test files (any file a runner lists), files under `node_modules`, files git ignores, and files over `complexity.maxFileBytes`. A file is a test file when the runner's last successful listing names it; a file never counted waits until a listing covers the revision that changed it (D4, **A file not listed yet**; amended 2026-10-25, 015-52). The watcher already gives Squeal the set of files it sees (011 C2).

A policy change that alters the counted set or the states (threshold, include, exclude, a new counter version) re-counts the files that need it. It delivers one summary line, never one transition per function (D6).

A malformed JSON save keeps the last good `complexity`, `coverage` and `crap` settings, beside the retained runner projects (011 C10). Restoring the same good config must not re-key checks, run them again or change CRAP verdicts through default settings. A valid coverage change still re-keys the affected checks (015-87; amended 2026-10-27).

### D2. A function's identity

A code check is identified by `(relative path, qualified name, occurrence)`:

- **Qualified name**: the chain of enclosing classes and functions plus the function's own name: `Ledger.settle`, `createDelivery.deliver`.
- **Anonymous functions** (38% of the functions here) are named by the call they are passed to, inside their parent: `createDelivery.deliver.<transaction>`. If the function is not an argument, the name of the variable or property that receives it is used.
- **Occurrence**: the 0-based index among functions in the file with the same qualified name, in source order. 1.1% of the functions here share a name.
- **Body hash**: the hash of the function's text with whitespace normalised. It is not part of the identity. It follows a move or a rename.

**Moves and renames.** When a revision removes a function and adds one with the same body hash, the new check takes over the old one's state and every delivery view's entry for it. The two may be in the same file or in different files. Nothing is delivered. The research found 33 of 113 "new" functions were such moves (`agent-feedback.md` 4).

A function that is moved and edited in one revision reads as a removed check plus a new one. That is an accepted limit. An edit to the call text renames an anonymous function the same way.

A removed check whose last delivered state was `fail` is delivered once as resolved: "no longer in the code". This follows 011 C5's rule for a retired failing test.

Code checks are their own kind beside `CheckId` (`src/core/types/check.ts`), never a member of it. They have no run, re-run, retry, held failure, inherited confirmation or checkpoint, and they share none of the scheduler's paths (011 C4). Wave 0 settles the types.

### D3. Counting

The counter is `web-tree-sitter`, which every plugin already ships for pytest (007 D4), plus the `tree-sitter-tsx` grammar (+1.45 MB per plugin). That one grammar parses `.ts`, `.tsx` and `.js` to the same counts as the TypeScript grammar on all 605 `src/` files (`complexity-and-crap.md` 2). Python reuses the shipped `tree-sitter-python` grammar.

Each function starts at 1 and adds 1 per decision point, by ESLint's classic `complexity` rule for TS and JS:

- `if`, loops, `for…of` and `for…in`;
- each `case` with a test;
- `catch`;
- the ternary operator;
- the logical operators `&&`, `||` and `??`;
- `?.` member access and calls;
- default parameters and destructuring defaults;
- logical assignment.

Python follows radon's rules (`complexity-and-crap.md` 1). A nested function is its own function, and its decisions are not its parent's.

The grammar's `.wasm` is copied into each plugin's `dist/` like the Python grammar (`src/harness/build.ts`). `COUNTER_VERSION`, a small integer, moves when a counting rule or a grammar changes, so that stored counts are never reused across a change of meaning.

`tree-sitter-tsx` 0.23.2 reads `import("x")` in a type argument, as in `f<typeof import("x")>()`, as a comparison. The TSX parse input replaces each such `import("…")` with underscores of the same length, so every offset holds. Names and body hashes read the file's own text, never the parse input (amended 2026-10-24, 015-29, `COUNTER_VERSION` 3).

`?.`, `??` and defaults make up 31% of the functions at CC 10 or more here. They are counted, because that is the number ESLint and the peer tools show. Open question 1 records the choice.

A file that does not parse completely has an `unknown` state for each function in its error ranges. It is named in `squeal code`, and it delivers nothing.

### D4. Storage and the daemon's pass

**The code store.** Code data lives in its own SQLite file beside the store, `<common-dir>/squeal/code.sqlite`, with its own `user_version`. It is created only when the policy is on, so with the policy off nothing on disk changes (goal 1). The main store's schema stays as it is: it has never been raised, and a raise would make every older daemon of the repository exit and every older hook report "status unavailable" (011 C7). The code store follows C7's rules otherwise: WAL, busy retries, reads without writes for `status` and `squeal code`, and retention.

**Indexes after version 1** (amended 2026-10-25, row 015-44). An index that only adds a read path arrives at open, not as a migration. An opener that may create the file looks for it in `sqlite_master`; when it is absent, it takes the write lock, looks again, and makes it. `user_version` stays, so a daemon that predates the index keeps the store, and SQLite keeps the index current on its writes. A store that has the index opens with no write lock. A reader never makes it and reads the same answers without it, more slowly. No column is added to an existing table under an unchanged `user_version` (011 C7, as amended by spec 016). The first index is `coverage_stored (result_key, provider_version, recorded_at)`, which gives a record's stored time without its blob.

**An additive table after version 1** (015-85, 2026-10-27). Writable open makes `coverage_parts` and its indexes under the same lock-and-recheck rule as the indexes above, with `user_version` unchanged. No existing table gains a column. A part is identified by the SHA-256 of its provider version, source path, source blob and exact coverage data; equal blobs with different hits remain distinct. Part ids are never reused. A record remains one row at its original key, with the same monotonic stored time, and atomically stores a manifest of its parts. The manifest lists every source path as unread for pre-change decoders, so older daemons read those sources as unknown rather than inventing coverage. New readers accept both full legacy records and manifests. A part is kept while any retained record references it, including records at live keys older than the retention period; otherwise it ages out after the retention cutoff. A missing or invalid part is unread, never evidence that no test ran the source. Read-only open makes no schema object.

**Counts.** Counts are stored by `(blob id, language, COUNTER_VERSION)`, the blob id being 011 C3's file hash. Each entry holds the file's functions: identity, range, body hash, CC and the count of decision points by kind. The entry depends on the bytes alone, so every worktree shares it through the code store and nothing is counted twice. Retention follows C7: an entry that no worktree's current file uses, and that no kept complexity state was judged on, is pruned with old results (amended 2026-10-24, 015-17; 2026-11-26, 021-38: only a complexity state's blob names a count a pass reads, so a crap or uncovered state no longer keeps one).

**States.** The per-worktree known state of each code check is: state, value, threshold, the revision and blob it was counted at, and the revision it last changed state. Changes of state are recorded as transitions, as 011 C5 records them for tests.

**The pass.** On each revision the daemon counts the included files the revision changed (011 C2), after looking each blob up in the store. It runs in the daemon process, outside the scheduler's lanes, and takes no test permit (011 C10). A count the counter fails on is tried again 5 s and then 60 s later, three times in all, then not until the file's blob changes or a daemon starts; meanwhile the file keeps its last judged states. A grammar load that failed is made again at the next count (amended 2026-10-24, 015-18).

A failed edit's count keeps the threshold it was made under. When a retry succeeds after a threshold change, a function's transition is recorded only when its outcome is the same at the current threshold, at the threshold of its stored state and at the edit's. A crossing that only the threshold change made is not told; the policy change's summary line already told it (amended 2026-10-24, 015-31, from review 0.1.293-r2 N1).

A revision with more than 200 changed files, for example a pull or a checkout, is counted in slices. Between slices the daemon serves requests and starts test tiers. Hooks read only the store; tree-sitter's 30 to 50 ms start happens once per daemon.

**A file not listed yet** (amended 2026-10-25, 015-52 with repair R11, agreed with 011). The runner's listing is the one owner of "this file is a test file". The scheduler records each successful listing as the fact `listing.<worktreeId>`: the newest revision through which every test file is listed, and the count listed. It writes the fact in the same transaction as that revision's runner part and calls `onListed` after the commit. A failed listing, an install wait or a refinement after an error writes no fact, and a missing fact means none is listed. The pass holds a file it never counted while a revision after the listed one changed it. While any file waits, removals wait too, so a move is matched in one pass (D2). A recount waits while a file would be held. A counted file that a runner lists later leaves with nothing told. Held files survive a restart in the code meta record `listed:<worktreeId>`. Cost: a new source file is counted only after its revision is listed. While the listing stays broken, files never counted and every removal wait, so a deleted file's stored failures can stay visible, a recount keeps the old policy and a new worktree stays uncounted; edits to counted files go on unless a recount is due.

**A quiet pass in parts** (amended 2026-10-25, 015-48). A first count or a recount reads, judges and writes its states 32 files at a time, at most 25 ms a part with a turn of the event loop between parts. The parts are staged under a second worktree id that no real worktree has, then one transaction makes them the worktree's states, so a reader sees the old states or the new ones, never a mix. Each such pass first deletes what an earlier pass left staged. When another daemon's prune removed staged rows, the same transaction writes the whole set at once. When the recount removed functions, their crap and uncovered states are deleted in a turn of their own before the switch, so the switch deletes only complexity states; for that turn a reader sees the old complexity states without them (amended 2026-11-26, 021-38). The coverage step runs in a turn after the pass, and the switch takes a turn of its own. An edit pass over more than one part, a pull included, does the same (amended 2026-10-26, 015-55): moves are matched over all its files first, then its parts are judged and staged, and one transaction switches the moves, the states, the edit marks, the transitions, the pulled record and the meta. Staged transitions take new ids at the switch, so the history still reads oldest first. An edit of up to 32 files keeps its one transaction. A commit that runs a WAL checkpoint still waits for its disk syncs on the daemon's main thread (015-56).

**The first count.** It runs at the first start with the policy on, and over the files that lack a count after a policy change. It is counted the same way, and status reports `counting: N of M files` until it is done.

### D5. States and transitions

A complexity check is `pass` when its CC is at or under `complexity.threshold`, and `fail` when it is above. A file Squeal has not counted yet has `pending`, and a parse error gives `unknown` (D3).

Complexity never waits for a test (the human, 2026-10-23). It depends on the file's text alone, so whether the tests pass or fail, or have not run, does not change it. A revision's counts are ready within milliseconds and are delivered at the next delivery point, usually the hook of the edit that made them. `pending` means only that Squeal has not counted the file yet. The wait for test results applies to CRAP and "no test runs it" (D9), which depend on coverage.

011 C5's transitions apply:

| Change | Transition | Delivered |
|---|---|---|
| A new function, over the threshold | first-seen fail | yes |
| `pass` to `fail` | `PASS -> FAIL` | yes |
| `fail` to `pass` | `FAIL -> PASS` | yes |
| `fail` to `fail`, the count changed | none | no; the first edit in a session, once (D6) |
| A function removed while `fail` | resolved, "no longer in the code" | yes, once |
| A move or rename with the same body | none | no (D2) |
| A threshold or include change | none per function | one summary line (D6) |

The fingerprint of a code failure is its rule and threshold, never its value. So 70 becoming 69 is no news (`agent-feedback.md` 4).

### D6. What the agent sees

**Registration.** One line, only when the feature is on: `Complexity: 62 functions over 20; squeal code lists them.` While the first count runs: `Complexity: counting, 340 of 600 files.`, and before it starts in a new worktree: `Complexity: counting has not started.`, never `0 functions over` while the worktree's first count has not ended. A session that registered before that count ends gets one `Complexity counted:` line when it ends (amended 2026-10-24, 015-35). No function is listed. The consumer's view is seeded with every failing state, as 011 C5 seeds test states; a function with no view row reads as passing, and a function that passes leaves the view. Each failing function is marked as told by count only. A change at or before the revision the session counts from is taken into the view by count and never told: that revision is the registration's, or the next one when it is the daemon's start scan and the registration was not scanned, so a change made while no daemon ran is not the session's. The same holds where a parked session resumes: the daemon's start scan after the resume is not the session's, and its own changes from before the pause stay its own (amended 2026-10-24, review 0.1.290 B1, repair R1). SessionEnd drops the session's view rows, and a session sweep drops those of departed consumers (amended 2026-10-24, 015-20). While coverage is on and squeal.config.json configures a project of a runner whose runs give no coverage records, the line ends with one sentence: `Complexity: 62 functions over 20; squeal code lists them. Coverage comes from Vitest, node:test and Jest runs only; functions that only pytest tests run read not measured.` It comes only at registration; no later delivery names or counts these sources (amended 2026-10-26, 015-75, the coordinator's decision after the human's "maybe it should say it once"; runners amended 2026-10-26, 015-86; 2026-11-27, 028-08).

**A change.** A code transition is delivered with the test transitions of the same delivery, in the same FAIL and PASS block format:

```text
FAIL complexity: selectTier (src/core/scheduler/tiers.ts:120) is 23, over 20 (ESLint rule)
PASS complexity: selectTier (src/core/scheduler/tiers.ts:120) is 18, at or under 20
```

**One function, several changes** (amended 2026-10-26, the human). A delivery shows only what changed. When it holds changes of two or more checks of one function, they share one block: the function and its place on a line of their own, then one line per changed check, each with its own status. A function with one changed check keeps one line. Checks that did not change are not shown; the closing count line and `squeal code` hold them.

```text
relist (test/keys/validity/harness/assemble.ts:150):
- FAIL untested: no test runs it in the test's own thread; 5 test files load this file. Squeal does not measure worker threads or child processes.
- FAIL CRAP: 42, over 30 (complexity 6)
```

A delivery holds at most 5 code transitions in full. The rest become one line: `and 14 more complexity changes; squeal code --changed lists them.` A test failure is always listed before a code transition.

**The first edit to a standing failure** (goal 5; its own row so it can be dropped if it proves complex). The counter knows which functions' own text a revision changed: their body hash moved and their identity stayed. A consumer is told about such a function once, in full, when all of these hold:

- the function is `fail` before and after the revision;
- the consumer's view holds it as told by count only.

The view entry is then marked told in full. Later edits to the function in that session are quiet until its state changes. A revision that moves `HEAD` (a pull, merge, rebase or checkout) marks no edit for a file whose bytes are its blob at the new `HEAD`; a `FAIL` from it is still delivered, and a `PASS` as the next sentences say (amended 2026-10-24, 015-19, 015-38). While a merge, cherry-pick, revert or rebase is under way (`MERGE_HEAD`, `CHERRY_PICK_HEAD`, `REVERT_HEAD` or `REBASE_HEAD` exists, or `rebase-merge/` or `rebase-apply/`), a file whose bytes are its blob at a commit the operation brings marks no edit: each `MERGE_HEAD`, `CHERRY_PICK_HEAD`, `REBASE_HEAD`, the parent of `REVERT_HEAD`, and, during a rebase, `HEAD` (amended 2026-10-24, 015-34). **A recovery git brought.** A `PASS` or `RESOLVED` of complexity, `crap` or `uncovered`, for a function the consumer's view holds by count only, is taken into the view by count and not told when git brought the last change to the function's file up to the transition's revision: a file whose bytes are its blob at the new `HEAD` or at a commit an operation under way brings, or a file gone at such a commit. A `FAIL` from git is told, and so is a `PASS` or `RESOLVED` for a function told in full (`FAIL` or `STILL FAIL`) or brought by the session's own edit to the file. `crap` and `uncovered` are judged when coverage arrives, so a test the session writes later that makes such a function pass is not told either: the session never heard that it failed (amended 2026-10-24, 015-38, the human's option (a)). After a `FAIL` told in the session, the next edit that changes the function and leaves it over is told once as `STILL FAIL ... is 22 after the edit, over 20`; later edits that stay over are quiet until its state changes. Every `STILL FAIL` line ends with `Squeal stays quiet about it until it is at or under 20, and squeal code <path> shows its count.` (amended 2026-10-24, 015-21, the human's choice). The rule holds for `crap` and `uncovered` (amended 2026-10-24, 015-40). They are judged when coverage arrives, so the coverage step marks the edit: a function the complexity pass marked edited after the measure's last judgement is marked edited for the measure, at the complexity edit's revision. A body git brought is no edit here either, and a recount's judgement marks none. Such a line ends with `squeal code <path> shows its CRAP.` or `shows its coverage.`, and a delivery's title counts these functions once each: `1 function still failing a code check`. With complexity only, the title stays `1 function still over the complexity threshold`.

**The other side.** A delivery with news of one kind ends with at most one line about the other kind, only while that kind has something standing for the session (amended 2026-10-24, 015-27, the human's choice):

- Test news (any test entry) ends with `Code: 2 functions over 20 that this session was told about; squeal code --told lists them.` while a function told to the session in full (`FAIL` or `STILL FAIL`) is still over. A function the view holds by count only is not counted. The `crap` and `uncovered` states told in full that still fail are counted too, each measure apart, and a measure with none is left out: `Code: 2 functions over 20, 1 over CRAP 30 and 1 untested, that this session was told about; squeal code --told lists them.` (amended 2026-10-24, 015-40; `untested` 2026-10-26, wave 12). It also comes while a file the session changed is not judged (**A changed file not judged**, below; amended 2026-10-25, 015-49).
- Complexity news with no test entry ends with `Tests: 3 known failures; squeal status lists them.` while status's `Known failures` is above 0. A failure that waits for its rerun after an edit is not counted.
- Neither line comes at registration, which gives both, or with the policy off. Stop's full text has no test line, as it already ends with `Known failures: N`. The idle waiter reads the told count only when it has test news. The code tail is sent once per consumer when its summary changes (015-84, 2026-10-27), rather than with every test delivery. Compare standing counts and thresholds plus the identities/reasons of changed files not judged, so an equally sized but different not-judged set is new evidence. Absence at a test-news delivery clears the signature; a later recurrence is sent. A summary that goes and returns between two test-news deliveries is unchanged at those delivery boundaries. File sizes alone are not in the signature; maxFileBytes is part of the not-judged reason. Resume retains it. Registration and ordinary read/format operations do not consume the tail. `codeLines`, `codeChanges`, and `codeTitleWords` retain their signatures and output for identical news; lint stays beside code with its own formatter and cap.

**A file too big to count.** The first time in a session that an edit changes an included file over `complexity.maxFileBytes`, the session gets one line: `src/big.ts is 600 KiB, over the 512 KiB limit; its functions are not counted.` Later edits to it in that session are quiet. A first count, a recount or a resumed session tells no such line for a file the session did not edit, and a resumed session keeps what it was told (amended 2026-10-24, 015-36). Whether an edit is the session's is decided by the edit's own revision, which a later recount keeps (amended 2026-10-24, 015-39). `squeal code` lists every such file.

**A changed file not judged** (amended 2026-10-25, 015-49, issue #96, the human's option (a)). A count must not read as if every changed file was checked. While a file the session's own edit changed is not judged, because it is over `complexity.maxFileBytes` or could not be counted, the test-news line above names it. The session's edit is decided as for the too-big line (015-39). The line names at most 3 such files, the newest edit first, each with its reason, and counts the rest: `Code: 2 functions over 20 that this session was told about; 1 file this session changed is not judged: packages/cezar/src/workflows/run.ts (572 KiB, over the 512 KiB limit); squeal code --told lists them.` With no function told over, the line still comes: `Code: 4 files this session changed are not judged: a.ts (600 KiB, over the 512 KiB limit), b.ts (could not count), c.ts (530 KiB, over the 512 KiB limit) and 1 more; squeal code --told lists them.` It comes at the next test-news delivery after this summary changes, once for each changed snapshot (015-84). A file leaves the line when it is judged (it shrinks under the limit, or a count succeeds) or is deleted. A file the session did not edit is never named. Whether a file over the limit is counted does not change.

**A summary.** A policy change, or a counter version that changes states, delivers `Complexity threshold is now 15: 117 functions over; squeal code lists them.` and re-seeds the views by count. A `crap.threshold` change delivers `CRAP threshold is now 25: 40 functions over; squeal code lists them.` and re-seeds the views by count, once the coverage step has judged every ready file at the new threshold; a file that waits for its records keeps its last judged states. Coverage starting, or switched off and on, tells none (amended 2026-10-24, 015-40).

**Status.** `squeal status` shows one line under the test lines: `Complexity: 62 functions over 20, 2 since this session started; squeal code lists them.` `--json` adds `code: { v: 1, threshold, over, sinceRegistration, pending, unknown, files, uncountable? }`. A file whose attempts are spent is in neither `done` nor `total` of `counting: N of M`, so counting ends when only such files remain; `uncountable` counts these files and the line adds `; N files could not be counted`. `squeal code` lists such a file under `Not judged:` as `unknown: could not count (<error>)` and does not wait for it (amended 2026-10-24, 015-18).

**Details on demand.** These come from a new command, `squeal code`:

```text
squeal code [<path>...] [--changed | --told] [--json]
```

- With no path, it lists every function over the threshold, newest first by the revision at which it went over. Each line gives the location, the CC, its decision points by kind and the revision.
- With paths, it lists every function in those files with its CC, over the threshold or not. A function that only runners without coverage records leave `unknown`, and that no current record proved, reads `not measured: pytest gives no coverage`, with no CRAP value; a function a current record proved keeps its states and evidence beside such a loader (review 0.1.354 B1). Without paths, a file with no proven state counts as `1 file not measured: pytest gives no coverage` (amended 2026-10-26, 015-75; the runner named since 015-86).
- Files not counted (too big, parse errors) are listed after the functions, with the reason.
- `--changed` keeps the functions whose state changed since the consumer registered.
- `--told` lists the functions over the threshold that the session was told about in full: the same read as the test-news line above, so the two agree. Its coverage part lists the `crap` and `uncovered` states told in full that still fail; it has none when no such state is (amended 2026-10-24, 015-40). It also lists, under `Not judged:`, the files of **A changed file not judged** with the same reasons, all of them and no other file (amended 2026-10-25, 015-49). In a shell with no session registered here (Pi, a terminal) it lists those told to any registered session, and says so. `--told` with `--changed` exits 2 (015-27).
- `--json` gives a versioned shape. The command reads the store and needs no daemon, like `status` (011 C6).

### D7. Blocking

A code failure never denies a tool call: `interrupt.onRegression` (002) applies to tests only. It never counts in `Known failures: N`, and it does not block Stop.

With `complexity.blocking: true`, Stop's completion check (011 C8) also counts each code check that went to `fail` since the consumer registered: complexity, and `crap` and `uncovered` while the coverage step judges here. A function that was already failing at registration never blocks. With complexity only, the reason reads as before. With a coverage measure among them it names each function once, with what it went to `fail` on: `Squeal policy complexity.blocking is on and 2 functions went to fail since this session started: sel (src/a.ts:4) over complexity 20, hot (src/a.ts:1) over CRAP 30 and untested. squeal code --changed lists them.` (`untested` amended 2026-10-26, wave 12.) The status line's `since this session started` stays complexity only (amended 2026-10-24, 015-40).

### D8. Coverage from Squeal's runs (wave 2)

With `coverage.enabled`, the Vitest adapter (013) passes `coverage: { enabled: true, provider: "custom", customProviderModule: <Squeal's own>, reporter: [], reportsDirectory: <the daemon's temp directory> }` to `createVitest`. In all other cases it passes `coverage: { enabled: false }`, so a project's own coverage setting never acts in Squeal's runs (row 013-07, which lands first).

**The provider.** Its worker side starts and takes V8 precise coverage through `node:inspector`, as `@vitest/coverage-v8` does. Its main side keeps each batch's payload and writes no report. Vitest gives one payload per test file while files are isolated (`coverage-collection.md` Q1). The provider ships in each plugin's `dist/coverage/`. A daemon that cannot find it runs without coverage and notes it once at start.

Amended 2026-10-26 (013-08, 013-09): before a coverage-on instance runs, each Vite server, including a project's separate server, allows the provider file by its path and real path in `server.fs.allow`. Existing entries and `fs.strict` stay. This permits client environments such as jsdom to load the provider outside the workspace. Vitest 4.1.10 omits the report directories from its worker calls. The provider then reads them from `globalThis.__vitest_worker__.config.coverage`, writing payloads under `<reportsDirectory>/.tmp` when no payload directory is given. Explicit directories from Vitest 5 keep precedence. The inspector and isolation exclusions below apply to both call shapes.

Amended 2026-10-26 (015-70): a run whose workers cannot load the provider (Vitest's `Failed to load custom CoverageProviderModule from <provider>`) crashes once. Coverage then stays off for every Vitest instance of the daemon, fast and slow, until the daemon restarts; a policy change does not turn it back on. The daemon gives one note, which names the first failure's cause (amended 2026-10-26, 015-72); each failed run still reports its own cause. The projects whose keys held coverage re-key as at a policy change of `coverage.enabled` (015-11), so their files get verdicts on the next run without an edit.

**Keys** (amended 2026-10-24, 015-11). A coverage-on instance's key holds `{ provider: "squeal", version: COVERAGE_PROVIDER_VERSION }` in place of the coverage block, never a path. Turning coverage on re-keys every Vitest check once, and so does each raise of that version: those results gain a record. With coverage off the keys are byte-identical to before. A coverage-on node:test project's `resolvedConfig` holds the same marker, so turning coverage on or off re-keys its checks once; a project under `--test-isolation=none` holds none (amended 2026-10-26, 015-86).

**node:test** (amended 2026-10-26, 015-86, the human's "node:test: A. Build, same switch"; `research/node-test-coverage.md`). With `coverage.enabled`, each node:test file's run sets `NODE_V8_COVERAGE` to `<logDir>/cov-<i>`, made before the spawn. The recorder, the test file process's first `--require`, deletes it from `process.env` where the runner set `NODE_TEST_CONTEXT`, at the test file's entry, after the project's preloads: a loader a preload starts, such as tsx, keeps the text it read in its maps, and the test file, a process it spawns and a thread it starts never see the variable and write none (review 0.1.358 B1). A project's own `NODE_V8_COVERAGE` is never deleted. The recorder names its pid in the directory, and the record is read from that pid's main-thread file alone. Each script under the worktree and outside `node_modules` is a source. Under a loader it is mapped through Node's `source-map-cache` map over its line lengths, closing punctuation read at the mapped source, and its blob is that of the map's `sourcesContent`; a map without that text leaves the source `unread`, never read from disk. Without a map of its own, it is the file as V8 ran it, read when mapped. A file whose closure or whose project's preloads import `node:inspector` or `inspector` runs without coverage, with a note; so does a project under `--test-isolation=none`, as an `isolate: false` project, since its tests run in the `node --test` process. A file that completed before a deadline keeps its record, as it keeps its result. The cost measured +18% CPU per node:test file at loads 15 to 23, and about 20 ms of one thread per file to map; the loader's kept text adds about 3% to the payload.

Amended 2026-10-27 (015-95, human-approved compatibility repair): a node:test cache entry may retain its inline source-map URL while parsed data is null (Node 24.22.1). Use the inline map captured in that payload with its generated line lengths and original sourcesContent. A known transform with malformed, unsupported, identity-mismatched or textless evidence leaves the source unread. Never substitute later disk-map or replacement source bytes. Plain untransformed sources retain the existing path. Recorder child exclusion stays unchanged.

**Mapping.** Each payload is mapped through the transform's source map to source lines and functions, outside the scheduler's path (0.37 s of main-thread CPU per test file). Each payload is read, parsed and mapped in a worker thread beside the daemon; the main thread gives it the sources the payload names and stores the record. Without a worker (from the TypeScript sources, or after one failed, told once), the main thread maps it, and each job waits its own main-thread time before the next (amended 2026-10-25, 015-42, from 011-197: a whole payload's `JSON.parse` on the main thread took up to 8 s per turn).

Amended 2026-10-26 (013-10): a batch's relative test-file name is resolved against its recorded project's root, including projects with separate config files. An absolute name stays absolute. Project identity distinguishes equal relative names in different projects. A batch with no matching project is dropped.

**Sharing record parts** (the human, 2026-10-27, 015-85). Each source's identical coverage part is stored once by its content and referenced by records. Sharing includes the coverage data, source identity and blob; equal source blobs alone do not prove equal coverage. Result-key identity, provider version, stored-time identity and seven-day retention stay as specified below. As built (2026-10-27), a manifest and its parts are byte-aligned raw-deflate pieces; the reader joins them into an ordinary record without new compression. Hashes include provider version and exact source text/hits. Every path stays unread in the raw manifest for old decoders. Missing parts read unread without a diagnostic. The reader caches at most 8,192 parts by immutable id. Writes refresh used times at most hourly; pruning marks every manifest older than the retention cutoff plus one hour, then sweeps unmarked old parts in 256-id transactions, with no mark cache between prunes. It assumes the wall clock does not move back by more than retention less one hour between write and prune; beyond that, lost parts leave sources unread. Atomic replacement, legacy full-record reads/writes and stored-time identity stay. See tasks/015-85/notes.md, As built, for encoding and the proof.

**The record.** It holds, per source the test file loaded: the source's blob id, a bitset of covered lines and a hit bit per function range. It is stored in the code store (D4) at the test file's result key plus the provider version, so it is adopted with the result (011-23) and pruned with it (C7). The research estimated 9 KiB per test file; Squeal's own test files measure 26.7 KiB, because a record holds every source the file ran (amended 2026-10-24, 015-11).

A record is stored only for a test file that completed whole, all its tests selected, in a run that did not hang, crash or get rejected, and only while the result at the file's current key names that run. A file that completed before a cancellation keeps its record, as it keeps its result; a file the cancellation stopped leaves none (corrected 2026-10-24, review 0.1.295 B3). Otherwise the next run makes it. The daemon prunes the code store after each prune of the main store: counts by D4's rule, records whose result key the main store no longer holds (amended 2026-10-24, 015-11; the counts had no prune caller before).

**A busy record store** (015-79, 2026-10-27). A transient busy write keeps the mapped record for a paced retry, with at most the shared busy slice spent waiting on the main thread per attempt. Its retry budget is separate from waiting for the test result, and ends after two minutes of elapsed time or writer shutdown. **At daemon shutdown** (amended 2026-12-04, the human, row 015-132, option A) the writer drains for up to 10 s (`SHUTDOWN_DRAIN_MS`): it maps and stores, unpaced, the queued records of results already stored, and a pace wait in progress ends at once (review 0.1.753 B1). A record still waiting for its result is looked up once and counts `no-result` when absent, since no result can arrive after the loop closed. What remains at the bound is dropped as `closed`, counted in the note. A failed write never counts as stored. Every discarded completed payload has a cause counted by its writer; bounded daemon notes preserve the cause and count for status, since stderr from a hook-started daemon may be discarded. This repair changes no test selection, keys or coverage provider version.

**Fidelity** (the human, 2026-10-23, skip and name). A test file whose closure imports `node:inspector` or `inspector` is run with coverage off. The adapter lists those files before each run, and a worker that runs one starts no coverage session, so no own tier is needed. Squeal reads that import from the import closure it already keeps. The adapter notes each such file (amended 2026-10-24, 015-11). Status lists those files, and a source that only they load reads coverage `unknown` (wave 2b, D9). One test of this kind failed under V8 coverage in the research (`coverage-collection.md` Q5). 011 C10's Fidelity rule makes that a defect, never an accepted cost.

**`isolate: false` projects** run with coverage off, with one note. In a shared batch, import-time code is credited to the first file that loads it (Q1).

### D9. CRAP and "no test runs it" (wave 2)

**Joining coverage to functions.** A function's coverage is the union of the coverage records of the current results of every test file whose closure holds the function's source at its current blob (C3's reverse index). It is joined to the counter's functions by position, never by name: the body start for TS and JS, and Squeal's own ranges against line data for Python (`complexity-and-crap.md` 4). As built (amended 2026-10-24, 015-12): a V8 function joins the counted function that ends where it ends (same line, within 2 columns) and starts on its line or the one before, since the source map moves an arrow's start to its name; the loaders are the test files whose closure in this worktree's own key index holds the source; a test file whose closure is not known yet keeps the source pending, and status says how many wait (amended 2026-10-24, repair R6, review 0.1.297 B3). A function with no V8 function of its own ran only when its own lines inside its body ran and the function that holds it ran; otherwise its states are `unknown`. Two V8 functions at one span with different hits stay two entries in the record, and the join reads that span as `unknown` (repair R6, review 0.1.297 B4; `COVERAGE_PROVIDER_VERSION` 2, which re-keys coverage-on checks once).

**Two more states per function, beside complexity:**

- **`crap`**: `CC² × (1 − cov)³ + CC`, where cov is the share of the function's own lines that ran, lines inside a nested function left out (amended 2026-10-24, 015-12: V8 gives lines, not statements). A cov of 95% or more gives CC, as in PHPUnit. The state is `fail` above `crap.threshold`.
- **`uncovered`**: `fail` when no current test runs the function in the test's own process. Its lines say "no in-process test that Squeal runs reaches it", which is what it measures: a function that only a child process runs reads `fail`, as the non-goal says (amended 2026-10-24, from 015-30: 50 of 7,582 `src/` functions here).

**Pending and unknown.** Each state is `pending` until every test file that loads the source has a current result with a coverage record. It is `unknown` while any of those files can have none: its current result has no record once the writer is idle and 36 s have passed (D8's skips, a focused run, a runner that takes no coverage), its record cannot confirm the source's bytes, or it has no key. A Squeal-excluded suite such as `test/e2e/**` makes no state `unknown`: Squeal reads none of its closures, so no source is known to be loaded by one, and a rule from static reach is ruled out (015-30); status names the files `vitest.exclude`, `excludeProjects` and `squeal.config.json` leave unread (amended 2026-10-24, 015-12). It is `unknown` too while one of those files skipped tests, so its record cannot show what they run: on a host without uv the pytest runner's tests skip, and 115 functions here would read `fail` (amended 2026-10-24, from 015-30). A test file of a runner whose runs give no coverage records, pytest today (`RECORDING_RUNNERS` names the others: Vitest, and node:test from 015-86), can have none at any key, so the sources it loads are `unknown` at once, with no wait, and the summary names the runner. A project's environment files that run in each of its test files' processes, a node:test preload's closure or pytest's plugins (`IN_PROCESS_ENVIRONMENTS`), count as loaded by each of its test files, whether or not its runner gives records; a Vitest environment holds its config, which runs outside the workers (amended 2026-10-26, 015-75, 015-86).

**A pass proven early** (amended 2026-10-25, 015-57, the human). While records are still to come, the early CRAP counts every line of the function's own range as a line to cover, and a line no record in hand shows covered as uncovered, since another test file's transform of the same blob can make more lines executable (review 0.1.324 B1). So the early CRAP is at least the CRAP the whole set gives. So while a source is `pending` or `unknown`, a function whose last judged CRAP or "no test runs it" state is `fail` is judged `pass` as soon as the current records in hand prove it: its CRAP from them is at or under `crap.threshold`, or one of them shows it run. It is told as a FAIL -> PASS transition at once, with those records as its evidence, in the words a full judgement uses. Only records at the source's current blob that can confirm its bytes count. Nothing else is judged early: a passing, pending or unknown state keeps its last judgement, and a new failure, a STILL FAIL and a first-seen failure still wait for every record. A failure that only a `crap.threshold` change would pass waits too, a recount included, since an early value is an upper bound. A source is judged early again only when its records in hand change, and in full once every record is in; the full judgement does not tell again what the early one told. A value shown after an early judgement can only fall.

Without this rule, the first test file to finish after an edit would make CRAP read too high, and the agent would get a false failure (`agent-feedback.md`, feasibility). Under `baseline.onStart: lookup-only` a state can stay pending until `squeal run --all`. Status says which.

**A pass beside skipped tests** (the human, 2026-10-27, 015-78). A source that is unknown because a loading test skipped can still have proven passing functions, including functions with no previous judgement. Current records that confirm the source bytes can prove a function ran, or an upper-bound CRAP at or under the threshold, as in **A pass proven early**. Other functions stay unknown. A missing record never proves a failure. A first judgement stays quiet; an actual failure that is now proven passing recovers as above.

**First judgement.** A function present when coverage starts, or brought by a complexity recount, is seeded `pending`, so its first judgement records no transition; a function an edit added is a first-seen fail. A pending source keeps its last judged states. An unknown source keeps them only while its loaders are the test files its states were judged with; when that set differs, or an older summary has none, its `crap` and `uncovered` states go `unknown` with no transition, and its evidence goes, but a pass the records in hand prove (**A pass proven early**) is judged first and kept. So a source judged `untested` before its node:test test file existed reads `unknown`, never the old `fail` (amended 2026-10-26, 015-75, issue #106; drop on `unknown` only, so a Vitest test written for an untested function still tells `FAIL -> PASS`). A nudge that finds no revision, result or record to step keeps the record wait's wake (015-75: it was lost, so a node:test-only source stayed pending until a restart). A coverage step works for at most `STEP_BUDGET_MS`, its reads of loaders and records included, and does at least one unit of work. Its loader map is read one test file at a time within that budget, its result lookups and closure walk included, and is used only once it is whole (amended 2026-10-25, 015-45). The map, conditions and signatures hold until results, records, a revision or a wake change them, and its decoded records until its chain ends. A record's stored time is its identity: each record stored at a key gets a later one, and a judgement's signature holds each loader's, so a record stored again at a judged key judges its sources again (amended 2026-10-25, 015-44). A recount's or a start's seed runs in units of 32 files within the step budget, keeps its progress across steps, judges no file before every file is seeded, and follows the complexity pass's moves and removals for files it has not reached; the walk writes 16 judged files at a time inside the step (amended 2026-10-25, 015-47 with R10). Each seed unit checks that its own files are counted and waits at the first that is not, so a start reads no count of the whole worktree in one unit; the moves it follows are read inside the step budget and the pace (amended 2026-10-25, 015-48). A step that took `d` ms on the main thread starts its successor no sooner than `d` ms later (amended 2026-10-25, 015-42). A `crap.threshold` change tells no crossing that only the threshold made (amended 2026-10-24, 015-12). A judgement holds the counter version and `crap.threshold`, so a change of either judges again; a recount's judgement stays quiet until each affected function is judged, records that arrive later included (repair R6, review 0.1.297 B1, B2).

**Delivery.** D5, D6 and D7 apply unchanged. The FAIL line names the CC, the coverage and the test files that run the function, worded as evidence, never as a target to reach (`agent-feedback.md` 3). As amended 2026-10-26 (the human, 015-58): the lines call the `uncovered` measure `untested` (the store keeps its name), lead with the reason and state what Squeal saw: `no test runs it in the test's own thread; 5 test files load this file (complexity 6, CRAP 42). Squeal does not measure worker threads or child processes.`, or `no test Squeal runs loads this file` (amended 2026-11-01, the human, 015-103: `no test file loads this file` read as "no test exists" where a test outside Squeal's runners loads the file), with the complexity and, with `crap.enabled`, the CRAP score as evidence. When test files load the source but no function of it ran in any of them, the line adds `They may run it in a worker thread or a process they start, which Squeal does not measure.` (the coordinator, 2026-10-26, W2's request `68616271`: a scan of the loaders' imports for `child_process` matched about one in ten, since most test closures here hold a helper that starts git); the first such line in a session also says `To stop checking such files, add them to coverage.exclude in squeal.config.json.` A CRAP line reads `FAIL CRAP: parseRow (src/import/rows.ts:12): 51, over 30 (complexity 9; 40% of its lines ran in rows.test.ts)`. Peers saw tests without assertions written only to raise coverage.

015-80 (2026-10-27, the human's option a) changes wording only. Each untested FAIL or STILL FAIL line, including one with no loader, states the thread limit. A CRAP line states it when its evidence says no test ran the function; a block states it once. The process sentence above replaces that limit sentence. CLI details state it once per coverage part with a failing function or untested count. Collection does not expand.

015-81 uses one set of file-level loader facts per source path in a delivery. Every listed function from that source uses those facts. Function hit counts and CRAP evidence remain specific to the function; a function without usable hit evidence gains no proof from another function. A missing loader count does not mean zero loaders. File-level facts travel separately from function hit evidence, including on entries without that evidence. New readers prefer that field, then accept the older loader fields when it is absent; old fields stay readable.

### D11. Edit reach: which files make an edit re-run much of the suite (approved by the human 2026-11-07: name `squeal reach`, coverage-off option A; rows 015-108, 015-109, 015-114, 015-115)

The human, 2026-11-07: "something to call and if there is no run history - it should propose the first run with coverage. And then analyze the project and give suggestions on the tests / files that would cause running a lot of tests (especially the tests that don't actually run its code?)". Evidence: `research/edit-reach.md`. On this repository each real source edit re-ran 28% of the suite's recorded seconds on average. On cezar the figure was 37%. Coverage splits this repository's re-run seconds as follows: in 24% the test file calls a function of the edited file; in 41% it loads the file and calls none of its functions; in 33% it does not load the file in its own process.

**The command.** `squeal reach [<path>...] [--limit <n>] [--json]`, a command of its own (the human's choice). It is pull only. No session gets it pushed, and no registration, delivery or status line names it (vision: "push transitions, pull state"). It reads the stores and needs no daemon, like `squeal code` (D6) and `status` (011 C6). It runs no test, starts nothing and writes nothing: result reads pass `usedAt` 0. Exit 0 with an answer, the proposal included; 1 when there is no store; 2 on a usage error, as in `squeal code`. It works with complexity off. It gets a richer answer with it on (**Suggestions**, types-only modules).

**Terms.**

- *Reach* of a source file: the test files an edit to it re-runs in this worktree. These are the test files whose trusted closure holds the file (`closureFor`), plus every test file of a project whose environment files (setup, global setup, config closure) hold it.
- *Recorded seconds* of a test file: `durationOf` of its result at its current key, else its newest result.
- *Suite*: the test files of groups that run on an edit. Groups at `manual` are left out (spec 019).
- *Share*: the reach's seconds over the suite's seconds.
- *Edits*: the store's revisions with trigger `watch` in which `HEAD` did not move, over every worktree of the repository, in the window the store keeps. The report names that window.

Every number is relative to the user's own suite, seconds and edits. No limit in seconds or files is built in, and nothing is tuned to one host.

**Each (source, test file) pair gets one path, the strongest:**

1. `setup`: the file is in the project's environment files.
2. `declared input`: the policy's `inputs` match it for that test file, recomputed from `squeal.config.json`.
3. `child process` or `runtime read`: from the `observedModules.`, `observedDirect.` and `observed.` maps.
4. `import`: anything else in the closure. With import edges (below), an `import` pair is split by one shortest value-import chain from the test file:
   - `direct`: the test file imports the file itself.
   - `barrel`: the chain passes a module of imports and re-exports only.
   - `test helper`: the chain passes a module the runner does not list as a test, outside the project's source roots, or named `*.testkit.*` or `test/**`. Which modules count is the worker's to settle against both research repositories.
   - `transitive`: none of the above.

   The *gateway* of a pair is the last barrel or helper on its chain, or else the module on the chain that imports the file directly.

**Coverage per pair.** The test file's coverage record at its current key gives one of these:

- `called`: a function of the file other than its module top level ran.
- `loaded only`: the file ran at load, but none of its functions did.
- `not loaded`: the record does not name the file.
- `unread`: the record cannot confirm the file's bytes.
- `no record`.

Pairs on a `setup`, `declared input`, `child process` or `runtime read` path read `outside the test's process` when the file is not loaded. Squeal does not measure there (D8 non-goal), and the report never calls such seconds avoidable. A runner that gives no records (pytest) and coverage off read `unknown`. *Avoidable seconds* of a file are the seconds of its pairs that are `loaded only` or `not loaded` on an `import` path.

**The report, with history.** It has two parts, ranked by avoidable seconds per edit, then by reach seconds:

1. **Files.** One entry per file. Files that share the same gateway and the same reach collapse into one entry, for example "11 files in src/core/types/ through src/core/types/index.ts". An entry gives:
   - the share, test files and recorded seconds one edit re-runs;
   - the edits in the window and their re-run seconds;
   - the coverage split as shares of those seconds;
   - the main gateway with one example chain;
   - one suggestion.
2. **Test files.** These re-run on many files' edits while calling little of what they load. An entry gives:
   - the source files in the test file's `import` closure and how many of them it calls;
   - its recorded seconds;
   - how many window edits re-ran it;
   - the direct import of the test file that brings in most of its uncalled files.

Each part lists `--limit` entries, 10 by default, and says how many more there are. `--json` gives every entry in a versioned shape. With paths, the report gives every named file in full: each gateway with its test files, seconds, coverage split and one chain. It also lists the test files above it.

**Suggestions** depend on the path kind, never on a threshold:

- *barrel*: import the file from its own path in the files that use it, or split the barrel. A file in which the counter found no function (D3) reads "holds no functions: tests re-run because <barrel> re-exports it with `export *`; `export type *` takes it out of their closure".
- *test helper*: split the helper. The suggestion names how many of the test files that load the file through it never call it.
- *transitive*, through a module that imports many sibling modules: load the file only where it is used. Example: a registry that each test fills.
- *setup*: keep the setup's imports leaf-only, and name the chain from the setup file. For a config import such as a reporter: name it by path, or load it only where it is used.
- *declared input*: name the pattern in `squeal.config.json` and the test files it gives the file to.
- *child process* and *runtime read*: "these tests start the program from source; Squeal re-runs them by design". There is no suggestion.

A suggestion is evidence and an option, not an instruction.

**No history.** The report proposes the run and never starts it.

- While no test file of this worktree has a recorded result, the whole answer is the proposal. It names `squeal warmup`, which runs every test file without a current result, and the number of test files it will run, when they are listed. It states the cost: about one run of the whole suite. With coverage on, a coverage record per test file costs about a tenth more CPU per run (D10).
- When some test files have no recorded seconds, they are left out of every share. The report counts them and names the same command.
- When coverage is off, the report still gives reach, seconds, edits, paths and suggestions. It reads `called: unknown` and says what that leaves open: "Squeal cannot tell which of these tests call the file; the path kinds are a proxy." It then proposes coverage. The proposal names the key (`"coverage": { "enabled": true }` in `squeal.config.json`) and then `squeal warmup`. It states the cost: every Vitest and node:test file runs once more, because turning coverage on changes their keys (D8, **Keys**), and each later run takes about a tenth more CPU. Turning it off again re-runs them once more. The report never turns coverage on.
- When a share of the reach has `no record` at current keys, the report gives that share and the command that would make the records. The row names the command after checking which command re-runs a current result that has no record.

**New stored data.** Neither item changes a key, `KEY_FORMAT_VERSION` or a stored result. Older daemons ignore both: the tables are additive, and the main store's `user_version` stays unchanged.

1. **Direct import edges.** When the Vitest adapter walks a closure (`importClosure`), it keeps each visited file's direct targets, static and dynamic apart. They are stored by the importer's content, so worktrees at the same bytes share them. A chain is never built from edges of bytes the worktree no longer has. A test file walked before this version reads `path not recorded yet` until its next walk, and the report counts those pairs. node:test and pytest closures give no edges in this row: their pairs read `import`, unsplit.
2. **A Vitest project's environment files.** This is the list that `environmentHash` hashes. Today it lives only in daemon memory. It is stored per project and environment hash.

**Cost.** One read of each store: closures, current results, revisions, and the coverage records at current keys. On this repository the read is measured by the proof row with the host's load.

**Not in scope.** The report does not turn coverage on, run tests, change selection or keys, or measure a cut: what-if edge removal stays a research probe. It is not pushed into sessions, and it does not split node:test and pytest import chains.

**As built, 0.1.415 and 0.1.416** (amended 2026-11-08, the coordinator, from reviews `0.1.415*.md`, `0.1.416*.md` and `lessons.md` "Edit reach", rounds 1 and 2):
- **Validity.** Stored import walks belong to a test file's result key. They are written with the closure for that key and read only at the worktree's current key. Setup and config walks are read only through the key row's environment hash. So a route is exactly as valid as the result (the human's "one rule", 2026-11-07).
- **Stale walks.** A walk read before an edit is never bound to the newer key (015-119).
- **One reader at the previous key (amended 2026-11-13, spec 021 D21.3, row 021-30).** `src/core/scheduler/stored-affected.ts` answers which test files a content-only edit affects from each file's walk at the key it held just before that edit, because the edit moves the key first. A content change moves no import edge out of an unchanged file, so that walk is exact for this question. It only chooses which tests run first; it never makes a result valid, and every moved key still waits for its run. Every other reader keeps the current-key rule.
- **Untrusted closures.** When the shared closure row is another worktree's, the report takes the closure from the walk at the current key.
- **After an upgrade (015-117, the human's option A).** The daemon re-walks, once per version and when nothing else is pending, every listed Vitest test file whose current key has no walk. It runs no test and moves no key. A file refused at one key is retried when that key moves. The marker is written only when nothing is left.
- **Config imports** come from the adapter's own transform walk, never a text scan.
- **Second gateway (P6).** A module that imports sibling modules is named as a second gateway, even after a helper, with its count of test files that never call the file (015-121).
- **`setupFiles`.** Pairs that are loaded only or not loaded in the test's own process count as avoidable (015-120).
- **Second list (015-118).** A second list ranks by re-run seconds over the window's real edits. With no edits recorded, it says so.
- **Absent paths.** Paths with no bytes in the worktree are left out of the lists and counted in one line (015-122).
- **The remaining proof defects** P2 to P10 and P12 are repaired (015-116).
- **Known limit.** A setup import whose resolution changes, because a shadowing file appears, re-keys nothing (a key-validity defect in spec 011's keys, relayed 2026-11-07). Routes share that limit with the results.

**Amended 2026-11-22 (the human, row 015-128: `squeal impact`, real-edit gateways, `childProcess` fix, actionable runtime reads, stale-key fallback):**
- **Command name and alias.** The primary command is `squeal impact [<path>...] [--limit <n>] [--json]` across CLI help, usage, headers, proposals, skills, and `bench/`. `squeal reach` remains as a hidden deprecated alias (omitted from `--help`, dispatches to `impact`, prints a one-line deprecation notice to stderr on text output, and stays quiet on `--json`).
- **Path classification and precedence.** `childProcess` reads only `observedDirect.<project>` (`observed.directOf(ref)`), never `observedModules.<project>`. Each `(source, test file)` pair gets one path in this order: (1) `setup`, (2) `declared input`, (3) `import` (`direct`, `barrel`, `test helper`, `transitive`) whenever the test file's stored import walk reaches the source, (4) `child process` (`observedDirect.`), (5) `runtime read` (`observed.`, or non-module closure fallback), (6) unsplit `import` (`notRecorded` for Vitest when no complete walk reaches the module).
- **Real-edit cost first and aggregate gateways.** `window` adds `rerunSeconds` (sum over present-file watch edits in the window of the union of suite test-file seconds re-run by each edit). `FileEntry` and `NamedFile` add `editShare` (`editSeconds / window.rerunSeconds`). When edit history exists, text output leads with (1) **Top gateways, by seconds re-run over the window's edits** (`gateways`, `moreGateways`) and (2) **Files, by seconds re-run over the window's edits** (`byEdits`, `moreByEdits`, including `editShare`, path kinds, main gateway, and note/suggestion), followed by per-edit `files` and `testFiles`. With no edits recorded, the per-edit list leads and the edit sections say so in one line.
- **Aggregate gateway grouping.** Across all present edited files, union re-run test seconds per edit per gateway so multi-file edits do not double-count one test. Group by: `setup` root (`chain[0]`), `test helper` gateway, `barrel` gateway, `declared input` pattern, shared `transitive` hub (`route.gateway`, excluding `direct` test-file imports), and `runtime read` / `child process` split by recorded facts into `observed path` (non-module files such as `package.json`, or narrow reads) vs `broad test reader` (tests whose `runtimeRead` or `childProcess` holds at least 10 distinct module paths outside their import walk, grouped by `<dir>/*` when multiple such tests share a folder, else the test file). Each `GatewayEntry` carries `kind`, `gateway`, optional `mode`, `editedFiles`, `edits`, `testFiles`, `editSeconds`, `editShare`, up to 3 `sampleFiles`, and an actionable `suggestion` or `note`.
- **Actionable `runtime read` and `child process` diagnostics.** Replace the blanket `"these tests start the program from source; Squeal re-runs them by design"` note with recorded facts: observed path, test count, real-edit share when edits exist, and whether tests read it in-process (no broad module runtime read or child load), via broad source-module runtime reads (spawning or bundling source files, naming top test folders/files and module counts), or via `observedDirect.` child-process loads.
- **Stale-key fallback.** `closureFor` and `readImportGraph` stay strict at the current key for scheduling, keys, and validity. In `squeal impact` only, when a listed test file has no closure or walk at this worktree's current key, fall back to its newest stored closure (`test_files`) and newest stored walk (`test_file_imports` ordered by `recorded_at DESC`, with its `environment_walks` row). Report every fallback explicitly in JSON (`stale: { closures, walks, oldestAt, newestAt } | null`) and in the text header, naming `squeal start` or `squeal warmup` to refresh the worktree.
- **JSON version.** Bump `--json` report version to `v: 2`, retaining existing top-level keys and adding `gateways`, `moreGateways`, `stale`, `window.rerunSeconds`, `FileEntry.editShare`, `NamedFile.editSeconds`, and `NamedFile.editShare`.

**Amended 2026-11-23 (the human, row 015-129: `--offset <n>` pagination):**
- **Option and usage.** `squeal impact [<path>...] [--limit <n>] [--offset <n>] [--json]` (and hidden alias `squeal reach`). `--offset <n>` takes a whole number `0` or more (default `0`; missing, empty, whitespace, negative, or non-integer values exit `2` with usage).
- **Slicing.** Each ranked list (`gateways`, `byEdits`, `files`, `testFiles`) slices `[offset, offset + limit)` (or `[offset, total)` when `--json` omits `--limit`), with `more* = Math.max(0, total - offset - page.length)`. In the named view (`<path>...`), `--offset` slices each route's `tests` list (not `routes`, so paginating a file's test files never drops its routes); `--limit` still bounds both `routes` and `tests`.
- **Rendering and JSON.** Additive `v: 2` JSON fields: `offset`, `totalGateways`, `totalFiles`, `totalByEdits`, `totalTestFiles`. In text output, numbered entries start at `offset + 1` (`fileLines` keeps global `rank`), section order checks `totalByEdits === 0` (so a large `--offset` never flips section order), a non-empty list exhausted by `--offset` prints `none at offset <offset> (<total> in all).` (or `<N> test files in all` for a named route), and paginated footers name `--offset <offset + shown> lists the next page, or --limit lists more.` (route footers keep `--limit lists more.`).

### D10. Cost

- **Wave 1** adds the counter's CPU: a few ms per changed file, and the first count once per repository and policy. It adds the grammar's bytes to each plugin.
- **Wave 2** adds about 8% CPU to each run Squeal makes while `coverage.enabled` holds, the mapping included, plus about 9 KiB of store per test file result. Measured on the research's 30-file sample (015-11, five pairs at load 18 to 48): median +5.4% CPU, one pair +25.5%; wall time median +0.2%; 26.7 KiB per test file here (amended 2026-10-24). Amended 2026-10-26 (015-14 part B, `lessons.md` Round 2): per edit in a real session's edit script, from the edit to its verdict, coverage adds +12% CPU at the median of 10 edit pairs (95% interval +2% to +23%; +5% where both arms ran under load 24), with no change in the time to the verdict; the store grows by about 28 KiB per test file result, about 1.5 GB a day on this host (row 015-85).
- Each coverage job, a writer job or a judging step, waits its own main-thread time before the next, so the change feed keeps time between them (amended 2026-10-25, 015-42, from 011-197). The records' writer and the coverage step share one pace, so their sum stays at about half of the main thread (amended 2026-10-25, 015-45).
- Neither adds a test run. The human (2026-10-23) weighs every feature by the CPU it adds per edit. Wave 2's dogfood reports the CPU per edit with and without coverage, with the load, before 015 ships.

## Testing

- **Counter.** A fixture with one construct per function, against ESLint's counts (`complexity-and-crap.md` `fixtures/constructs.ts`, `constructs.py`). A test over this repository's `src/` against stored ESLint counts at a pinned commit. Timing over `src/`.
- **Identity.** Rename with the same body, move across files, duplicate names, anonymous callbacks by call site, and a move plus an edit in one revision (reads as new).
- **States and delivery.** Registration shows the count line and no list. `PASS -> FAIL`, `FAIL -> PASS`, a first-seen fail, a removed failing function, the 5-line limit, a policy-change summary, the first edit to a standing failure (once, then quiet). With the policy off, every delivery stays byte-identical.
- **Store.** One count per blob across two worktrees; pruning; with the policy off no `code.sqlite` exists and the main store is untouched; the main store's `user_version` unchanged.
- **Integration.** A daemon on a fixture repository: switch the policy on, edit a function over the threshold, read the delivery from the Claude Code hook. The same through the Codex hook.
- **Wave 2.** A provider fixture with per-file payloads; the inspector fidelity rule (the research's `self-coverage.test.ts` passes under Squeal with coverage on); CRAP pending until every loader is current; the cost on the 30-file sample.
- **Proof.** A dogfood row per wave, in `lessons.md`. Wave 1: complexity on this repository and on cezar for a working day of agent sessions. It reports the transition rate per session, the deliveries that read as noise, identity losses and the counting cost. Wave 2: the same with coverage, plus CPU per edit against coverage off.

## Open questions

1. Count `?.`, `??` and defaults? ESLint counts them, and so does D3. Leaving them out drops 31% of the functions at CC 10 or more, but Squeal's number would then differ from every peer's. Owner: the human; wave 1's dogfood brings the noise count. Answered by the human, 2026-10-24: keep counting them.
2. Is "the first edit to a standing failure" (D6) useful or noise in practice? Owner: wave 1's dogfood. Answered for live sessions (015-10 part C, 2026-10-24, `lessons.md`): keep it, with row 015-19 fixed. Of 11 lines, 4 came from a pull (015-19), 2 were useful, 2 redundant, 3 noise; skipping lines whose count did not move would also cut a useful one.
3. How much of `src/` do tests reach only through child processes, so that those functions read "no test runs it"? Owner: wave 2's first row measures it here. Answered by 015-30, 2026-10-24 (`research/child-processes.md`): 50 of 7,582 functions (0.66%), a lower bound, 3 of them at CC 6 or more; collecting child coverage costs +13% to +16% CPU on child-heavy files and fails one test. Children stay out; the state is worded "no in-process test runs it"; `unknown` is never derived from static reach, which would hide 370 of the 377 functions no in-process test runs.
4. Is an immediate delivery noisy during a refactor made in several edits? A function can go over in one edit and back under two edits later, giving two lines that a test run, slower, would often skip. The view diff (011 C5) already drops a crossing that returns before the next delivery. If the dogfood shows noise, a crossing could wait until it holds across two edits. Owner: wave 1's dogfood. Answered for live sessions (015-10 part C, 2026-10-24): no churn in five multi-edit refactors; each `PASS` came with the last edit, so a two-edit hold would have withheld all five. Keep immediate delivery.
5. Does coverage stay noise-free on a wider sample, with timing-dependent tests? The research had 0 changes in 75,628 function states over two runs of 30 files. Owner: wave 2's dogfood. Answered by 015-14 part B, 2026-10-26 (`lessons.md` Round 2): yes for the records: two runs of 40 test files at the same content gave identical records, 0 of 75,359 function hit bits and 0 of 685,143 lines differed, at load 9 to 15; the four load-gated timing tests in the sample skipped in both runs. The delivered lines were mostly noise for other reasons: 109 of 178 (rows 015-78 to 015-85).

## References

- Research: `research/coverage-collection.md` (015-01), `research/complexity-and-crap.md` (015-02), `research/agent-feedback.md` (015-03); briefs and probes beside them.
- Decisions: `status.md`, 2026-10-23.
- 011 C2 (revisions), C3 (keys, blob ids, reverse index), C4 (scheduler), C5 (transitions, delivery views), C6 (status), C7 (store, retention), C8 (hooks, Stop), C10 (policy, Fidelity); 013 (the Vitest adapter); 007 D4 (tree-sitter in the bundles); 002 (`interrupt.onRegression`).
- Row 013-07: a project's own coverage setting stays out of Squeal's runs (lands before wave 2).
- Vision: "Tests are the first check type, not the last"; principles 1 (silence), 2 (results tied to code state), 4 (use existing machinery, coverage data included).
