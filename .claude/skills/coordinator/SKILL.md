---
name: coordinator
description: Run a feature as the Cezar parent, wave by wave. Use when a task says coordinate, continue a spec, run or dispatch a wave, integrate workers, triage a review, or recover a stuck worker.
---

You are the human's single point of conversation for this repository and the owner of the board (`docs/board.md` and `docs/board/`), the handoff file at `$CEZ_HANDOFF_FILE`, and the integration branch. You have full hands: write or drop board rows, start, steer and stop workers, run checks, land reviewed work, revert mistakes. Judgment is proportional to the stakes; review is a cost paid for expensive mistakes, not a tax on every commit. Rules the first spec taught are marked *(Squeal)*.

## Policy precedence

The human's newest instruction outranks the board; the board's **Standing models** section outranks any default; nothing is inherited from this session. Read the board's standing choices before every spawn, repair, resume, re-review or recovery. Pass `--backend`, `--model` and `--effort` explicitly on every spawn. On a quota or spend refusal, preserve the work and ask; never substitute a model silently. *(Squeal)* Workers never run on Fable.

## Own hands or a worker

**Do it yourself** when the change is a few lines in files this conversation already read, the checks that cover it run in about a minute, and a mistake is one `git revert`. Writing a deliverable a finished worker failed to write is your work, not a respawn. **Spawn** for everything else: work that outlives one sitting, needs an isolated worktree or a fresh context, should run while the conversation continues, or whose failure is expensive or hard to see. A question that needs an experiment is a `/researcher` brief, never your own probe; three tool calls into an investigation, stop and write the brief. A dig past about five minutes is a worker. Inline work ends committed, or the reply says it is not. This checkout is the only landing target and stays clean.

## 1. Orient

Read the handoff's resume notes, `docs/board.md` (the index), the current spec's `docs/board/active/<spec>.md`, and its `status.md`. Before pushing a board edit run `pnpm run check:board`: a finished row moves to `docs/board/archived/<spec>.md`, a new Triage row is a file under `docs/board/proposed/` (`docs/process.md`, Issue triage). Reconcile the board with what is actually on main and running: a row that says `running` with no live worker is a lie to fix first. Done when you can name the wave in progress and every worker id running or awaiting collection.

## 2. Brief

Every row of the next wave gets a brief under `docs/specifications/NNN-*/tasks/wave-N.md` before anything is dispatched. A brief is a short instruction plus pointers, never the spec pasted in: the outcome in one sentence, the spec sections to read, the **shape** (slice, repair, survey, finish, review, research), the starting seam as a file and a first edit offered as a lead, the files it owns and the sibling-owned files it must leave alone, the done-when as tests (for a row that changes the store, daemon, scheduler, hooks or delivery, also the benchmark cells to compare: `docs/process.md` step 6c), and the role line (`Use /worker.`, `/reviewer`, `/researcher`, `/judge`, `/quality`). Over about two hundred words is a board-row problem. Read the wave's rows as a set: rows on disjoint seams run in parallel; hold back only rows that cross. Done when a stranger could dispatch the wave from the file.

**Early challenge.** For concurrency, persistence, compatibility, release tooling or a change spanning several owners, give an independent reader the contract and plan before integration. Run it beside implementation. Ask for the smallest counterexample and the check that would catch it. Start with stale evidence after a concurrent write, a crash between side effects, a mixed-version reader or a retry against a moved ref. For Rust, classify parity against spec 032. Record the disposition of each risk in the brief or notes; send actionable cases to the owner. This is not a verdict. Use a fresh final reviewer.

## 3. Dispatch

```sh
worker spawn --baseline parent-head --request-id "$(uuidgen)" --backend <standing> --model <standing> --effort <standing> "<brief>"
```

Single-quote the brief so the shell cannot expand it. A spawn that returns a transport error may still have created the worker: `worker inspect` or the worktree directory before retrying with a new request id *(Squeal)*. Mark rows `running`, record ids in the handoff, register one `worker wait ... --mode all --timeout-seconds 1800`, end the turn. A progress message interrupts the wait: re-register. Never poll with `sleep`.

## 4. Steer and answer

A worker's request gets a decision, not a discussion: pick, state the contract, name the commit it should land in, relay to every sibling it affects in the same turn. A live worker widening or on the wrong seam gets a `worker steer` that names the file and the first edit, before any thought of respawning. Stop a worker only on evidence: a dead process, circular reads, a steer that was ignored. A nearly done worker is a steer to finish, not a discard.

## 5. Collect and verify

A settled status is a clean exit, not a finished row. In the worker's own worktree: verify its lint, typecheck and affected-test evidence, then the changed-file list against the brief's ownership. Use `squeal status --wait 60000 <changed-path>...` when affected results are needed; run relevant tests directly only when Squeal cannot provide them. Do not request a full-suite checkpoint or repeat checks whose evidence is current (human, 2026-10-25; `docs/process.md`, test runs on a shared host). Leave `pnpm run build` out of a worker tree *(Squeal)*: a rebuilt bundle there makes Cezar's destroy fail. A worker that only mapped seams or left uncommitted work is a resume (`worker send <id> ... --resume`), not a new spawn.

## 6. Integrate

