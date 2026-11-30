# Wave 10 (row 020-69): card 4, pins of both gate drivers' order. Use /worker.

The human, 2026-11-30 (task 8e9f68fe: implement all Strong cards; coordinator ff9429e9). One row. Design: `research/gate-session.md`; read "Problem" (the eight rules table), "The moments" and "Tests". Terms: `GLOSSARY.md`, "The gate".

## 020-69: pins of both gate drivers' order

Shape: slice, tests only. No file under `src/` changes; if a pin seems to need one, stop and ask.

Outcome: the order in which a gate run reads, prints, runs and keeps is held by tests, for both drivers, so a later row that moves a moment fails.

Why: the next rows move this code into one core sequence. In this lane's last card three of four candidates failed their first review on a moment that moved (an order, a second store read, a second clock read), each time where no test held it.

Read: `src/cli/code-gate.ts:120-300` (`codeGateCommand`, `gate`), `src/cli/code-gate-files.ts:150-240` (`runGateFiles`, `gateFiles`), `src/core/code/gate/collect.ts:230-330` (the sequence), and the kits: `test/cli/code-gate-fixture.ts` (`repo`, `edit`, `code()`, `toldBefore()`, `ownHomeAndTmp`), `test/code/gate/collect-fixture.ts` (`onRun`, `watched`: adapters that record their calls), `test/code/gate/lanes-kit.ts` (`fake()` runner adapters), `test/cli/code-gate-prerun.test.ts` and `test/cli/code-gate-keep-early.test.ts` (existing order pins: the pattern), `test/cli/code-gate-files.test.ts` and `code-gate-files-environment.test.ts`.

First edit: create `test/cli/code-gate-moments.test.ts` with one case, "a plain run": through `codeGateCommand` with adapters wrapped to append to one shared log (`open <runner>`, `run <file>`, `close <runner>`), `io.stderr` and `io.stdout` appending each line to the same log, and a marker appended when the command returns and when the keep's last line prints. Assert the whole log as one array of literals: the selection line, the estimate line, the runner opens and runs, the read count, the report, the after-verdict lines, the keep count, in the order the command produces them today.

Then the other cases, each one log asserted whole:
- base run: parts with an unusable part (the unusable-part note before the adapters open); a stores hit (the "read from the stores" count; nothing runs for that file); a `prepare` (its announcement and output after the estimate line and before its run: this is rule 5, which no test holds today); an overrun (its line between the run's start and end); a base policy problem (first line); a scope usage error (exit 2 before any store or adapter is touched); a collector setup error (after the adapters' notes, no report).
- files-only run, in `test/cli/code-gate-files-moments.test.ts`, through `runGateFiles`: with `store` on and with `store: false`; the log holds each `note` text, each completion-record write (`run-ended`, `keep-decided` as the record shows them), each adapter call with the value of the overridden variable in `process.env` at that call, and the returned answer; one case shows `process.env` restored after the call and one that the keep's notes come before the call returns.
- `test/code/gate/collect-prerun.test.ts`: its three cases at about lines 130, 187 and 225 mean to pin "told before the run" but collect "told" and "run" into two arrays joined afterwards. Rewrite them onto one shared log. Show each bites: swap the two calls in a local copy of the code under test (or reorder the fake's calls), see the case fail, restore, and paste both outputs.

Where a moment has no seam a test can see (the moment a store handle closes, a clock read), do not add one: name it in your final message as not pinned, with the nearest thing that is.

Owns: new `test/cli/code-gate-moments.test.ts`, `test/cli/code-gate-files-moments.test.ts`, a kit file `test/cli/code-gate-moments-kit.ts` if needed, and the three cases of `test/code/gate/collect-prerun.test.ts`. Change no other existing test or kit, and nothing under `src/`.

Do not edit `docs/`, `package.json`, `plugins/`. Do not run `pnpm run build`. No full suite: read `squeal status --wait 60000 <changed path>...`; a direct run only as `timeout 600 pnpm exec vitest run <explicit paths>`. Finish with `pnpm run lint` and `pnpm run typecheck`. Files under about 300 lines, one named case per scenario.

Done when:
- Each case above exists by name and asserts one ordered log of literals.
- The eight rules of the design's table each have a named case that fails when its order is swapped; say which case holds which rule (existing tests count: cite file and case).
- Every new or rewritten test passes on the unchanged source three times in a row; each new file runs in under 60 s.

Final message: the case list with the rule each holds, the moments you could not pin and why, the swap outputs for the three rewritten cases, the commands you ran with their real output.
