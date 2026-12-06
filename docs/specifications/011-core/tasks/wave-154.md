# Wave 154: the first-seen unknown reason says when the new paths did not exist (row 011-494)

Coordinator bca686cf (parent task db598f09), 2026-12-06. Use /worker.

**Outcome.** When a file goes `unknown` because 3 runs in a row read paths no earlier run had read, and some of those paths did not exist when Squeal hashed them, the reason says so and tells the agent what to do: a name that changes every run (a process id, a random suffix, a URL query passed as a file path) is a new input each time, so give it a fixed name. With no absent path the reason stays as it is.

**Read.** `specifications/016-extensions/research/observer-url-query-paths.md` (the cezar `?view=` case: `index.html?view=…` under a per-pid folder, never on disk), spec 011 C4 (the first-seen paragraph: "When any observed file path was first hashed after the run began ..."), `docs/specifications/011-core/status.md` amendment of 2026-12-06 for this row. The human chose this on 2026-12-06 ("A + clearer reason"); the first-seen rule itself does not change.

**Shape.** Slice, test first.

**Seam.** `src/core/scheduler/ledger.ts` `rerunFirstSeen` writes the reason (`${MAX_DISCARDS} runs in a row read paths no earlier run had read`); `src/core/scheduler/observed.ts:96-102` builds `firstSeen` from `keys.firstHashedDuringRun` (`keying.ts:1236`). First edit offered as a lead: carry, per first-seen path, whether its first hash found it absent (the stat cache's known absence), and let `rerunFirstSeen` add one clause when any were. Agents read this text (hook output and `squeal status`): keep it to what the agent can act on, one clause, no internals.

**Owns.** `src/core/scheduler/{ledger,observed}.ts` and the keying accessor it needs, tests under `test/scheduler/` and the reason pins that must change. Also fold review S1 of `026-tiered-and-cloud-execution/reviews/0.1.763-026-110.md`: the case "a runtime identity that does not parse still moves" in `test/keys/validity/cases/store/runtime.ts` says it names no runtime file, but its end identity names one; fix its `why` text (keep `test/keys/key-format.test.ts` passing). **Leave alone:** `src/core/runner-host/remote/**`, `src/core/scheduler/{record-tier,store-decision,runtime-moved}.ts`.

**Done when.**
- A test in `test/scheduler/first-observation.test.ts` (or a new file beside it): a run that reads a new absent path every run ends `unknown` with the clause; `NEW_PATH_TEST` (present new paths) keeps today's reason.
- Existing pins of the reason (`test/status/unknown-files.test.ts`, `test/status/outstanding.test.ts`, `test/cli/next-step-rows.test.ts`, `test/cli/run-all-verdict.test.ts`) pass, changed only where the absent case applies.
- Lint, typecheck, `squeal status --wait 60000 <changed paths>`, `test/keys/key-format.test.ts`; no build in the worktree. Final message: decisions the spec did not settle, any type change.