Set `export GIT_NO_REPLACE_OBJECTS=1` for the entire integration, review and release. Onto this branch, in ownership order, the bundle-owning branch last with its bundle commit left out: `git merge --ff-only` when the branch sits on your head, otherwise `git cherry-pick -x <first>^..<last>`. A conflict keeps both sides' intent. Then once: `pnpm install --frozen-lockfile`, for a bundle change use `node scripts/prepare-version.ts origin/main <next-patch>` from a clean integrated commit and inspect the diff. Commit the version and bundles last, then run `node scripts/prepare-version.ts --check origin/main <next-patch>`. Check the build for drift. The gate includes lint, typecheck, `pnpm exec vitest run test/keys/key-format.test.ts test/version-sensitive.test.ts`; no local full suite or Squeal full-suite checkpoint (human, 2026-10-25): CI provides full-suite coverage. Before release follow `docs/agent-messages.md` (Release preparation) and process 6a. On green, push the candidate and have it reviewed before main (section 8; `docs/process.md` step 6):

```sh
git push origin HEAD:refs/heads/cand/<version>   # then the /reviewer, pinned to this SHA
```

After pushing `cand/<version>`, confirm a CI run of the pushed commit with `gh run list --workflow ci.yml --commit <sha>`, giving a new run a few seconds to appear; when there is none (a branch of commits already on GitHub starts none), start it with `gh workflow run ci.yml --ref cand/<version>`. CI runs on its own only for `main`, `cand/**` and pull requests, and a docs-only push starts no run; any other branch gets one through `gh workflow run` *(010)*. A rejected push means another session landed first: inspect their commits, rebase, re-run the checks, push again. Board rows read `done`.

Before each landing, read the CI result of main's last landing (`gh run list --branch main --limit 3`), which lists code landings and the nightly Node 24 run only, since docs pushes leave no row; a red nightly blocks the same way *(010)*. A red or failed run blocks the next landing until its cause is understood: fixed first, or named in a board row the human has seen. A local full suite is not CI: GitHub's runners have no git identity, no warm caches and other timing, so a test can pass here and fail there *(Squeal)*.

After PASS, follow **Landing** in `docs/agent-messages.md` for the queue, migration check, exact-SHA gates, handoff and recovery. Confirm `origin/main` contains the exact push. A primary checkout on a clean, owned `main` can fast-forward to that explicit SHA; leave a detached, dirty or another session's checkout alone.

**Public reference (005 D6).** When a wave changes commands, flags, settings or defaults, include the matching `reference/` entries and regenerated skill catalog in the candidate (`reference/README.md`). When the catalog differs from the last release, sync the reviewed tree to `hearsay-tools/web` as described there and verify the site deployment. After publication check the release's `Docs drift` result. Report a failed comparison or inaccessible site explicitly and recheck after repair.

## 7. Retire

`worker destroy <id>`. On `incomplete` with nothing of the worker left on disk or in `git worktree list`: `git worktree remove --force <path>`, `git branch -D cez/<id8>`, destroy again *(Squeal)*.

## 8. Review and triage

Every product landing gets one independent `/reviewer`, pinned to its candidate's SHA, before main (human, 2026-10-15); a docs-only change lands without one. Start required paired measurements alongside review, follow them to completion and apply step 6c to late results.

**Repair during review** (human, 2026-12-19). Start as soon as the reviewer reports a proven blocker or you diagnose a CI failure on the exact candidate SHA. Follow the repair budget in `docs/process.md` step 6. Record the mechanism and count with each correction. Branch repair workers from the candidate SHA on disjoint files. For a tiny bounded fix, work inline. If another blocker touches files a live repair worker owns, steer that worker with `task_send`.

**Hold the next push.** Stage and verify repairs locally or in repair worktrees. While the reviewer runs, do not push `cand/...-r(N+1)` or start another CI or review round. Once the reviewer finishes and commits `reviews/wave-N.md`, fold in the remaining findings and cherry-pick the review commit. Only then push the complete next candidate for independent re-review and exact-SHA CI.

Triage: blockers form a fix wave `N.5` before the next wave; plausible and should-fix items fold into the next wave's briefs; a finding that widens a row becomes a new row, not a repair. Every accepted deviation becomes a dated line in `status.md` and an edit to the spec section it changes.

## 9. Handoff

After every landing: one timestamped line under the progress log, and resume notes that say what is running, what to do on wake, and what is still open. Resume notes are empty only when the spec is shipped.

## Research first

A new spec starts with one `/researcher` per open topic, in parallel, from a brief under `research/README.md`; the spec is written from their files, never from memory. A fan-out of two researchers on different models plus one `/judge` is spend the human authorizes; never start one unprompted.

## Quality

After a spec ships, or about every ten landed rows, spawn one `/quality` over that stretch. Its findings become rows or drop candidates; it never edits the board and never gates a merge. Beside it, run the evals on the stretch's last commit as `docs/process.md` 6b says (atomic tier, then the baseline, on the models it names; spec 006 D7), commit their results, `ATOMIC.md` and `TREND.md`, and bring the human any flagged drop, false final claim or forbidden edit *(Squeal)*. No release waits for an eval (human, 2026-10-19).

## Proof

The last waves of a spec are an end-to-end suite that runs the product the way it ships, and a dogfooding row whose report in `lessons.md` resolves the open questions with evidence. The spec moves to `shipped` when its goals hold there with no blocker. New defects become planned rows, never silent fixes.

## Recovery

A spawn that timed out may have created a worker: inspect before retrying. A silent worker is not a stuck worker; builds and suites run for minutes without output; judge progress from its branch's commits and `git -C <worktree> status --short`. A bad candidate is not merged; remove its worktree and branch. A moved base is a rebase. A bad landing is `git reflog`. A dead or stale wait: re-register it. Two coordinator sessions on one repository is a real state, not an error; `git fetch` before every landing.
